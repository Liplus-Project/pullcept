//! One app per data directory (#727).
//!
//! A named event, made from the data directory's path, says whether an app is
//! already on that data. Creating and opening it is one step, so of two
//! launches at the same moment exactly one is first. A later launch signals
//! the event and ends; the first then brings its window to the front.
//!
//! Not `tauri-plugin-single-instance`: when this was written the app was on
//! tauri 2.11, and 2.4.5, the last that takes it, lets the second launch carry
//! on when the first has not made its message window yet. 2.5.5 fixes that and
//! needs tauri 2.12, so the tauri version no longer rules the plugin out (#646).
use sha2::{Digest, Sha256};
use std::{io, path::Path, ptr};
use tauri::{
    plugin::{Builder, TauriPlugin},
    AppHandle, Manager, Runtime,
};
use winapi::{
    shared::winerror::{ERROR_ACCESS_DENIED, ERROR_ALREADY_EXISTS},
    um::{
        errhandlingapi::{GetLastError, SetLastError},
        synchapi::{CreateEventW, SetEvent, WaitForSingleObject},
        winbase::{INFINITE, WAIT_OBJECT_0},
        winuser::{AllowSetForegroundWindow, ASFW_ANY},
    },
};

/// Register before every other plugin: plugins are set up in order, before the
/// windows are made and before the app's own `setup`.
pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("pullcept-single-instance")
        .setup(|app, _api| {
            match claim(&app.path().app_data_dir()?) {
                Ok(Some(event)) => {
                    let app = app.clone();
                    std::thread::spawn(move || {
                        while event.wait() {
                            let handle = app.clone();
                            let _ = app.run_on_main_thread(move || show(&handle));
                        }
                    });
                }
                Ok(None) => std::process::exit(0),
                Err(err) => eprintln!("[single-instance] cannot tell a second launch: {err}"),
            }
            Ok(())
        })
        .build()
}

/// The first app's event. Never closed: Windows drops it with the process, so
/// the data stays claimed until the app has finished closing.
struct Event(usize);

impl Event {
    /// Blocks until another launch signals; false when the wait itself fails.
    fn wait(&self) -> bool {
        unsafe { WaitForSingleObject(self.0 as _, INFINITE) == WAIT_OBJECT_0 }
    }
}

/// Claims `data` for this process. `None` when another app has it, which has
/// then been asked to come to the front.
fn claim(data: &Path) -> io::Result<Option<Event>> {
    let name: Vec<u16> = event_name(data).encode_utf16().chain([0]).collect();
    unsafe {
        SetLastError(0);
        // Auto-reset, so a signal sent before the first app waits is kept.
        let event = CreateEventW(ptr::null_mut(), 0, 0, name.as_ptr());
        match (event.is_null(), GetLastError()) {
            (false, ERROR_ALREADY_EXISTS) => {
                // This launch may take the foreground; the running app may not
                // unless it is handed over.
                AllowSetForegroundWindow(ASFW_ANY);
                SetEvent(event);
                Ok(None)
            }
            (false, _) => Ok(Some(Event(event as usize))),
            // It exists but belongs to an app run as administrator. The name
            // holds the data path, so it is the same data all the same.
            (true, ERROR_ACCESS_DENIED) => Ok(None),
            (true, code) => Err(io::Error::from_raw_os_error(code as i32)),
        }
    }
}

/// `Global\` reaches the same user's other Windows sessions. Another user has
/// another AppData, so another name. Hashed: a name may not hold a backslash.
fn event_name(data: &Path) -> String {
    let path = data.to_string_lossy().to_lowercase();
    format!("Global\\pullcept-{:x}", Sha256::digest(path.as_bytes()))
}

fn show<R: Runtime>(app: &AppHandle<R>) {
    // Not get_webview_window: it misses `main` while the side pane's child
    // view exists (html_preview.rs).
    if let Some(main) = app.get_window("main") {
        let _ = main.unminimize();
        let _ = main.set_focus();
    }
}

#[cfg(test)]
mod requirements_tests {
    use super::*;
    use std::process::{Child, Command};
    use std::time::{Duration, Instant};

    const CHILD: &str = "SINGLE_INSTANCE_TEST_IDENTIFIER";
    /// The exit code of a launch that went past the plugin.
    const STARTED: i32 = 7;

    fn builder(identifier: &str) -> (tauri::Builder<tauri::Wry>, tauri::Context) {
        let mut context = tauri::generate_context!();
        context.config_mut().identifier = identifier.into();
        context.config_mut().app.windows.clear();
        (tauri::Builder::default().any_thread().plugin(init()), context)
    }

    fn launch(identifier: &str) -> Child {
        Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "single_instance::requirements_tests::launched_again"])
            .env(CHILD, identifier)
            .spawn()
            .unwrap()
    }

    /// The other process of the test below; nothing to do when run by itself.
    #[test]
    fn launched_again() {
        let Ok(identifier) = std::env::var(CHILD) else { return };
        let (builder, context) = builder(&identifier);
        let _app = builder
            .plugin(
                Builder::<tauri::Wry>::new("after")
                    .setup(|_, _| std::process::exit(STARTED))
                    .build(),
            )
            .build(context);
        std::process::exit(STARTED + 1);
    }

    #[test]
    fn a_second_launch_ends_before_the_next_plugin_and_restores_the_first_window() {
        let identifier = format!("org.liplus-project.pullcept.test-{}", uuid::Uuid::new_v4());
        let (builder, context) = builder(&identifier);
        let mut app = builder.build(context).unwrap();
        let window = tauri::window::WindowBuilder::new(&app, "main")
            .inner_size(200.0, 100.0)
            .build()
            .unwrap();
        window.minimize().unwrap();
        assert!(window.is_minimized().unwrap());

        let mut other = launch(&format!("{identifier}-other"));
        assert_eq!(other.wait().unwrap().code(), Some(STARTED), "other data is not held back");
        assert!(window.is_minimized().unwrap());

        let mut second = launch(&identifier);
        assert_eq!(second.wait().unwrap().code(), Some(0), "the same data starts nothing");
        let end = Instant::now() + Duration::from_secs(10);
        while window.is_minimized().unwrap() {
            assert!(Instant::now() < end, "the first window was not restored");
            #[allow(deprecated)]
            app.run_iteration(|_, _| {});
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    #[test]
    fn the_name_follows_the_data_directory_and_not_the_letter_case() {
        let one = event_name(Path::new(r"C:\Users\a\AppData\Roaming\org.liplus-project.pullcept"));
        let same = event_name(Path::new(r"c:\users\A\appdata\roaming\org.liplus-project.pullcept"));
        let other_user = event_name(Path::new(r"C:\Users\b\AppData\Roaming\org.liplus-project.pullcept"));
        assert_eq!(one, same);
        assert_ne!(one, other_user);
        assert!(!one["Global\\".len()..].contains('\\'));
    }
}
