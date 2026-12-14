use parking_lot::Mutex;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread::ThreadId;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Listener, Manager};

pub(crate) struct Scratch(PathBuf);

impl Scratch {
    pub(crate) fn new() -> Self {
        let path =
            std::env::temp_dir().join(format!("pullcept-codex-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir(&path).unwrap();
        Self(path)
    }

    pub(crate) fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub(crate) struct TestApp {
    app: tauri::App,
    data: PathBuf,
}

impl TestApp {
    pub(crate) fn new() -> Self {
        let mut context = tauri::generate_context!();
        context.config_mut().identifier =
            format!("org.liplus-project.pullcept.test-{}", uuid::Uuid::new_v4());
        context.config_mut().app.windows.clear();
        let app = tauri::Builder::default()
            .any_thread()
            .manage(crate::room::RoomState::new())
            .manage(crate::session::RoomSeats::new())
            .manage(crate::pty::PtyState::new())
            .manage(crate::codex_app_server::CodexServers::new())
            .manage(crate::codex_limit::CodexLimits::new())
            .manage(crate::claude_limit::ClaudeLimits::default())
            .manage(crate::room::UsageBook::default())
            .manage(crate::room_status::StatusBook::default())
            .manage(crate::room_status::PlanBook::default())
            .manage(crate::hook_activity::HookSeats::new())
            .manage(crate::session_control::SessionControl::default())
            .build(context)
            .unwrap();
        let data = app.path().app_data_dir().unwrap();
        Self { app, data }
    }

    pub(crate) fn handle(&self) -> &tauri::AppHandle {
        self.app.handle()
    }
}

impl Drop for TestApp {
    fn drop(&mut self) {
        self.app.state::<crate::pty::PtyState>().kill_all();
        crate::codex_app_server::stop_all(self.app.handle());
        let _ = std::fs::remove_dir_all(&self.data);
    }
}

const DELIVER: &str = "test-deliver-queued";

/// Every payload of one app event, heard from the moment this is made.
///
/// An event emitted while tauri is handing another one to its Rust listeners is
/// put in a queue, and the queue is handed on only by a later event that has a
/// listener (`event/listener.rs`, tauri 2.13.1). One left there at a test's last
/// emit would never be heard (#763), so every read has the queue handed on first.
pub(crate) struct Events {
    app: AppHandle,
    /// Each payload, and the thread it was heard on.
    heard: Arc<Mutex<Vec<(ThreadId, Value)>>>,
    /// The thread `DELIVER` was last heard on.
    delivered: Arc<Mutex<Option<ThreadId>>>,
}

impl Events {
    /// `pause` is how long the listener takes over each event.
    pub(crate) fn of(app: &AppHandle, name: &str, pause: Duration) -> Self {
        let heard = Arc::new(Mutex::new(Vec::new()));
        let into = Arc::clone(&heard);
        app.listen(name.to_string(), move |event| {
            std::thread::sleep(pause);
            let payload = serde_json::from_str(event.payload()).unwrap();
            into.lock().push((std::thread::current().id(), payload));
        });
        let delivered = Arc::new(Mutex::new(None));
        let on = Arc::clone(&delivered);
        app.listen(DELIVER, move |_| *on.lock() = Some(std::thread::current().id()));
        Self { app: app.clone(), heard, delivered }
    }

    /// What had been emitted when this was called: the payloads heard by then,
    /// and those in the queue. One still with its listener, or emitted while
    /// this hands the queue on, is left out, so that an answer sent ahead of
    /// its event does not pass for one sent after it.
    pub(crate) fn read(&self) -> Vec<Value> {
        let before = self.heard.lock().len();
        let here = std::thread::current().id();
        // Heard on this thread, the emit was not queued itself, and has handed
        // the queue on, on this thread too, by the time it returns.
        wait_for("the queued events to be handed on", || {
            *self.delivered.lock() = None;
            self.app.emit(DELIVER, ()).unwrap();
            (*self.delivered.lock() == Some(here)).then_some(())
        });
        let heard = self.heard.lock();
        let taken = heard.iter().enumerate().filter(|(at, (on, _))| *at < before || *on == here);
        taken.map(|(_, (_, payload))| payload.clone()).collect()
    }
}

pub(crate) fn wait_for<T>(description: &str, read: impl FnMut() -> Option<T>) -> T {
    wait_within(Duration::from_secs(10), description, read)
}

/// `wait_for` with a limit of the caller's own.
pub(crate) fn wait_within<T>(
    limit: Duration,
    description: &str,
    mut read: impl FnMut() -> Option<T>,
) -> T {
    let end = Instant::now() + limit;
    loop {
        if let Some(value) = read() {
            return value;
        }
        assert!(Instant::now() < end, "timed out waiting for {description}");
        std::thread::sleep(Duration::from_millis(20));
    }
}
