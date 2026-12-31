//! Authenticated room participants request fixed account operations; the app owns execution.
use crate::{
    config::{self, AccountKind},
    pty::PtyState,
    room::{self, RoomState},
    session::{self, LaunchPolicy, RoomSeats},
};
use mcp_config::session_control::{
    startup_delivery, Action, Book, Connection, Mode, Operation, Request, StartupDelivery,
    StartupWelcomes,
};
use parking_lot::Mutex;
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    path::PathBuf,
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};
use tauri::{AppHandle, Emitter, Manager};

#[derive(Default)]
struct Journal {
    path: Option<PathBuf>,
    book: Book,
}
#[derive(Default)]
pub struct SessionControl {
    journal: Mutex<Journal>,
    connections: Mutex<BTreeMap<String, Connection>>,
    startup_welcomes: Mutex<StartupWelcomes>,
    closing: AtomicBool,
}

fn save_book(path: Option<&PathBuf>, book: &Book) -> Result<(), String> {
    let path = path.ok_or("Session operations journal is unavailable")?;
    let bytes = serde_json::to_vec_pretty(book).map_err(|e| e.to_string())?;
    let temporary = path.with_extension("tmp");
    use std::io::Write;
    let mut file = std::fs::File::create(&temporary)
        .map_err(|e| format!("Cannot write session operations: {e}"))?;
    file.write_all(&bytes)
        .and_then(|_| file.sync_all())
        .map_err(|e| format!("Cannot flush session operations: {e}"))?;
    drop(file);
    std::fs::rename(&temporary, path).map_err(|e| format!("Cannot save session operations: {e}"))
}

fn save(journal: &Journal) -> Result<(), String> {
    save_book(journal.path.as_ref(), &journal.book)
}

impl SessionControl {
    pub fn initialize(&self, app: &AppHandle) -> Result<(), String> {
        let root = app.path().app_data_dir().map_err(|e| e.to_string())?;
        std::fs::create_dir_all(&root).map_err(|e| e.to_string())?;
        let path = root.join("session-operations.json");
        let mut book = match std::fs::read(&path) {
            Ok(bytes) => serde_json::from_slice::<Book>(&bytes)
                .map_err(|e| format!("Cannot read session operations: {e}"))?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Book::default(),
            Err(e) => return Err(e.to_string()),
        };
        book.interrupt(&room::now_iso());
        let journal = Journal {
            path: Some(path),
            book,
        };
        save(&journal)?;
        *self.journal.lock() = journal;
        Ok(())
    }
    pub fn is_closing(&self) -> bool {
        self.closing.load(Ordering::SeqCst)
    }
    pub fn close(&self, app: &AppHandle) {
        self.closing.store(true, Ordering::SeqCst);
        let mut journal = self.journal.lock();
        journal.book.interrupt(&room::now_iso());
        if let Err(error) = save(&journal) {
            crate::room_log::report(app, error);
        }
    }
    pub fn connected(
        &self,
        origin: &str,
        socket: &str,
        topic: &str,
        account: &str,
        capability: &str,
        launch: Option<&str>,
    ) {
        self.connections.lock().insert(
            origin.into(),
            Connection {
                socket: socket.into(),
                topic: topic.into(),
                account: account.into(),
                generation: Some(capability.to_owned()),
                launch: launch.map(str::to_owned),
            },
        );
    }
    pub fn disconnected(&self, origin: &str, socket: &str) {
        let mut connections = self.connections.lock();
        if connections.get(origin).is_some_and(|c| c.socket == socket) {
            connections.remove(origin);
        }
    }
    fn matches(&self, app: &AppHandle, connection: &Connection, pty: &str) -> bool {
        let seats = app.state::<RoomSeats>();
        let live = seats
            .running_pty(&connection.topic, &connection.account)
            .as_deref()
            == Some(pty)
            && app.state::<PtyState>().is_running(pty);
        connection.matches_live(
            live,
            seats
                .generation_of(&connection.topic, &connection.account)
                .as_deref(),
            seats
                .launch_id_of(&connection.topic, &connection.account, pty)
                .as_deref(),
        )
    }
    fn room_connected(&self, app: &AppHandle, topic: &str, account: &str, pty: &str) -> bool {
        self.connections
            .lock()
            .values()
            .any(|c| c.topic == topic && c.account == account && self.matches(app, c, pty))
    }

    pub(crate) fn seat_activated(
        &self,
        app: &AppHandle,
        topic: &str,
        account: &str,
        pty: &str,
        eligible_for_welcome: bool,
    ) {
        if !self.startup_welcomes.lock().reserve(account, eligible_for_welcome) {
            return;
        }
        let (app, topic, account, pty) = (
            app.clone(), topic.to_string(), account.to_string(), pty.to_string(),
        );
        tauri::async_runtime::spawn(async move {
            if !await_startup(&app, &topic, &account, &pty).await {
                return;
            }
            let Some(at) = terminal_input::at(&room::now_iso()) else { return };
            let message_id = uuid::Uuid::new_v4().to_string();
            let text = terminal_input::private_app_prompt(
                room::APP_SPEAKER,
                &message_id,
                &at,
                "部屋に参加できました。部屋のみんなに、ひとこと挨拶してください。",
            );
            deliver_private(&app, &pty, mcp_config::prompt_hold::Item {
                message_id, text, launch_bound: true,
            });
        });
    }
    /// Also checked by the socket's launch admission before dispatch. This check
    /// excludes unaffiliated clients and sockets from a seat that already ended.
    pub fn authorize(&self, app: &AppHandle, origin: &str, socket: &str) -> Result<(), String> {
        let connections = self.connections.lock();
        let connection = connections
            .get(origin)
            .filter(|c| c.socket == socket)
            .ok_or("Only a connected account session may control sessions")?;
        let pty = app
            .state::<RoomSeats>()
            .running_pty(&connection.topic, &connection.account)
            .ok_or("Requester's session is not running")?;
        connection.authorize(
            socket,
            app.state::<PtyState>().is_running(&pty),
            app.state::<RoomSeats>()
                .generation_of(&connection.topic, &connection.account)
                .as_deref(),
            app.state::<RoomSeats>()
                .launch_id_of(&connection.topic, &connection.account, &pty)
                .as_deref(),
        )
    }
    fn operation_value(&self, app: &AppHandle, operation: &Operation) -> Value {
        let mut result = serde_json::to_value(operation).unwrap_or(Value::Null);
        let pty = operation.new_pty_id.as_deref();
        result["process_running"] =
            json!(pty.is_some_and(|id| app.state::<PtyState>().is_running(id)));
        result["room_connected"] = json!(pty.is_some_and(|id| self.room_connected(
            app,
            &operation.request.topic_id,
            &operation.request.account_id,
            id
        )));
        result
    }
    pub fn status(&self, app: &AppHandle, id: &str) -> Result<Value, String> {
        let op = self
            .journal
            .lock()
            .book
            .operations
            .get(id)
            .cloned()
            .ok_or("Unknown operation_id")?;
        Ok(self.operation_value(app, &op))
    }
    pub fn list(&self, app: &AppHandle) -> Result<Value, String> {
        let config = config::read_config(app)?;
        let accounts: Vec<_> = config
            .accounts
            .iter()
            .map(|a| {
                json!({
                    "account_id": a.id, "name": a.address_name(), "kind": a.kind,
                    "launchable": !matches!(a.kind, AccountKind::Admin | AccountKind::Mcp),
                })
            })
            .collect();
        let seats: Vec<_> = app.state::<RoomSeats>().seated(&app.state::<PtyState>()).iter().map(|seat| {
            let running = seat.session.as_ref();
            json!({ "topic_id": seat.topic_id, "account_id": seat.account_id,
                "state": if running.is_some() { "running" } else { "starting" },
                "pty_id": running.map(|s| &s.pty_id), "started_at": running.map(|s| &s.started_at),
                "resumed_from": running.and_then(|s| s.resumed_from.as_deref()),
                "room_connected": running.is_some_and(|s| self.room_connected(app, &seat.topic_id, &seat.account_id, &s.pty_id)),
            })
        }).collect();
        Ok(
            json!({ "accounts": accounts, "topics": app.state::<RoomState>().open_topics(), "seats": seats }),
        )
    }
    pub fn accept(
        &self,
        app: &AppHandle,
        request: Request,
        account: &str,
        topic: &str,
        name: &str,
    ) -> Result<Value, String> {
        if self.is_closing() {
            return Err("Pullcept is closing".into());
        }
        let id = request.operation_id.clone();
        let is_new = {
            let mut journal = self.journal.lock();
            let path = journal.path.clone();
            journal.book.accept_durable(
                request,
                account,
                topic,
                name,
                &room::now_iso(),
                |book| save_book(path.as_ref(), book),
            )?
        };
        if is_new {
            let worker_app = app.clone();
            let worker_id = id.clone();
            // Owned by the app runtime, never by serve_participant or a sidecar.
            tauri::async_runtime::spawn_blocking(move || {
                let state = worker_app.state::<SessionControl>();
                state.execute(&worker_app, &worker_id);
            });
        }
        self.status(app, &id)
    }
    fn update(
        &self,
        app: &AppHandle,
        id: &str,
        status: &str,
        pty: Option<String>,
        error: Option<String>,
    ) -> Result<(), String> {
        let mut journal = self.journal.lock();
        let op = journal
            .book
            .operations
            .get_mut(id)
            .ok_or("Unknown operation_id")?;
        if self.is_closing() {
            return Err("Pullcept is closing; operation interrupted".into());
        }
        op.status = status.into();
        op.updated_at = room::now_iso();
        op.new_pty_id = pty;
        op.error = error;
        if let Err(err) = save(&journal) {
            let op = journal
                .book
                .operations
                .get_mut(id)
                .ok_or("Unknown operation_id")?;
            if status == "running" {
                op.status = "failed".into();
            }
            op.error = Some(format!("Operation record save failed: {err}"));
            crate::room_log::report(app, err.clone());
            return Err(err);
        }
        Ok(())
    }
    fn notice(&self, app: &AppHandle, id: &str) {
        let Some(op) = self.journal.lock().book.operations.get(id).cloned() else {
            return;
        };
        let account = config::read_config(app).ok().and_then(|config| {
            config.accounts.into_iter().find(|a| a.id == op.request.account_id)
        });
        let target = account.as_ref().map_or("不明なアカウント", |a| a.address_name());
        let content = mcp_config::session_control::notice_text(
            &op.requester_name,
            target,
            op.requester_account == op.request.account_id,
            op.request.action,
            &op.status,
            op.error.as_deref(),
            id,
        );
        let room = app.state::<RoomState>();
        let pending = room.restart_pending(&op.request);
        let replacement = op.new_pty_id.as_ref().filter(|_| pending && op.status == "process_started");
        if pending && replacement.is_none() {
            room.cancel_restart(&op.request);
        }
        room::post_app_notice(app, &room, &op.requester_topic, &content, None);
        if let Some(pty) = replacement {
            defer_restart_intake(app.clone(), op.request.clone(), pty.clone());
        }
        let _ = app.emit("session-operation", self.operation_value(app, &op));
    }
    fn execute(&self, app: &AppHandle, id: &str) {
        let seats = app.state::<RoomSeats>();
        let _guard = seats.lifecycle.lock();
        if self.update(app, id, "running", None, None).is_err() {
            self.notice(app, id);
            return;
        }
        let Some(op) = self.journal.lock().book.operations.get(id).cloned() else {
            return;
        };
        let result = self.run(app, &op.request);
        let (status, pty, error) = match result {
            Ok(Some(pty)) => ("process_started", Some(pty), None),
            Ok(None) => ("stopped", None, None),
            Err(err) => ("failed", None, Some(err)),
        };
        if let Err(err) = self.update(app, id, status, pty, error) {
            crate::room_log::report(app, err);
        }
        self.notice(app, id);
        let _ = app.emit("session-seats-changed", ());
    }
    fn run(&self, app: &AppHandle, request: &Request) -> Result<Option<String>, String> {
        if self.is_closing() {
            return Err("Pullcept is closing".into());
        }
        let account = config::read_config(app)?
            .accounts
            .into_iter()
            .find(|a| a.id == request.account_id)
            .ok_or("Unknown configured account")?;
        if matches!(account.kind, AccountKind::Admin | AccountKind::Mcp) {
            return Err("Target account is not a launchable session".into());
        }
        mcp_config::session_control::execute(request, &mut AppDriver { app, account })
    }
}

/// Submit the restart FIFO one turn at a time through the normal input gates.
/// Missing acknowledgments and launch changes leave the remainder in history.
fn defer_restart_intake(app: AppHandle, request: Request, pty: String) {
    tauri::async_runtime::spawn(async move {
        if await_startup(&app, &request.topic_id, &request.account_id, &pty).await
            && replay_restart_intake(&app, &request, &pty).await
        {
            return;
        }
        app.state::<RoomState>().cancel_restart(&request);
    });
}

async fn replay_restart_intake(app: &AppHandle, request: &Request, pty: &str) -> bool {
    let room = app.state::<RoomState>();
    let hooks = app.state::<crate::hook_activity::HookSeats>();
    let control = app.state::<SessionControl>();
    let topic = &request.topic_id;
    let account = &request.account_id;
    let begin = Instant::now();
    let codex = crate::codex_app_server::takes_prompt_turns(app, pty);
    let mut previous = None::<String>;
    while begin.elapsed() < Duration::from_secs(60) && !control.is_closing() {
        if !room.restart_pending(request) || !control.room_connected(app, topic, account, pty) {
            return false;
        }
        let waiting = match crate::codex_app_server::prompt_free(app, pty) {
            // A Codex seat: the turn the last post began has ended (#686).
            Some(free) => !free,
            None if codex => return false,
            None => previous.as_deref().is_some_and(|id| !hooks.can_follow_message(topic, account, pty, id)),
        };
        if waiting {
            tokio::time::sleep(Duration::from_millis(100)).await;
            continue;
        }
        let Some(item) = room.next_restart_post(request) else { return true };
        previous = Some(item.message_id.clone());
        if !deliver_private(app, pty, item) {
            return false;
        }
    }
    false
}

/// Type a private prompt into a Claude Code seat's terminal, or start it as a
/// turn on an app-server Codex seat's thread (#686). False = not delivered;
/// the caller leaves what remains in room history.
pub(crate) fn deliver_private(app: &AppHandle, pty: &str, item: mcp_config::prompt_hold::Item) -> bool {
    if crate::codex_app_server::takes_prompt_turns(app, pty) {
        return crate::codex_app_server::offer_prompt(app, pty, item.text);
    }
    crate::hook_activity::type_or_keep(app, pty, item)
}

/// A Claude Code launch is ready once its first status line is a second old.
/// An app-server Codex seat's thread is ready from adoption, since the prompt
/// goes to the thread and not to its TUI (#686). Both also wait for the
/// launch's authenticated room connection.
async fn await_startup(app: &AppHandle, topic: &str, account: &str, pty: &str) -> bool {
    let queued_at = Instant::now();
    let control = app.state::<SessionControl>();
    let codex = crate::codex_app_server::takes_prompt_turns(app, pty);
    loop {
        let current = !control.is_closing()
            && app.state::<RoomSeats>().running_pty(topic, account).as_deref() == Some(pty)
            && app.state::<PtyState>().is_running(pty);
        let ready_since = if codex {
            Some(queued_at.elapsed())
        } else {
            app.state::<crate::claude_limit::ClaudeLimits>()
                .first_statusline(topic, account, pty)
                .map(|at| at.elapsed())
        };
        match startup_delivery(current, queued_at.elapsed(), ready_since) {
            StartupDelivery::HistoryOnly => return false,
            StartupDelivery::Submit if control.room_connected(app, topic, account, pty) => return true,
            _ => tokio::time::sleep(Duration::from_millis(100)).await,
        }
    }
}

struct AppDriver<'a> {
    app: &'a AppHandle,
    account: config::Account,
}
impl mcp_config::session_control::Driver for AppDriver<'_> {
    fn current(
        &mut self,
        request: &Request,
    ) -> Result<Option<mcp_config::session_control::Current>, String> {
        if self
            .app
            .state::<RoomState>()
            .topic_of(&request.topic_id)
            .is_none()
        {
            return Err("Target topic is not open".into());
        }
        let seats = self.app.state::<RoomSeats>();
        let ptys = self.app.state::<PtyState>();
        let held = seats.seated(&ptys);
        let seat = held
            .iter()
            .find(|s| s.topic_id == request.topic_id && s.account_id == request.account_id);
        if seat.is_some_and(|s| s.session.is_none()) {
            return Err("Target seat is starting; wait for its PTY before controlling it".into());
        }
        Ok(seat.map(|seat| mcp_config::session_control::Current {
            pty_id: seat
                .session
                .as_ref()
                .map(|s| s.pty_id.clone())
                .unwrap_or("starting".into()),
            native_id: seat
                .session
                .as_ref()
                .and_then(|s| seats.native_id_of(&request.topic_id, &request.account_id, &s.pty_id))
                .flatten(),
            resumed_from: seat.session.as_ref().and_then(|s| s.resumed_from.clone()),
        }))
    }
    fn resume(&mut self, request: &Request) -> Result<String, String> {
        let topic = self
            .app
            .state::<RoomState>()
            .topic_of(&request.topic_id)
            .ok_or("Target topic is not open")?;
        let id = session::preflight_resume(self.app, &self.account, &topic)?;
        if let (Action::Restart, Some(pty)) = (request.action, request.expected_pty_id.as_deref()) {
            session::preflight_shared(self.app, &self.account, pty)?;
        }
        Ok(id)
    }
    fn stop(&mut self, request: &Request) -> Result<(), String> {
        let id = request
            .expected_pty_id
            .as_deref()
            .ok_or("Expected PTY required")?;
        if request.action == Action::Restart
            && (self.account.kind == AccountKind::ClaudeCode
                || crate::codex_app_server::takes_prompt_turns(self.app, id))
        {
            self.app.state::<RoomState>().begin_restart(request, id, &self.account);
        }
        self.app.state::<PtyState>().kill_exact(id)?;
        crate::codex_app_server::stop_one(self.app, id);
        Ok(())
    }
    fn start(
        &mut self,
        request: &Request,
        mode: Mode,
        resume_id: Option<&str>,
    ) -> Result<String, String> {
        let policy = match mode {
            Mode::Fresh => LaunchPolicy::Fresh,
            Mode::Resume => {
                LaunchPolicy::Resume(Some(resume_id.ok_or("Resume ID required")?.into()))
            }
        };
        let started = session::start_session_with_policy(
            self.app.clone(),
            self.app.state::<RoomState>(),
            self.app.state::<PtyState>(),
            self.app.state::<RoomSeats>(),
            self.account.clone(),
            request.topic_id.clone(),
            100,
            30,
            policy,
        )?;
        Ok(started.pty_id)
    }
}

#[cfg(all(test, windows))]
mod requirements_tests {
    use super::*;
    use crate::codex_requirement_tests::TestApp;

    fn request(topic: &str, account: &str) -> Request {
        Request {
            operation_id: "op".into(),
            action: Action::Start,
            topic_id: topic.into(),
            account_id: account.into(),
            expected_pty_id: None,
            mode: Some(Mode::Fresh),
        }
    }

    /// session-control R-2: the target is a configured account and an open
    /// topic, and a person (`admin`) or a local MCP server account is never one.
    /// Each refusal comes before anything is launched.
    #[test]
    fn a_person_an_mcp_server_an_unknown_account_or_a_closed_topic_is_not_a_target() {
        let app = TestApp::new();
        let app = app.handle();
        let open = app.state::<RoomState>().topic().topic_id;
        let dir = app.path().app_data_dir().unwrap();
        std::fs::create_dir_all(&dir).unwrap();
        let account = |id: &str, kind: &str| {
            json!({"id": id, "name": id, "command": "unused-fixture-cli", "args": [], "kind": kind, "cwd": dir})
        };
        let config = json!({"accounts": [
            account("person", "admin"), account("server", "mcp"), account("seat", "cli"),
        ]});
        std::fs::write(dir.join("config.json"), config.to_string()).unwrap();
        let control = SessionControl::default();
        for target in ["person", "server"] {
            let error = control.run(app, &request(&open, target)).unwrap_err();
            assert_eq!(error, "Target account is not a launchable session", "{target}");
        }
        assert_eq!(
            control.run(app, &request(&open, "nobody")).unwrap_err(),
            "Unknown configured account"
        );
        assert_eq!(
            control.run(app, &request("not-an-open-topic", "seat")).unwrap_err(),
            "Target topic is not open"
        );
        assert!(app.state::<RoomSeats>().seated(&app.state::<PtyState>()).is_empty());
        // The list says which accounts can be a target.
        let listed = control.list(app).unwrap();
        let launchable = |id: &str| {
            listed["accounts"]
                .as_array()
                .unwrap()
                .iter()
                .find(|a| a["account_id"] == id)
                .unwrap()["launchable"]
                .clone()
        };
        assert_eq!(launchable("person"), json!(false));
        assert_eq!(launchable("server"), json!(false));
        assert_eq!(launchable("seat"), json!(true));
    }
}
