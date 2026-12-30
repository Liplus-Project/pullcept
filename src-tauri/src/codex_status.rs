//! A Codex CLI seat's five panel values, read off its rollout (#283).
//!
//! Codex has no status-line command to put on the launch line (#155 is Claude
//! Code's), so the app reads the values out of the file the CLI writes them
//! into. What is read and how is `mcp_config::codex::status`, which holds no
//! tauri so that it can be tested; what stays here is the part that needs the
//! app — which seat, which file, and when to stop.
//!
//! **One thread per Codex launch, polling.** Every `POLL` it asks the seat for
//! the native id (`RoomSeats::native_id_of`); a fresh launch has none until the
//! first `SessionStart` callback (`/hooks/codex-session`), and the file may
//! appear after that, so both are looked for again on every round rather than
//! once. A missing id, a missing file and a read error are all the same answer:
//! nothing this round, look again next round. Nothing here stops the session or
//! the launch. A file being read is looked for again every `SEARCH_SLOW`
//! rounds: a conversation can go on in another file (#598), and the reading
//! moves to it, keeping what was read before.
//!
//! The thread ends when its launch no longer holds the seat or its PTY has
//! exited. The panel then keeps the last values, as it does for a Claude Code
//! seat whose session has ended (docs/requirements/claude-status-line.md R-12).
//!
//! What reaches the screen is the same `session-stats` the status-line receiver
//! emits (`SessionStats::emit`), carrying the five as read so far and 制限中,
//! sent every round so that a reloaded webview picks them up again (#374).
//!
//! **The same round drives the seat's usage limit** (#294, `codex_limit`):
//! the turn start, the turn end and the reset each read leaves behind are
//! handed to the seat's `Limiter`, which stops the seat, asks the app-server
//! when a question is due, and types the resume. The question does not wait
//! for the rollout: a seat that starts stopped (#312) is asked on the first
//! round, before its CLI has written anything. The limit in memory is the
//! launch's, like this thread; the seat's mark outlives it (#312).

use crate::codex_limit::Limiter;
use crate::pty::PtyState;
use crate::session::RoomSeats;
use mcp_config::codex::status::{Status, Tail};
use std::path::PathBuf;
use std::time::Duration;
use tauri::Manager;

/// How often the rollout is looked at. The CLI writes a `token_count` per model
/// answer; a second behind it is well inside what a person reads the panel at.
const POLL: Duration = Duration::from_secs(1);

/// The native id a watcher is following, its rollout once found, and the
/// reading of it once placed.
struct Followed {
    id: String,
    /// The file the reading's offset is in.
    path: Option<PathBuf>,
    tail: Option<Tail>,
    /// The last read of `path` failed: look for the rollout again.
    lost: bool,
    /// Rounds since the rollout was last found (`SEARCH_EVERY_AFTER`).
    rounds: u32,
}

/// After this many rounds without the file, it is looked for every
/// `SEARCH_SLOW` rounds instead of every round. Finding it walks the
/// `sessions/` tree, and a CLI configured not to write a rollout would
/// otherwise have that walk run every second for the life of the session.
const SEARCH_EVERY_AFTER: u32 = 60;
/// Also how often a rollout being read is looked for again, in case the
/// conversation has gone on in another file (#598).
const SEARCH_SLOW: u32 = 10;

impl Followed {
    /// Whether this round looks for the rollout.
    fn search_due(&mut self) -> bool {
        self.rounds = self.rounds.saturating_add(1);
        if self.path.is_some() && !self.lost {
            return self.rounds % SEARCH_SLOW == 0;
        }
        self.rounds <= SEARCH_EVERY_AFTER || self.rounds % SEARCH_SLOW == 0
    }

    /// Read `found` from here on. Whether any value changed.
    ///
    /// The first file found is placed at the resume's length when it is the
    /// file the resume went back into, and at its start otherwise. The same
    /// file found again keeps the offset it had reached, after a failed read
    /// too. Another file is the conversation going on there (#598): what is
    /// left of the old one is read first, then the new one from its start,
    /// holding what was read so far.
    fn place(&mut self, found: PathBuf, resumed: &Option<(PathBuf, u64)>) -> bool {
        self.rounds = 0;
        self.lost = false;
        let start = match resumed {
            Some((file, length)) if *file == found => *length,
            _ => 0,
        };
        let mut changed = false;
        match (self.tail.as_mut(), self.path.as_deref()) {
            (None, _) => self.tail = Some(Tail::new(start)),
            (Some(tail), Some(old)) if *old != found => {
                changed = tail.read(old).unwrap_or(false);
                tail.moved(start);
            }
            _ => {}
        }
        self.path = Some(found);
        changed
    }
}

/// Start watching one launch's rollout.
///
/// `home` is the `CODEX_HOME` the seat runs under. `resumed` is the rollout a
/// resume went back into and its length at launch: reading starts there, so
/// the last run's values are not shown as this one's. Any other file this
/// launch ends up writing is read from its start.
///
/// The limiter is already in the table (`Limiter::open`). A seat it started
/// stopped is shown 制限中 once, here, since nothing turns over to send it.
pub fn watch(limiter: Limiter, home: PathBuf, resumed: Option<(PathBuf, u64)>) {
    let (app, pty_id) = (limiter.app.clone(), limiter.pty_id.clone());
    let spawned = std::thread::Builder::new()
        .name("codex-status".into())
        .spawn(move || {
            if limiter.is_limited() {
                limiter.stats(&Status::default()).emit(&limiter.app);
            }
            follow(&limiter, &home, resumed);
            limiter.forget();
        });
    if let Err(err) = spawned {
        // The session runs without its five values, which read `—`, and
        // without its limit being watched: no resume is typed into it.
        app.state::<crate::codex_limit::CodexLimits>().forget(&pty_id);
        eprintln!("[codex-status] watcher could not start: {err}");
    }
}

/// The watcher's rounds, until the launch leaves the seat or its PTY ends.
fn follow(limiter: &Limiter, home: &std::path::Path, resumed: Option<(PathBuf, u64)>) {
    let (app, topic_id, account_id, pty_id) = (
        &limiter.app,
        &limiter.topic_id,
        &limiter.account_id,
        &limiter.pty_id,
    );
    let mut followed: Option<Followed> = None;
    loop {
        std::thread::sleep(POLL);
        if !app.state::<PtyState>().is_running(pty_id) {
            return;
        }
        let Some(native) = app
            .state::<RoomSeats>()
            .native_id_of(topic_id, account_id, pty_id)
        else {
            return;
        };
        if let Some(id) = native {
            read(&mut followed, id, home, &resumed);
        }
        let mut tail = followed.as_mut().and_then(|f| f.tail.as_mut());
        // When the figures were received, changed or not (#364). Before the
        // round: a question the round puts is newer than what was just read,
        // and its windows stand over the rollout's (#496).
        if let Some(tail) = tail.as_deref_mut() {
            if tail.take_context_read() {
                app.state::<crate::room::UsageBook>().record_context(topic_id, account_id, tail.status.context);
            }
            if tail.take_limits_read() {
                limiter.received_usage(&tail.status);
            }
        }
        // Every round, read or not, and with no rollout yet: a stopped seat's
        // due question does not wait for the file to move, or to exist.
        let _ = match tail.as_deref_mut() {
            Some(tail) => limiter.round(tail.take_turn_started(), tail.take_turn_end(), tail.resets_at),
            None => limiter.round(false, None, None),
        };
        // Every round, changed or not (#374): a reloaded webview has no stats
        // until it is sent them, and 制限中 is one of them. The Claude seat's
        // watcher replays the same way (`claude_limit::emit_current`).
        let none = Status::default();
        let status = tail.as_deref().map_or(&none, |tail| &tail.status);
        limiter.stats(status).emit(app);
    }
}

/// One round's reading of the rollout of `id`: found if it was not, looked
/// for again now and then in case it went on in another file, then read
/// forward. Whether any of the five changed.
fn read(
    followed: &mut Option<Followed>,
    id: String,
    home: &std::path::Path,
    resumed: &Option<(PathBuf, u64)>,
) -> bool {
    if followed.as_ref().is_none_or(|f| f.id != id) {
        *followed = Some(Followed {
            id,
            path: None,
            tail: None,
            lost: false,
            rounds: 0,
        });
    }
    let Some(f) = followed.as_mut() else {
        return false;
    };
    let mut changed = false;
    if f.search_due() {
        if let Some(found) = mcp_config::codex::transcript(home, &f.id) {
            changed = f.place(found, resumed);
        }
    }
    if f.lost {
        return changed;
    }
    let (Some(tail), Some(path)) = (f.tail.as_mut(), f.path.as_deref()) else {
        return changed;
    };
    match tail.read(path) {
        Ok(read) => changed | read,
        // Gone or unreadable for now: find it again next round. The
        // reading so far is kept; a file replaced under the same
        // name is read from its start (`Tail::read`).
        Err(_) => {
            f.lost = true;
            changed
        }
    }
}

#[cfg(all(test, windows))]
mod requirements_tests {
    use super::*;
    use crate::codex_requirement_tests::Scratch;
    use std::{fs, io::Write};

    const THREAD: &str = "00000000-0000-4000-8000-000000000001";

    fn rollout(home: &std::path::Path, time: &str) -> PathBuf {
        let day = home.join("sessions/2026/01/01");
        fs::create_dir_all(&day).unwrap();
        day.join(format!("rollout-{time}-{THREAD}.jsonl"))
    }

    fn model_line(model: &str) -> String {
        format!("{}\n", serde_json::json!({"type":"turn_context", "payload":{"model":model}}))
    }

    #[test]
    fn resumed_watch_skips_old_values_and_reads_a_continuation_from_byte_zero() {
        let scratch = Scratch::new();
        let old = rollout(scratch.path(), "2026-01-01T00-00-00");
        fs::write(&old, model_line("previous-launch")).unwrap();
        let resume = Some((old.clone(), fs::metadata(&old).unwrap().len()));
        let mut followed = None;
        assert!(!read(&mut followed, THREAD.into(), scratch.path(), &resume));
        let model = |followed: &Option<Followed>| {
            followed.as_ref().unwrap().tail.as_ref().unwrap().status.model.clone()
        };
        assert_eq!(model(&followed), None);

        let mut append = fs::OpenOptions::new().append(true).open(&old).unwrap();
        append.write_all(model_line("resumed-launch").as_bytes()).unwrap();
        assert!(read(&mut followed, THREAD.into(), scratch.path(), &resume));
        assert_eq!(model(&followed).as_deref(), Some("resumed-launch"));

        let next = rollout(scratch.path(), "2026-01-01T00-00-01");
        fs::write(&next, model_line("continued-launch")).unwrap();
        for _ in 1..SEARCH_SLOW {
            read(&mut followed, THREAD.into(), scratch.path(), &resume);
        }
        assert_eq!(model(&followed).as_deref(), Some("continued-launch"));
    }

    #[test]
    fn missing_rollout_retries_each_round_then_slows_until_the_file_appears() {
        let scratch = Scratch::new();
        let mut followed = None;
        assert_eq!(POLL, Duration::from_secs(1));
        for _ in 0..60 {
            assert!(!read(&mut followed, THREAD.into(), scratch.path(), &None));
        }
        let path = rollout(scratch.path(), "2026-01-01T00-00-00");
        fs::write(&path, model_line("late-rollout")).unwrap();
        for _ in 0..9 {
            assert!(!read(&mut followed, THREAD.into(), scratch.path(), &None));
        }
        assert!(read(&mut followed, THREAD.into(), scratch.path(), &None));
        assert_eq!(followed.unwrap().path, Some(path));
    }
}
