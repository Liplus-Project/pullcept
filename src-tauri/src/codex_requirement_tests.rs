use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use tauri::Manager;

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
