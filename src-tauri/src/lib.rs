mod app_mcp;
mod character_editor;
mod codex_app_server;
mod codex_limit;
mod claude_limit;
mod codex_status;
mod config;
mod heartbeat;
mod hook_activity;
mod html_preview;
mod post_link;
mod pty;
mod room;
mod room_status;
mod room_log;
mod session;
mod session_control;
#[cfg(windows)]
mod single_instance;
mod webhook;
mod work_status;
#[cfg(all(test, windows))]
mod claude_requirements_tests;
#[cfg(all(test, windows))]
mod codex_requirement_tests;
#[cfg(windows)]
mod window_icon;

use app_mcp::McpServers;
use pty::PtyState;
use room::RoomState;
use session::RoomSeats;
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // Before any thread or child exists, so every child process inherits it
    // (`mcp_config::NO_CWD_EXE_ENV`).
    #[cfg(windows)]
    std::env::set_var(mcp_config::NO_CWD_EXE_ENV, "1");
    let builder = tauri::Builder::default();
    // First, so a second launch on the same data ends before anything starts.
    #[cfg(windows)]
    let builder = builder.plugin(single_instance::init());
    builder
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .manage(PtyState::new())
        .manage(RoomState::new())
        // Which account is in the room, so a second launch of one account is
        // refused rather than seating one identity twice (session::RoomSeats).
        .manage(RoomSeats::new())
        .manage(session_control::SessionControl::default())
        // The MCP servers the app runs itself, by name (#172).
        .manage(McpServers::new())
        .manage(html_preview::HtmlPreview::default())
        // The Codex seats stopped on their usage limit, and the posts the room
        // keeps back from them (#294).
        .manage(codex_limit::CodexLimits::new())
        .manage(claude_limit::ClaudeLimits::default())
        // Each seat's usage-limit figures as last received, read back by the
        // seat itself (#364).
        .manage(room::UsageBook::default())
        .manage(room_status::StatusBook::default())
        .manage(room_status::PlanBook::default())
        // Each Codex seat's own app-server, by its terminal (#299).
        .manage(codex_app_server::CodexServers::new())
        // What each Claude Code seat is doing, as its hooks tell it (#331).
        .manage(hook_activity::HookSeats::new())
        .setup(|app| {
            // Where an installed app's bundled sidecar is (#699), before
            // anything resolves it.
            if let Ok(dir) = app.path().resource_dir() {
                session::set_resource_dir(dir);
            }
            if let Err(error) = app.state::<session_control::SessionControl>().initialize(app.handle()) {
                eprintln!("[session-control] {error}");
            }
            #[cfg(windows)]
            for window in app.webview_windows().values() {
                let result = window
                    .hwnd()
                    .map_err(std::io::Error::other)
                    .and_then(|hwnd| window_icon::set_taskbar_icon(hwnd.0 as _));
                if let Err(err) = result {
                    eprintln!("[window] failed to set taskbar icon: {err}");
                }
            }
            // The room has to be listening before any session is started: the
            // port goes into the `.mcp.json` a session launch writes.
            let handle = app.handle().clone();
            let state = handle.state::<RoomState>().inner().clone();
            tauri::async_runtime::spawn(async move {
                match room::start(handle, state).await {
                    Ok(port) => eprintln!("[room] listening on 127.0.0.1:{port}"),
                    Err(err) => eprintln!("[room] failed to start: {err}"),
                }
            });
            // The servers listed in `mcp-servers.json`, the webhook bridge
            // among them: webhooks the app receives itself, posted into the
            // rooms (#169 / #172). Independent of the socket: a notice goes
            // through the room's own path, not over the wire.
            app_mcp::start_all(app.handle());
            // One timer for every seat's heartbeat (#683).
            heartbeat::start(app.handle());
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() == "main" && matches!(event, tauri::WindowEvent::Destroyed) {
                html_preview::close(window.app_handle());
            }
        })
        .invoke_handler(tauri::generate_handler![
            html_preview::html_preview,
            pty::spawn_pty,
            pty::write_pty,
            pty::resize_pty,
            pty::kill_pty,
            pty::kill_all_ptys,
            config::home_dir,
            config::load_config,
            config::save_config,
            config::account_env_text,
            config::seal_account_env,
            config::save_account_avatar,
            config::account_avatar,
            config::delete_account_avatar,
            config::save_sessions,
            config::load_sessions,
            room::room_port,
            room::room_participants,
            work_status::topic_status,
            work_status::update_topic_work,
            room::room_join,
            room::room_post,
            room::room_current_topic,
            room::room_new_topic,
            room::room_select_topic,
            room::room_delete_topic,
            room::room_stop_topic,
            room::room_archive_topic,
            room_log::room_unarchive_topic,
            room_log::room_topics,
            room_log::room_topic_log,
            room_log::room_search_topics,
            room_log::room_rename_topic,
            room_log::room_forget_session,
            room_log::room_attach_path,
            room_log::room_attach_bytes,
            room_log::room_attachments_dir,
            room_log::room_attachment,
            codex_app_server::remote::codex_remote_control,
            session::seated_accounts,
            session::parse_launch_options,
            session::launch_field_report,
            session::preview_launch_args,
            session::start_session,
            app_mcp::mcp_servers,
            app_mcp::save_mcp_server,
            app_mcp::create_mcp_server,
            app_mcp::delete_mcp_server,
            app_mcp::restart_mcp_server,
            app_mcp::open_mcp_servers_file,
            character_editor::open_character_file,
            character_editor::setup_codex_output_style,
            character_editor::save_character_file,
            character_editor::character_file_wearers,
            hook_activity::permission_answer,
            hook_activity::permission_requests,
            post_link::open_post_url,
            post_link::open_post_path,
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app, event| {
            // However the app is left, no seat's app-server outlives it (#299).
            if let tauri::RunEvent::Exit = event {
                app.state::<session_control::SessionControl>().close(app);
                let seats = app.state::<RoomSeats>();
                let _guard = seats.lifecycle.lock();
                app.state::<PtyState>().kill_all();
                codex_app_server::stop_all(app);
            }
        });
}
