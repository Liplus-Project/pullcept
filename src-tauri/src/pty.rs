use parking_lot::Mutex;
use portable_pty::{CommandBuilder, NativePtySystem, PtySize, PtySystem};
use serde::Serialize;
use std::collections::{HashMap, VecDeque};
use std::io::{Read, Write};
use std::sync::{mpsc, Arc};
use tauri::{AppHandle, Emitter, Manager};
use terminal_input::Unsent;
use uuid::Uuid;


struct PtyInstance {
    writer: Box<dyn Write + Send>,
    /// What a kill path ends the child with. The child itself is not here: it
    /// is held by the session's waiter thread, which is blocked in its `wait`
    /// (#130).
    child: Box<dyn portable_pty::ChildKiller + Send + Sync>,
    killer: Box<dyn portable_pty::MasterPty + Send>,
}

type ProcessMap = Arc<Mutex<HashMap<String, PtyInstance>>>;

/// What `pty-exit-{id}` carries: how the session on that id ended (#121).
///
/// Two things, because the screen has to tell apart two ends that looked the
/// same. An end the app asked for — the row's ❌ (`kill_pty`), a topic being
/// deleted (`kill_each`), the app closing (`kill_all`) — is one the person has
/// just agreed to in a dialog, and is not a thing to go and check. An end
/// nobody asked for — the CLI finishing on its own, or falling over — is.
#[derive(Clone, Serialize)]
pub struct PtyExit {
    /// The child's exit code, or null when it was not collected. Always null
    /// on a requested end: the kill took the child away before it was reaped.
    pub code: Option<u32>,
    /// Whether the app ended this session itself.
    ///
    /// Read off the map, which is where the kill leaves its mark: every kill
    /// path takes the session's entry out before killing it, and the only
    /// other thing that takes an entry out is the session's own waiter thread,
    /// once the child has exited (#130). So an entry already gone when that
    /// thread looks for it is a kill having come first. Nothing else is
    /// recorded — a second record of the same fact would be one more place for
    /// the two to disagree.
    pub requested: bool,
}

/// One session's input box, as the room reads it before typing into it (#195).
#[derive(Default)]
struct InputBox {
    /// What the person has typed there and not sent (`terminal_input::Unsent`).
    unsent: Unsent,
    /// Posts held back while `unsent` was not empty, oldest first.
    held: VecDeque<String>,
}

type InputMap = Arc<Mutex<HashMap<String, InputBox>>>;

/// What the typist is handed, in the order it is handed.
enum Typing {
    /// Type this post into the session on this id, or hold it.
    Post(String, String),
    /// The session on this id may have an empty input box again: type what
    /// was held for it.
    Release(String),
}

#[derive(Clone)]
pub struct PtyState {
    procs: ProcessMap,
    /// Text the room types into a session, waiting its turn (#183).
    ///
    /// One queue and one thread for every session, so posts are typed in the
    /// order they were handed over. Two posts typed by two threads could each
    /// put its text in before the other's submit key, and the session would
    /// get both as one input.
    ///
    /// A release goes through the same queue rather than typing from the
    /// thread that noticed the box empty, for the same reason: a post handed
    /// over just before the release would otherwise be typed ahead of the
    /// ones held before it (#195).
    typing: mpsc::Sender<Typing>,
    /// Each session's input box, as far as the keys the terminal pane sent
    /// say (#195). An entry exists once the pane has written to a session, and
    /// goes with the session.
    input: InputMap,
}

impl PtyState {
    pub fn new() -> Self {
        let procs: ProcessMap = Arc::new(Mutex::new(HashMap::new()));
        let input: InputMap = Arc::new(Mutex::new(HashMap::new()));
        let (typing, queue) = mpsc::channel::<Typing>();
        let typist = Arc::clone(&procs);
        let boxes = Arc::clone(&input);
        std::thread::spawn(move || {
            // Ends when every sender has gone, which is the app going.
            for next in queue {
                match next {
                    Typing::Post(id, text) => {
                        if hold(&boxes, &id, text.clone()) {
                            continue;
                        }
                        type_one(&typist, &boxes, &id, &text);
                    }
                    Typing::Release(id) => {
                        while let Some(text) = next_held(&boxes, &id) {
                            type_one(&typist, &boxes, &id, &text);
                        }
                    }
                }
            }
        });
        PtyState {
            procs,
            typing,
            input,
        }
    }

    /// Type `text` into the session on `id`, then submit it (#183).
    ///
    /// Answers whether it was queued, which is whether the session is running
    /// now. The typing itself happens on the queue's thread and is not waited
    /// for: it holds a pause (`terminal_input::SUBMIT_PAUSE`), and the caller
    /// is the room delivering a post, which nothing should hold up.
    ///
    /// **Held while the person has something unsent in that session's input
    /// box** (#195, Master 判断 2026-09-28). A post typed then is joined onto
    /// what they wrote. It waits, with any others that arrive behind it, until
    /// they send or erase it, and then all of them are typed in the order they
    /// arrived. Whether to hold is decided on the queue's thread at the moment
    /// of typing, not here: the person may start writing while a post waits
    /// its turn.
    ///
    /// A write that fails once queued is logged and not reported back. A PTY
    /// that refuses a write is a session that has ended between the check and
    /// the write, and there is nobody left to hand the post to.
    pub fn type_in(&self, id: &str, text: String) -> bool {
        if !self.is_running(id) {
            return false;
        }
        self.typing.send(Typing::Post(id.to_string(), text)).is_ok()
    }

    /// Read one write the terminal pane made to the session on `id`, and
    /// release the posts held for it when that left its input box empty.
    fn note_input(&self, id: &str, data: &str) {
        let mut boxes = self.input.lock();
        let input = boxes.entry(id.to_string()).or_default();
        input.unsent.feed(data);
        if input.unsent.is_empty() && !input.held.is_empty() {
            let _ = self.typing.send(Typing::Release(id.to_string()));
        }
    }

    /// Whether the session on `id` is still running.
    ///
    /// Membership is liveness, not history: a session is taken out of the map
    /// by its own waiter thread the moment it is reaped (#130). That is what
    /// lets a seat in the room release itself (`session::RoomSeats`) instead of
    /// depending on someone remembering to call for its release — a release
    /// that never came would lock an account out of the room for the rest of
    /// the run, with no way back short of restarting the app.
    pub fn is_running(&self, id: &str) -> bool {
        self.procs.lock().contains_key(id)
    }

    pub fn kill_exact(&self, id: &str) -> Result<(), String> {
        if let Some(mut pty) = self.procs.lock().remove(id) {
            pty.child.kill().map_err(|e| format!("Kill failed: {e}"))?;
        }
        Ok(())
    }

    /// Kill every session that is running.
    ///
    /// One acquisition of the lock over the whole map, for the same reason
    /// `RoomSeats::claim` sweeps and claims under one: a list of ids taken
    /// first and killed after would miss whatever was spawned in between, and
    /// the session nobody asked about is the one that outlives the app (#85).
    ///
    /// Drained rather than iterated and cleared, because taking the entry out
    /// is what drops it and the drop is the half that does the work. Killing
    /// the child does not take the tree down on its own — what does is the
    /// `PtyInstance` going away, which closes the master and takes every
    /// process attached to that ConPTY with it. Measured on the row's own
    /// `kill_pty` path (2026-08-25, AI operating): `cmd.exe` and the
    /// `claude.exe` under it were both gone from the process list afterwards.
    /// This sweep drops each instance the same way, so it ends the same tree.
    ///
    /// **A failure is logged, and the sweep goes on.** Since #96 `Child::kill`
    /// on Windows reports what `TerminateProcess` did (`portable-pty-patch/src/
    /// win/mod.rs`): it fails only on a process that is still running after the
    /// call, a process already gone being no failure. The sweep runs as the app
    /// closes, with nobody to show a report to, so the failure goes to the log
    /// (`kill_failed`) and the drop still closes that ConPTY.
    pub fn kill_all(&self) {
        for (id, mut pty) in self.procs.lock().drain() {
            kill_failed(&id, pty.child.kill());
        }
    }

    /// Kill the named sessions.
    ///
    /// `kill_all` narrowed to a list, and the same three things hold about it:
    /// one acquisition of the lock over the whole set, the entry taken out
    /// rather than left in place because dropping the instance is the half that
    /// ends the tree, and a failure logged rather than returned (see `kill_all`).
    ///
    /// An id that is not in the map is a session that has already exited. That
    /// is not an error here: the caller's list came from the seats, and a seat
    /// is released by its session ending rather than by anyone calling for it
    /// (`session::RoomSeats`).
    pub fn kill_each(&self, ids: &[String]) {
        let mut map = self.procs.lock();
        for id in ids {
            if let Some(mut pty) = map.remove(id) {
                kill_failed(id, pty.child.kill());
            }
        }
    }
}

/// A sweep's failed kill, said in the log with the session's id (#96).
fn kill_failed(id: &str, result: std::io::Result<()>) {
    if let Err(err) = result {
        eprintln!("[pty] kill of {id} failed: {err}");
    }
}

/// Write `data` to the session on `id`, under the map's lock for this write
/// only.
fn write_to(procs: &ProcessMap, id: &str, data: &[u8]) -> Result<(), String> {
    let mut map = procs.lock();
    let proc = map
        .get_mut(id)
        .ok_or_else(|| format!("Process '{id}' not found"))?;
    proc.writer
        .write_all(data)
        .map_err(|e| format!("Write failed: {e}"))
}

/// Hold `text` for the session on `id` when it cannot be typed now, and answer
/// whether it was held (#195).
///
/// Held when the person has something unsent in that input box, and when
/// posts are already held for it: a post arriving behind held ones goes behind
/// them, so they are typed in the order they arrived. A session the pane has
/// never written to has an empty box and nothing held.
fn hold(boxes: &InputMap, id: &str, text: String) -> bool {
    let mut boxes = boxes.lock();
    match boxes.get_mut(id) {
        Some(input) if !input.unsent.is_empty() || !input.held.is_empty() => {
            input.held.push_back(text);
            true
        }
        _ => false,
    }
}

/// The oldest post held for the session on `id`, when its input box is empty
/// now. Read again before each one: the person may start writing between two
/// held posts, and the rest then wait again.
fn next_held(boxes: &InputMap, id: &str) -> Option<String> {
    let mut boxes = boxes.lock();
    let input = boxes.get_mut(id)?;
    if !input.unsent.is_empty() {
        return None;
    }
    input.held.pop_front()
}

/// Type one post into one session: the text, a pause, then the submit key.
///
/// Two writes, the way the terminal pane's own paste and Enter reach the PTY
/// (`terminal_input`). The lock is not held across the pause: other sessions'
/// keystrokes would wait on it for nothing.
///
/// Once the key has gone, the box is read as sent. Anything the person typed
/// during the pause went in with the post, and the box it was in is empty.
fn type_one(procs: &ProcessMap, boxes: &InputMap, id: &str, text: &str) {
    if let Err(err) = write_to(procs, id, text.as_bytes()) {
        eprintln!("[pty] a room post could not be typed into {id}: {err}");
        return;
    }
    std::thread::sleep(terminal_input::SUBMIT_PAUSE);
    if let Err(err) = write_to(procs, id, terminal_input::SUBMIT.as_bytes()) {
        eprintln!("[pty] a room post typed into {id} could not be submitted: {err}");
        return;
    }
    if let Some(input) = boxes.lock().get_mut(id) {
        input.unsent.sent();
    }
}

#[tauri::command]
pub fn spawn_pty(
    app: AppHandle,
    state: tauri::State<PtyState>,
    command: String,
    args: Vec<String>,
    cols: u16,
    rows: u16,
    cwd: Option<String>,
) -> Result<String, String> {
    spawn_pty_with_env(app, state, command, args, &[], cols, rows, cwd, false)
}

/// `spawn_pty` with variables set on the child's environment.
///
/// The variables reach the CLI and everything it starts, which is what a launch
/// needs for the values it must hand over without writing them onto the command
/// line: the line is drawn on screen (`session::preview_launch_args`), and the
/// room's token is not a thing to draw (#149).
#[allow(clippy::too_many_arguments)]
pub fn spawn_pty_with_env(
    app: AppHandle,
    state: tauri::State<PtyState>,
    command: String,
    args: Vec<String>,
    env: &[(&str, String)],
    cols: u16,
    rows: u16,
    cwd: Option<String>,
    codex_shell: bool,
) -> Result<String, String> {
    let pty_system = NativePtySystem::default();

    let size = PtySize {
        rows,
        cols,
        pixel_width: 0,
        pixel_height: 0,
    };

    let pair = pty_system
        .openpty(size)
        .map_err(|e| format!("Failed to open PTY: {e}"))?;

    // On Windows, .cmd/.bat scripts (like npm-installed CLIs) cannot be spawned directly.
    // Wrap them with cmd.exe /C so Windows resolves the command via PATH and PATHEXT.
    let mut cmd = if cfg!(windows) {
        let mut c = CommandBuilder::new("cmd.exe");
        c.arg("/C");
        // Keep an initial quoted .cmd path intact. Codex options are encoded
        // before reaching this route, including every literal percent sign.
        if codex_shell { c.arg("call"); }
        c.arg(&command);
        for arg in &args {
            c.arg(arg);
        }
        c
    } else {
        let mut c = CommandBuilder::new(&command);
        for arg in &args {
            c.arg(arg);
        }
        c
    };

    if let Some(dir) = cwd {
        cmd.cwd(dir);
    }

    // Add account/app variables to the inherited environment. Codex's reserved
    // style override is cleared first so a blank account uses the project default.
    if codex_shell {
        cmd.env_remove(mcp_config::codex::OUTPUT_STYLE_ENV);
    }
    for (key, value) in env {
        cmd.env(key, value);
    }

    // Spawn the child process in the PTY
    let child = pair
        .slave
        .spawn_command(cmd)
        .map_err(|e| format!("Failed to spawn '{command}': {e}"))?;

    // Get writer (stdin to the PTY master)
    let writer = pair
        .master
        .take_writer()
        .map_err(|e| format!("Failed to get PTY writer: {e}"))?;

    // Get reader (stdout from the PTY master) — clone master for resize later
    let mut reader = pair
        .master
        .try_clone_reader()
        .map_err(|e| format!("Failed to get PTY reader: {e}"))?;

    let id = Uuid::new_v4().to_string();
    let id_clone = id.clone();
    let app_clone = app.clone();

    // In the map before the waiter thread exists, never after. The thread reads
    // an entry already gone as a kill having taken it (`PtyExit::requested`),
    // and a child that dies at once — a command that is not there — can be
    // reaped before a later insert. Its end would then be
    // announced as one the app asked for, and the entry inserted behind it
    // would say forever that a dead session is running (#121).
    let mut child = child;
    state.procs.lock().insert(
        id.clone(),
        PtyInstance {
            writer,
            child: child.clone_killer(),
            killer: pair.master,
        },
    );
    // The slave holds the pseudo console too; the master is to be its last
    // holder, so that dropping the master is what closes it.
    drop(pair.slave);

    // The end of a session is watched for on the child, not on its output
    // (#130). Under ConPTY the pseudo console holds the write end of the output
    // pipe for as long as it is open, attached child or not, so a child that
    // exits on its own leaves the reader below waiting with no end in sight —
    // the row stayed 起動中, and the person's ❌ became the only end there was,
    // announced as a kill (`portable-pty-patch/tests/conpty_exit.rs` holds this).
    //
    // So this thread waits on the child itself, and when the wait returns it
    // takes the entry out and drops it, outside the lock. Dropping the instance
    // closes the pseudo console, which is what brings the reader to its end.
    // The outcome is handed to the reader, which announces it once it has
    // passed on every byte the session wrote: the exit is never ahead of the
    // output it ends.
    //
    // A kill path takes the entry out before it kills, as before. The wait then
    // returns on the killed child and finds the entry gone, which is the same
    // record #121 / #127 read a requested end from: no code, `requested`.
    let ptys_clone = Arc::clone(&state.procs);
    let id_waiter = id.clone();
    let waiter = std::thread::spawn(move || {
        let status = child.wait();
        // Bound before the match: a guard held in the scrutinee lives as long
        // as the match does, which would put the drop inside the lock.
        let ended = ptys_clone.lock().remove(&id_waiter);
        match ended {
            Some(pty) => {
                drop(pty);
                PtyExit {
                    code: status.ok().map(|status| status.exit_code()),
                    requested: false,
                }
            }
            // Already removed: a kill took it — `kill_pty`, `kill_each`, or the
            // `kill_all` sweep. The kill took the child away; the code it was
            // reaped with is the kill's, not the session's, and the end is one
            // the app asked for (#121).
            None => PtyExit {
                code: None,
                requested: true,
            },
        }
    });

    // Spawn background thread to read PTY output and emit events
    let input_clone = Arc::clone(&state.input);
    std::thread::spawn(move || {
        let mut buf = [0u8; 4096];
        loop {
            match reader.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    app_clone.state::<crate::room_status::StatusBook>().0.lock().output(&id_clone, crate::room_status::now_ms());
                    let data = String::from_utf8_lossy(&buf[..n]).to_string();
                    let _ = app_clone.emit(&format!("pty-data-{}", id_clone), data);
                }
                Err(_) => break,
            }
        }
        // The output has ended, which under ConPTY is the pseudo console
        // having been closed — by the waiter once the child exited, or by a
        // kill path. Either way the waiter's wait has returned or is about to.
        // A reader that ended early (an error on the pipe) waits here for the
        // child, so the exit is announced when the session has really ended.
        let exit = waiter.join().unwrap_or(PtyExit {
            code: None,
            requested: false,
        });
        // Its input box goes with it, and so do the posts held for it: there
        // is no session left to type them into (#195).
        input_clone.lock().remove(&id_clone);
        app_clone.state::<crate::room_status::StatusBook>().0.lock().ended(&id_clone);
        let _ = app_clone.emit(&format!("pty-exit-{}", id_clone), exit);
    });

    Ok(id)
}

/// Write what the terminal pane sent — a keystroke, or a paste — to the
/// session on `id`.
///
/// Every write is also read for what it leaves in the session's input box
/// (`PtyState::note_input`), which is how the room knows to hold its posts
/// while the person is writing (#195). Only a write that reached the session
/// is read: one that did not changed nothing there.
///
/// It is also the one place the person's own keys reach a session, apart from
/// the posts the room types in (`write_to` from the room's side), so it is
/// where a Claude Code seat learns that its permission prompt was answered
/// (`hook_activity::HookSeats::typed`, #331).
#[tauri::command]
pub fn write_pty(
    app: AppHandle,
    state: tauri::State<PtyState>,
    id: String,
    data: String,
) -> Result<(), String> {
    write_to(&state.procs, &id, data.as_bytes())?;
    state.note_input(&id, &data);
    app.state::<crate::hook_activity::HookSeats>().typed(&app, &id, &data);
    Ok(())
}

#[tauri::command]
pub fn resize_pty(
    state: tauri::State<PtyState>,
    id: String,
    cols: u16,
    rows: u16,
) -> Result<(), String> {
    let map = state.procs.lock();
    let proc = map
        .get(&id)
        .ok_or_else(|| format!("Process '{id}' not found"))?;
    proc.killer
        .resize(PtySize { rows, cols, pixel_width: 0, pixel_height: 0 })
        .map_err(|e| format!("Resize failed: {e}"))
}

#[tauri::command]
pub fn kill_pty(app: AppHandle, state: tauri::State<PtyState>, id: String) -> Result<(), String> {
    let seats = app.state::<crate::session::RoomSeats>();
    let _guard = seats.lifecycle.lock();
    state.kill_exact(&id)
}

/// End every running session at once, for the app being closed (#85).
///
/// Its own command rather than a loop over `kill_pty` on the screen's side. The
/// screen's list of sessions is a copy of the app's, and a copy is what would
/// leave running whatever the screen had not heard of yet — a launch still in
/// flight when the window was asked to close is exactly that. Sweeping the map
/// itself has no such gap.
///
/// The close is held open on the screen's side, not here. Tauri prevents the
/// close on its own as soon as the webview listens for `CloseRequested`
/// (`tauri::manager::window::on_window_event` calls `api.prevent_close()` when
/// `window.has_js_listener` finds one), and closes the window once the
/// listener returns without preventing. So there is no `on_window_event`
/// wiring on this side to arrange: the question is asked and answered where
/// the dialog is, and this is only the act the answer authorises.
///
/// Returns nothing, including no error. The sweep it calls cannot fail — see
/// `PtyState::kill_all` for why, and for what would have to change (#96)
/// before a failure is a thing this could report.
///
/// The Codex seats' own app-servers go with their terminals here rather than a
/// moment later on their watchers' next round, which an app closing may not
/// wait for (#299).
#[tauri::command]
pub fn kill_all_ptys(app: AppHandle, state: tauri::State<PtyState>) {
    app.state::<crate::session_control::SessionControl>().close(&app);
    let seats = app.state::<crate::session::RoomSeats>();
    let _guard = seats.lifecycle.lock();
    state.kill_all();
    crate::codex_app_server::stop_all(&app);
}

#[cfg(test)]
mod hold_requirements_tests {
    use super::*;

    fn boxes() -> InputMap {
        let boxes: InputMap = Default::default();
        boxes.lock().insert("pty".into(), InputBox::default());
        boxes
    }

    fn feed(boxes: &InputMap, data: &str) {
        boxes.lock().get_mut("pty").unwrap().unsent.feed(data);
    }

    /// room-delivery R-7 (#673): while the person has unsent text in a
    /// terminal's box, posts for it are held rather than typed over it, and
    /// once the box is sent or emptied they come out in the order they arrived.
    #[test]
    fn posts_wait_behind_unsent_text_and_come_out_in_order() {
        let boxes = boxes();
        // An empty box with nothing held takes a post at once.
        assert!(!hold(&boxes, "pty", "now".into()));

        feed(&boxes, "途中");
        assert!(hold(&boxes, "pty", "p1".into()));
        assert!(hold(&boxes, "pty", "p2".into()));
        assert_eq!(next_held(&boxes, "pty"), None, "nothing is typed over unsent text");

        // Sent by the person: the oldest comes out.
        feed(&boxes, "\r");
        assert_eq!(next_held(&boxes, "pty").as_deref(), Some("p1"));
        // The person starts again between two held posts: the rest wait.
        feed(&boxes, "x");
        assert_eq!(next_held(&boxes, "pty"), None);
        // A post arriving now goes behind what is held, even once the box is empty.
        assert!(hold(&boxes, "pty", "p3".into()));
        feed(&boxes, "\u{7f}");
        assert_eq!(next_held(&boxes, "pty").as_deref(), Some("p2"));
        assert!(hold(&boxes, "pty", "p4".into()), "behind p3, though the box is empty");
        assert_eq!(next_held(&boxes, "pty").as_deref(), Some("p3"));
        assert_eq!(next_held(&boxes, "pty").as_deref(), Some("p4"));
        assert_eq!(next_held(&boxes, "pty"), None);
        assert!(!hold(&boxes, "pty", "later".into()));
    }
}

#[cfg(test)]
mod quit_requirements_tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// A child that counts its kills and its drop, and fails the kill when told to.
    #[derive(Debug)]
    struct Child {
        fails: bool,
        kills: Arc<AtomicUsize>,
        drops: Arc<AtomicUsize>,
    }

    impl portable_pty::ChildKiller for Child {
        fn kill(&mut self) -> std::io::Result<()> {
            self.kills.fetch_add(1, Ordering::SeqCst);
            if self.fails {
                Err(std::io::Error::other("still running"))
            } else {
                Ok(())
            }
        }
        fn clone_killer(&self) -> Box<dyn portable_pty::ChildKiller + Send + Sync> {
            unreachable!()
        }
    }

    impl Drop for Child {
        fn drop(&mut self) {
            self.drops.fetch_add(1, Ordering::SeqCst);
        }
    }

    /// A session in the map on a real pseudo console, with no process in it.
    fn session(state: &PtyState, id: &str, fails: bool, kills: &Arc<AtomicUsize>, drops: &Arc<AtomicUsize>) {
        let pair = NativePtySystem::default()
            .openpty(PtySize { rows: 4, cols: 20, pixel_width: 0, pixel_height: 0 })
            .expect("a pseudo console");
        let writer = pair.master.take_writer().expect("its writer");
        let child = Child { fails, kills: Arc::clone(kills), drops: Arc::clone(drops) };
        state.procs.lock().insert(
            id.into(),
            PtyInstance { writer, child: Box::new(child), killer: pair.master },
        );
    }

    /// app-quit R-6, R-7 (#676): the sweep takes the map itself, every session in
    /// it, and goes on past a kill that fails; each instance is dropped, the
    /// failing one too, so its ConPTY closes, and nothing is left behind.
    #[test]
    fn the_sweep_ends_every_session_in_the_map_and_goes_on_past_a_failed_kill() {
        let state = PtyState::new();
        let (kills, drops) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
        session(&state, "pty-a", false, &kills, &drops);
        session(&state, "pty-b", true, &kills, &drops);
        session(&state, "pty-c", false, &kills, &drops);

        state.kill_all();

        assert_eq!(kills.load(Ordering::SeqCst), 3, "every session was asked to end");
        assert_eq!(drops.load(Ordering::SeqCst), 3, "every instance was dropped, the failed one included");
        assert!(state.procs.lock().is_empty());
        for id in ["pty-a", "pty-b", "pty-c"] {
            assert!(!state.is_running(id));
        }
        // The failure goes to the log under the session's id.
        assert!(include_str!("pty.rs").contains("eprintln!(\"[pty] kill of {id} failed: {err}\")"));
    }

    /// app-quit R-7 (#676): ending one seat (`kill_pty`) returns its failure to
    /// the caller, and still takes the session out of the map.
    #[test]
    fn ending_one_session_returns_its_failure() {
        let state = PtyState::new();
        let (kills, drops) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
        session(&state, "pty-a", true, &kills, &drops);
        session(&state, "pty-b", false, &kills, &drops);

        let failed = state.kill_exact("pty-a");
        assert!(matches!(&failed, Err(message) if message.starts_with("Kill failed")), "{failed:?}");
        assert_eq!(state.kill_exact("pty-b"), Ok(()));
        assert_eq!(state.kill_exact("pty-gone"), Ok(()), "a session already gone is no failure");
        assert!(state.procs.lock().is_empty());
        assert_eq!(drops.load(Ordering::SeqCst), 2);
    }
}
