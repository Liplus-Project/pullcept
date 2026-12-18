//! The heartbeat's timer and delivery (#683). Which seat is due when is
//! `mcp_config::heartbeat`; this reads the accounts and the seats, and hands
//! the heartbeat over the private path a restart's held posts take (#684,
//! #686): typed into a Claude Code seat's terminal, started as a turn on an
//! app-server Codex seat's thread. Nothing is posted to the room.
use crate::{
    config::{self, AccountKind},
    pty::PtyState,
    room,
    session::RoomSeats,
    session_control::SessionControl,
};
use mcp_config::heartbeat::{self, Outcome, Schedule, Seat, Settings};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};

/// How often the one timer looks at the seats.
const TICK: Duration = Duration::from_secs(15);
const LOG_FILE: &str = "heartbeat.log";

/// Start the app's one heartbeat timer.
pub fn start(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let mut schedule = Schedule::default();
        loop {
            tokio::time::sleep(TICK).await;
            if app.state::<SessionControl>().is_closing() {
                return;
            }
            tick(&app, &mut schedule);
        }
    });
}

fn tick(app: &AppHandle, schedule: &mut Schedule) {
    // Read at each tick, so a change in the account's window reaches a seat
    // already running. Unreadable: no seat gets one this tick.
    let accounts = config::read_config(app).map(|c| c.accounts).unwrap_or_default();
    let ptys = app.state::<PtyState>();
    let mut running = Vec::new();
    for seated in app.state::<RoomSeats>().seated(&ptys) {
        let Some(session) = seated.session else { continue };
        let account = accounts.iter().find(|a| a.id == seated.account_id);
        let pty = session.pty_id;
        let settings = account.filter(|a| a.heartbeat).and_then(|a| match a.kind {
            AccountKind::ClaudeCode => Some(Settings::new(a.heartbeat_minutes, &a.heartbeat_start)),
            // A hook-path Codex seat has no private path (#686).
            AccountKind::CodexCli if crate::codex_app_server::takes_prompt_turns(app, &pty) => {
                Some(Settings::new(a.heartbeat_minutes, &a.heartbeat_start))
            }
            _ => None,
        });
        let free = settings.is_some() && is_free(app, &seated.topic_id, &seated.account_id, &pty);
        // The account's instruction, read at the same tick as the settings (#777).
        let text = heartbeat::text(account.map(|a| a.heartbeat_text.as_str()).unwrap_or_default());
        running.push((Seat { topic: seated.topic_id, account: seated.account_id, settings, free }, pty, text));
    }
    let seats: Vec<Seat> = running.iter().map(|(seat, _, _)| seat.clone()).collect();
    for (seat, outcome) in schedule.tick(Instant::now(), heartbeat::local_seconds_of_day(), &seats) {
        let Some((_, pty, text)) =
            running.iter().find(|(s, _, _)| s.topic == seat.topic && s.account == seat.account)
        else {
            continue;
        };
        let result = match outcome {
            Outcome::Deliver if deliver(app, pty, text) => "delivered",
            Outcome::Deliver => "undelivered",
            Outcome::Busy => "skipped busy",
            Outcome::Early => "skipped before_start",
        };
        log(app, &format!("{} {result} topic={} account={} pty={pty}", room::now_iso(), seat.topic, seat.account));
    }
}

/// Neither working nor stopped on its usage limit.
fn is_free(app: &AppHandle, topic: &str, account: &str, pty: &str) -> bool {
    if crate::codex_app_server::takes_prompt_turns(app, pty) {
        return crate::codex_app_server::prompt_ready(app, pty) == Some(true)
            && !app.state::<crate::codex_limit::CodexLimits>().is_limited(pty);
    }
    app.state::<crate::hook_activity::HookSeats>().idle(topic, account, pty)
        && !app.state::<crate::claude_limit::ClaudeLimits>().is_limited(topic, account, pty)
}

fn deliver(app: &AppHandle, pty: &str, content: &str) -> bool {
    let Some(at) = terminal_input::at(&room::now_iso()) else { return false };
    let id = uuid::Uuid::new_v4().to_string();
    let text = terminal_input::private_app_prompt(room::APP_SPEAKER, &id, &at, content);
    crate::session_control::deliver_private(
        app,
        pty,
        mcp_config::prompt_hold::Item { message_id: id, text, launch_bound: true },
    )
}

/// One line of `logs/heartbeat.log`. A failure is dropped: the log observes.
fn log(app: &AppHandle, line: &str) {
    use std::io::Write;
    if let Some(mut file) = crate::room_log::open_probe(app, LOG_FILE) {
        let _ = file.write_all(format!("{line}\n").as_bytes());
    }
}
