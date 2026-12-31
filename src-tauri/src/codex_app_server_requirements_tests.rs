use super::*;
use crate::codex_requirement_tests::{wait_for, Scratch, TestApp};
use std::fs;

fn native_request<'a>(
    exe: &'a str,
    home: &'a Path,
    token: &'a str,
    settings: &'a plan::ThreadSettings,
) -> Request<'a> {
    Request {
        shared_key: None,
        shared_home: None,
        shared_identity: None,
        remote_notice: None,
        thread_config: json!({}),
        credential: None,
        on_spawn: None,
        command: exe,
        server_args: plan::shared_server_args(
            vec!["-c".into(), "cli_auth_credentials_store='file'".into()],
            &token_sha256(token),
        ),
        cwd: home,
        thread_cwd: home,
        env: vec![("CODEX_HOME".into(), home.to_string_lossy().into_owned())],
        instructions: None,
        hook_keys: &[],
        settings,
        resume: None,
        token,
        remote_enabled: false,
    }
}

#[test]
fn abandoned_launch_removes_its_thread_before_stopping_the_native_server() {
    let scratch = Scratch::new();
    let app = TestApp::new();
    let exe = std::env::var("CODEX_TEST_NATIVE").unwrap();
    let token = new_token();
    let settings = plan::ThreadSettings::default();
    let started = start(
        app.handle(),
        native_request(&exe, scratch.path(), &token, &settings),
    )
    .unwrap();
    let thread = started.thread_id.clone();
    let child = Arc::clone(&started.server.child);
    let rollout = wait_for("the created rollout", || {
        mcp_config::codex::transcript(scratch.path(), &thread)
    });
    started.abandon();
    assert!(child.lock().try_wait().unwrap().is_some());
    assert!(
        !rollout.exists(),
        "the just-created conversation was deleted before shutdown"
    );
}

#[test]
fn windows_job_stops_the_server_when_its_app_process_exits() {
    const WORKER_ROOT: &str = "PULLCEPT_CODEX_JOB_TEST_ROOT";
    if let Some(root) = std::env::var_os(WORKER_ROOT) {
        let root = std::path::PathBuf::from(root);
        let exe = std::env::var("CODEX_TEST_NATIVE").unwrap();
        let token = new_token();
        let settings = plan::ThreadSettings::default();
        let request = native_request(&exe, &root, &token, &settings);
        let (mut server, port) = spawn(&request, &Arc::new(AtomicBool::new(false))).unwrap();
        fs::write(root.join("process.txt"), format!("{} {port}", server.id())).unwrap();
        std::thread::park_timeout(Duration::from_secs(20));
        stop_tree(&mut server);
        return;
    }
    struct Worker(Child);
    impl Drop for Worker {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
    let scratch = Scratch::new();
    let mut worker = Worker(Command::new(std::env::current_exe().unwrap())
        .args(["--nocapture", "--exact", "codex_app_server::requirements_tests::windows_job_stops_the_server_when_its_app_process_exits"])
        .env(WORKER_ROOT, scratch.path()).stdout(Stdio::null()).spawn().unwrap());
    let (pid, port) = wait_for("the worker's native server", || {
        let process = fs::read_to_string(scratch.path().join("process.txt")).ok()?;
        let (pid, port) = process.split_once(' ')?;
        Some((pid.parse::<u32>().ok()?, port.parse::<u16>().ok()?))
    });
    let address = ("127.0.0.1", port);
    assert!(TcpStream::connect(address).is_ok());
    worker.0.kill().unwrap();
    worker.0.wait().unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    while TcpStream::connect(address).is_ok() {
        if Instant::now() >= deadline {
            let _ = Command::new("taskkill")
                .args(["/PID", &pid.to_string(), "/T", "/F"])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
            panic!("the native server survived the app process's exit");
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn shared_thread_disables_other_room_mcps_and_keeps_the_own_and_non_room_servers() {
    let scratch = Scratch::new();
    let app = TestApp::new();
    let exe = std::env::var("CODEX_TEST_NATIVE").unwrap();
    let token = new_token();
    let settings = plan::ThreadSettings::default();
    let peer = scratch.path().join("mcp.cjs");
    fs::write(&peer, r#"
const input = require('node:readline').createInterface({input: process.stdin});
input.on('line', line => {
  const req = JSON.parse(line);
  if (req.id === undefined) return;
  let result = {};
  if (req.method === 'initialize') result = {protocolVersion: '2024-11-05', serverInfo: {name: 'fixture', version: '1'}, capabilities: {tools: {}}};
  if (req.method === 'tools/list') result = {tools: [{name: 'fixture_tool', inputSchema: {type: 'object'}}]};
  console.log(JSON.stringify({jsonrpc: '2.0', id: req.id, result}));
});
"#).unwrap();
    let own = "pullcept-room-fixture-own";
    let other = "pullcept-room-fixture-other";
    let encoded_path = mcp_config::codex::instruction_value(&peer.to_string_lossy());
    fs::write(scratch.path().join("config.toml"), format!(
        "[mcp_servers.{other}]\ncommand='node'\nargs=[{encoded_path}]\n[mcp_servers.utility]\ncommand='node'\nargs=[{encoded_path}]\n"
    )).unwrap();
    let mut request = native_request(&exe, scratch.path(), &token, &settings);
    request.shared_key = Some("test-process".into());
    request.shared_home = Some(scratch.path().to_string_lossy().into_owned());
    request.shared_identity = Some("fixture-user".into());
    request.thread_config =
        json!({(format!("mcp_servers.{own}")): {"command":"node", "args":[peer], "enabled":true}});
    let mut started = start(app.handle(), request).unwrap();
    let configured = started
        .call("config/read", json!({"includeLayers":false}))
        .unwrap();
    assert_eq!(
        configured["config"]["mcp_servers"][other]["command"],
        "node"
    );
    let thread = started.thread_id.clone();
    let statuses = started
        .call(
            "mcpServerStatus/list",
            json!({"threadId":thread, "limit":100}),
        )
        .unwrap();
    let active: Vec<&str> = statuses["data"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|entry| {
            entry["tools"]
                .as_object()
                .is_some_and(|tools| tools.contains_key("fixture_tool"))
        })
        .filter_map(|entry| entry["name"].as_str())
        .collect();
    assert!(
        active.contains(&own),
        "seat room tools missing from {statuses}"
    );
    assert!(
        active.contains(&"utility"),
        "non-room tools missing from {statuses}"
    );
    assert!(
        !active.contains(&other),
        "other room tools active in {statuses}"
    );
    started.abandon();
}

/// codex-shared-backend R-4 (#836): a seat with other settings gets a new
/// server once the old one is unused, and never while a seat is on it. R-9: a
/// phone connection the person stopped is not started again by that.
#[test]
fn changed_settings_replace_an_unused_shared_server_and_keep_the_persons_stop() {
    let scratch = Scratch::new();
    let app = TestApp::new();
    let exe = std::env::var("CODEX_TEST_NATIVE").unwrap();
    let token = new_token();
    let settings = plan::ThreadSettings::default();
    let request = |key: &str| {
        let mut request = native_request(&exe, scratch.path(), &token, &settings);
        request.env.push(("FIXTURE_SETTING".into(), key.into()));
        request.shared_key = Some(key.into());
        request.shared_home = Some(scratch.path().to_string_lossy().into_owned());
        request.shared_identity = Some("fixture-user".into());
        request
    };
    let first = start(app.handle(), request("first")).unwrap();
    let old = first.server.shared.clone().unwrap();
    let status = |backend: &SharedBackend| {
        backend.remote.call(mcp_config::codex::remote::Action::Status).unwrap()["status"].clone()
    };
    wait_for("the first server's own enable", || (status(&old) != "disabled").then_some(()));
    let refused = start(app.handle(), request("second")).err().unwrap();
    assert_eq!(refused, codex_remote::pool::OTHER_SEATS);
    assert!(!refused.contains("second"));
    assert!(old.child.lock().try_wait().unwrap().is_none());
    old.remote.accept(mcp_config::codex::remote::Action::Disable, Some(old.remote.epoch())).unwrap();
    first.abandon();
    assert!(old.child.lock().try_wait().unwrap().is_none(), "the last seat leaves the server up");
    let second = start(app.handle(), request("second")).unwrap();
    let new = second.server.shared.clone().unwrap();
    assert!(!Arc::ptr_eq(&old, &new));
    assert!(old.child.lock().try_wait().unwrap().is_some());
    std::thread::sleep(Duration::from_secs(1));
    assert_eq!(status(&new), "disabled");
    second.abandon();
}

/// codex-shared-backend R-4 (#836): the settings a restart would come back
/// with are held against the shared server before the seat is stopped.
#[test]
fn restart_with_changed_settings_is_refused_while_another_seat_is_on_the_server() {
    let scratch = Scratch::new();
    let app = TestApp::new();
    let exe = std::env::var("CODEX_TEST_NATIVE").unwrap();
    let token = new_token();
    let settings = plan::ThreadSettings::default();
    let auth = json!({"auth_mode":"chatgpt","tokens":{"account_id":"fixture","id_token":"h.eyJodHRwczovL2FwaS5vcGVuYWkuY29tL2F1dGgiOnsiY2hhdGdwdF91c2VyX2lkIjoiZml4dHVyZS11c2VyIn19.s"}});
    let home = fs::canonicalize(scratch.path()).unwrap();
    fs::write(home.join("auth.json"), auth.to_string()).unwrap();
    let account = |setting: &str| {
        let env = crate::config::seal_account_env(
            format!("CODEX_HOME={}\nFIXTURE_SETTING={setting}", scratch.path().display()),
            Vec::new(),
        )
        .unwrap();
        serde_json::from_value::<crate::config::Account>(json!({
            "id": "seat", "name": "Seat", "command": exe, "args": [], "kind": "codex_cli",
            "cwd": scratch.path(), "env": env, "codex_app_server": true, "codex_remote_control": true,
        }))
        .unwrap()
    };
    let preflight = |setting: &str| crate::session::preflight_shared(app.handle(), &account(setting), "fixture-pty");
    assert_eq!(preflight("changed"), Ok(()), "no shared server yet");
    let mut request = native_request(&exe, scratch.path(), &token, &settings);
    request.shared_key = Some("the running server's own".into());
    request.shared_home = Some(home.to_string_lossy().into_owned());
    request.shared_identity = mcp_config::codex::remote::auth_identity(&home).unwrap();
    assert!(request.shared_identity.is_some());
    let other = start(app.handle(), request).unwrap();
    let refused = preflight("changed-value").unwrap_err();
    assert_eq!(refused, codex_remote::pool::RESTART_REFUSED);
    let backend = other.server.shared.clone().unwrap();
    assert!(backend.child.lock().try_wait().unwrap().is_none());
    other.abandon();
    assert_eq!(preflight("changed"), Ok(()), "left to the start once the other seat is gone");
}
