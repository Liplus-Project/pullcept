use super::*;
use crate::codex_requirement_tests::{wait_for, Scratch, TestApp};
use serde_json::{json, Value};
use std::{fs, io::Write, time::Duration};
use tauri::Listener;
use tokio_tungstenite::tungstenite;
use tungstenite::{client::IntoClientRequest, http::HeaderValue, Message};

#[test]
fn codex_home_follows_the_seat_environment_and_resolves_relative_paths() {
    let scratch = Scratch::new();
    let cwd = scratch.path().join("work");
    let user = scratch.path().join("user");
    let previous = std::env::var_os("CODEX_HOME");
    std::env::remove_var("CODEX_HOME");
    let fallback = codex_home(&user, &[], &cwd);
    std::env::set_var("CODEX_HOME", "app-home");
    let app = codex_home(&user, &[], &cwd);
    let seat = codex_home(&user, &[("codex_home".into(), "seat-home".into())], &cwd);
    let absolute = codex_home(
        &user,
        &[("CODEX_HOME".into(), user.to_string_lossy().into_owned())],
        &cwd,
    );
    match previous {
        Some(home) => std::env::set_var("CODEX_HOME", home),
        None => std::env::remove_var("CODEX_HOME"),
    }
    assert_eq!(fallback, user.join(".codex"));
    assert_eq!(app, cwd.join("app-home"));
    assert_eq!(seat, cwd.join("seat-home"));
    assert_eq!(absolute, user);
}

fn native_account(root: &Path) -> Account {
    let cwd = root.join("work");
    let home = root.join("home");
    fs::create_dir_all(&cwd).unwrap();
    fs::create_dir_all(&home).unwrap();
    let command = std::env::var("CODEX_TEST_NATIVE").expect("pinned Codex fixture required");
    let env = crate::config::seal_account_env(format!("CODEX_HOME={}", home.display()), Vec::new())
        .unwrap();
    serde_json::from_value(json!({
        "id": "fixture-seat", "name": "Fixture seat", "command": command,
        "kind": "codex_cli", "codex_output_style": false, "cwd": cwd, "env": env,
        "args": ["-c", "cli_auth_credentials_store='file'", "-c", "project_doc_max_bytes=0"],
    }))
    .unwrap()
}

#[test]
fn app_server_seat_authenticates_records_its_thread_and_emits_rollout_stats_until_exit() {
    let scratch = Scratch::new();
    let app = TestApp::new();
    let app = app.handle();
    let room = app.state::<RoomState>().inner().clone();
    let topic = room.topic().topic_id;
    tauri::async_runtime::block_on(crate::room::start(app.clone(), room)).unwrap();
    let account = native_account(scratch.path());
    let home = scratch.path().join("home");
    let probe = scratch.path().join("env.cjs");
    let recorded_env = scratch.path().join("server-env.json");
    fs::write(&probe, r#"
const fs = require('node:fs');
const {PULLCEPT_LAUNCH_ID, PULLCEPT_ROOM_ADMISSION, PULLCEPT_NATIVE_URL} = process.env;
fs.writeFileSync(process.argv[2], JSON.stringify({PULLCEPT_LAUNCH_ID, PULLCEPT_ROOM_ADMISSION, PULLCEPT_NATIVE_URL}));
process.stdin.resume();
"#).unwrap();
    let quoted = |path: &Path| mcp_config::codex::instruction_value(&path.to_string_lossy());
    fs::write(home.join("config.toml"), format!(
        "[mcp_servers.fixture]\ncommand='node'\nargs=[{},{}]\nenv_vars=['PULLCEPT_LAUNCH_ID','PULLCEPT_ROOM_ADMISSION','PULLCEPT_NATIVE_URL']\n",
        quoted(&probe), quoted(&recorded_env),
    )).unwrap();
    let preview = tauri::async_runtime::block_on(preview_launch_args(
        app.clone(),
        app.state(),
        account.args.clone(),
        account.id.clone(),
        account.kind,
        Some(topic.clone()),
        None,
        account.cwd.clone(),
        Some(account.command.clone()),
        None,
        Some(account.env.clone()),
        Some(true),
        Some(false),
    ))
    .unwrap();
    let server_line = preview.server_args.unwrap();
    assert!(server_line
        .windows(2)
        .any(|args| args == ["--ws-token-sha256", "<sha256>"]));
    assert!(preview.args.starts_with(&[
        "resume".into(),
        "<会話 id>".into(),
        "--remote".into(),
        "ws://127.0.0.1:<port>".into()
    ]));

    let (events, updates) = std::sync::mpsc::channel();
    app.listen("session-stats", move |event| {
        let value: Value = serde_json::from_str(event.payload()).unwrap();
        let _ = events.send(value);
    });
    let started = start_session_with_policy(
        app.clone(),
        app.state(),
        app.state(),
        app.state(),
        account.clone(),
        topic.clone(),
        80,
        24,
        LaunchPolicy::Fresh,
    )
    .unwrap();
    let thread = started.native_id.as_deref().unwrap();
    assert_eq!(
        room_log::session_of(app, &topic, &account.id).as_deref(),
        Some(thread)
    );
    assert!(!scratch.path().join("work/.codex/hooks.json").exists());

    let server = started
        .mcp_config
        .strip_prefix("Codex app-server ")
        .unwrap();
    assert!(server.starts_with("ws://127.0.0.1:"));
    let refused = tungstenite::connect(server).unwrap_err();
    assert!(
        matches!(refused, tungstenite::Error::Http(reply) if matches!(reply.status().as_u16(), 401 | 403))
    );

    let rollout = wait_for("the initial Codex rollout", || {
        mcp_config::codex::transcript(&home, thread)
    });
    assert!(transcript_found(
        app,
        &account,
        Some(Cli::CodexCli),
        scratch.path().join("work").as_path(),
        thread
    ));
    let env: Value = wait_for("the app-server MCP environment", || {
        serde_json::from_slice(&fs::read(&recorded_env).ok()?).ok()
    });
    assert_eq!(
        env["PULLCEPT_LAUNCH_ID"].as_str(),
        started.launch_id.as_deref()
    );
    assert_eq!(
        uuid::Uuid::parse_str(env["PULLCEPT_LAUNCH_ID"].as_str().unwrap())
            .unwrap()
            .get_version_num(),
        4
    );
    assert_eq!(env["PULLCEPT_ROOM_ADMISSION"], "1");
    assert!(env.get("PULLCEPT_NATIVE_URL").is_none());
    let body = fs::read_to_string(&rollout).unwrap();
    let initial: Vec<Value> = body
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(initial.iter().filter(|line| line["type"] == "response_item"
        && line["payload"]["role"] == "developer"
        && line["payload"]["content"][0]["text"] == "Pullcept opened this conversation as a seat in a room. Room posts arrive as user input.").count(), 1);
    assert!(!initial
        .iter()
        .any(|line| line["type"] == "event_msg" && line["payload"]["type"] == "task_started"));

    let mut file = fs::OpenOptions::new().append(true).open(&rollout).unwrap();
    writeln!(
        file,
        "{}",
        json!({"type":"turn_context","payload":{"model":"rollout-fixture","effort":"low"}})
    )
    .unwrap();
    drop(file);
    let read = || {
        let until = std::time::Instant::now() + Duration::from_secs(8);
        loop {
            let event = updates
                .recv_timeout(until.saturating_duration_since(std::time::Instant::now()))
                .unwrap();
            if event["model"] == "rollout-fixture" {
                return event;
            }
        }
    };
    let first = read();
    assert_eq!(first["topic_id"], topic);
    assert_eq!(first["account_id"], account.id);
    assert_eq!(first["pty_id"], started.pty_id);
    assert_eq!(first["effort"], "low");
    assert_eq!(
        read(),
        first,
        "the unchanged rollout stats are emitted again"
    );

    app.state::<PtyState>().kill_exact(&started.pty_id).unwrap();
    wait_for("the seat server to stop after PTY exit", || {
        let addr = server.strip_prefix("ws://").unwrap();
        std::net::TcpStream::connect(addr).is_err().then_some(())
    });
}

#[test]
fn hook_launches_use_new_admission_ids_and_claude_clears_inherited_admission() {
    let scratch = Scratch::new();
    let app = TestApp::new();
    let app = app.handle();
    let room = app.state::<RoomState>().inner().clone();
    let topic = room.topic().topic_id;
    tauri::async_runtime::block_on(crate::room::start(app.clone(), room.clone())).unwrap();
    let (events, stats) = std::sync::mpsc::channel();
    app.listen("session-stats", move |event| {
        if let Ok(value) = serde_json::from_str::<Value>(event.payload()) {
            let _ = events.send(value);
        }
    });
    let command = scratch.path().join("fixture.cmd");
    fs::write(&command, "@node \"%~dp0launch.cjs\" %*\r\n").unwrap();
    let probe = scratch.path().join("launch.cjs");
    fs::write(probe, r#"
const fs = require('node:fs');
const path = require('node:path');
const cwd = process.cwd();
if (process.argv.includes('--version')) {
  console.log('codex-cli 0.162.1');
} else if (process.argv.includes('app-server')) {
  const lines = require('node:readline').createInterface({input: process.stdin});
  lines.on('line', line => {
    const {id, method} = JSON.parse(line);
    if (id === undefined) return;
    let result = {};
    if (method === 'initialize') result = {codexHome: process.env.CODEX_HOME};
    if (method === 'config/read') result = {layers: [{name: {type: 'project', dotCodexFolder: path.join(cwd, '.codex')}}]};
    const hooks = path.join(cwd, '.codex', 'hooks.json');
    if (method === 'hooks/list' && fs.existsSync(hooks)) result = {data: [{hooks: [{eventName: 'sessionStart', sourcePath: hooks, command: 'codex-session.mjs'}]}]};
    console.log(JSON.stringify({id, result}));
  });
} else {
  const {PULLCEPT_LAUNCH_ID, PULLCEPT_ROOM_ADMISSION, PULLCEPT_NATIVE_URL} = process.env;
  fs.writeFileSync('launch-env.json', JSON.stringify({PULLCEPT_LAUNCH_ID, PULLCEPT_ROOM_ADMISSION, PULLCEPT_NATIVE_URL, args: process.argv.slice(2)}));
  setTimeout(() => {}, 30000);
}
"#).unwrap();
    let start_fixture = |id: &str, kind: &str| {
        let cwd = scratch.path().join(id);
        let home = cwd.join("home");
        fs::create_dir_all(&home).unwrap();
        let recorded = cwd.join("launch-env.json");
        if recorded.exists() {
            fs::remove_file(&recorded).unwrap();
        }
        let env =
            crate::config::seal_account_env(format!("CODEX_HOME={}", home.display()), Vec::new())
                .unwrap();
        let account: Account = serde_json::from_value(json!({
            "id":id, "name":id, "command":command, "kind":kind, "args":[], "cwd":cwd,
            "codex_app_server":false, "codex_output_style":false, "env":env,
        }))
        .unwrap();
        let started = start_session_with_policy(
            app.clone(),
            app.state(),
            app.state(),
            app.state(),
            account,
            topic.clone(),
            80,
            24,
            LaunchPolicy::Fresh,
        )
        .unwrap();
        let env: Value = wait_for("the terminal launch environment", || {
            serde_json::from_slice(&fs::read(&recorded).ok()?).ok()
        });
        (started, env)
    };
    let mut ids = Vec::new();
    for index in 0..2 {
        let (started, env) = start_fixture("hook", "codex_cli");
        let id = env["PULLCEPT_LAUNCH_ID"].as_str().unwrap();
        assert_eq!(uuid::Uuid::parse_str(id).unwrap().get_version_num(), 4);
        assert_eq!(Some(id), started.launch_id.as_deref());
        assert_eq!(env["PULLCEPT_ROOM_ADMISSION"], "1");
        assert!(env["PULLCEPT_NATIVE_URL"]
            .as_str()
            .unwrap()
            .ends_with(mcp_config::codex::NATIVE_PATH));
        assert!(env["args"]
            .as_array()
            .unwrap()
            .iter()
            .all(|arg| !arg.as_str().unwrap().contains("statusLine")));
        if index == 0 {
            let seats = app.state::<RoomSeats>();
            assert_eq!(
                seats.native_id_of(&topic, "hook", &started.pty_id),
                Some(None)
            );
            let received = |model: Option<&str>| {
                stats.try_iter().find(|event| {
                    event["pty_id"] == started.pty_id && event["model"].as_str() == model
                })
            };
            wait_for("stats before the native id exists", || received(None));
            let thread = uuid::Uuid::new_v4().to_string();
            let body = json!({"hook_event_name":"SessionStart", "room_id":topic,
                "account_id":"hook", "launch_id":id, "session_id":thread});
            assert!(seats.capture_native(app, &app.state(), &room, body.to_string().as_bytes()));
            wait_for("stats while waiting for the rollout", || received(None));
            let day = scratch.path().join("hook/home/sessions/2026/01/01");
            fs::create_dir_all(&day).unwrap();
            let line = json!({"type":"turn_context", "payload":{"model":"late-hook-rollout"}});
            fs::write(
                day.join(format!("rollout-2026-01-01T00-00-00-{thread}.jsonl")),
                format!("{line}\n"),
            )
            .unwrap();
            wait_for("stats from the rollout after it appears", || {
                received(Some("late-hook-rollout"))
            });
        }
        ids.push(id.to_owned());
        app.state::<PtyState>().kill_exact(&started.pty_id).unwrap();
    }
    assert_ne!(ids[0], ids[1]);
    let inherited = [
        ("PULLCEPT_LAUNCH_ID", "inherited-id"),
        ("PULLCEPT_ROOM_ADMISSION", "1"),
    ];
    for (key, value) in inherited {
        std::env::set_var(key, value);
    }
    let (started, claude) = start_fixture("claude", "claude_code");
    for (key, _) in inherited {
        std::env::remove_var(key);
    }
    assert!(started.launch_id.is_none());
    assert_eq!(claude["PULLCEPT_LAUNCH_ID"], "");
    assert_eq!(claude["PULLCEPT_ROOM_ADMISSION"], "0");
    app.state::<PtyState>().kill_exact(&started.pty_id).unwrap();
}

#[test]
fn admitted_sidecars_reconnect_with_the_same_participant_and_obsolete_sockets_close() {
    use mcp_config::codex::admission::Claim;
    use std::{
        process::{Child, Command, Stdio},
        sync::Arc,
    };

    struct Process(Arc<Mutex<Child>>);
    impl Drop for Process {
        fn drop(&mut self) {
            let mut child = self.0.lock();
            let _ = child.kill();
            let _ = child.wait();
        }
    }

    let app = TestApp::new();
    let app = app.handle();
    let room = app.state::<RoomState>().inner().clone();
    let topic = room.topic().topic_id;
    let port =
        tauri::async_runtime::block_on(crate::room::start(app.clone(), room.clone())).unwrap();
    let seats = app.state::<RoomSeats>();
    let ptys = app.state::<PtyState>();
    let process = Process(Arc::new(Mutex::new(
        Command::new("node")
            .args(["-e", "setTimeout(() => {}, 30000)"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap(),
    )));
    let claim = |account: &str| {
        let claim = Claim {
            launch_id: uuid::Uuid::new_v4().to_string(),
            instance_id: uuid::Uuid::new_v4().to_string(),
            account_id: account.into(),
            room_id: topic.clone(),
        };
        seats
            .claim(&topic, account, &ptys, Some(Cli::CodexCli))
            .unwrap();
        seats.starting_sidecar(&topic, account, &claim.launch_id, Arc::clone(&process.0));
        assert_eq!(seats.admit_sidecar(&ptys, &claim), 200);
        claim
    };
    let start_socket = |claim: Option<&Claim>| {
        let mut request = format!("ws://127.0.0.1:{port}")
            .into_client_request()
            .unwrap();
        let headers = request.headers_mut();
        headers.insert(
            "authorization",
            HeaderValue::from_str(&format!("Bearer {}", room.token())).unwrap(),
        );
        if let Some(claim) = claim {
            for (header, value) in [
                ("x-pullcept-launch", &claim.launch_id),
                ("x-pullcept-instance", &claim.instance_id),
                ("x-pullcept-account", &claim.account_id),
                ("x-pullcept-room", &claim.room_id),
            ] {
                headers.insert(header, HeaderValue::from_str(value).unwrap());
            }
        }
        tungstenite::connect(request).map(|(mut socket, _)| {
            if let tungstenite::stream::MaybeTlsStream::Plain(tcp) = socket.get_mut() {
                tcp.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
            }
            socket
        })
    };
    let hello = |account: &str| {
        Message::text(json!({
        "type":"hello", "room":topic, "account_id":account, "name":"Same display name", "protocol":crate::room::PROTOCOL_VERSION,
    }).to_string())
    };
    let closed = |socket: &mut tungstenite::WebSocket<_>| loop {
        match socket.read() {
            Ok(Message::Close(_))
            | Err(tungstenite::Error::Protocol(
                tungstenite::error::ProtocolError::ResetWithoutClosingHandshake,
            )) => break,
            Ok(_) => continue,
            Err(error) => panic!("expected the room to close the socket, got {error}"),
        }
    };
    let participant = |account: &str| {
        room.participants(&topic)
            .into_iter()
            .find(|participant| participant.account.as_deref() == Some(account))
    };

    let one = claim("first-seat");
    let mut wrong = one.clone();
    wrong.instance_id = uuid::Uuid::new_v4().to_string();
    assert!(
        matches!(start_socket(Some(&wrong)), Err(tungstenite::Error::Http(reply)) if reply.status().as_u16() == 403)
    );
    let mut legacy = start_socket(None).unwrap();
    legacy.send(hello(&one.account_id)).unwrap();
    closed(&mut legacy);
    assert!(participant(&one.account_id).is_none());

    let mut old = start_socket(Some(&one)).unwrap();
    old.send(hello(&one.account_id)).unwrap();
    let original = wait_for("first admitted participant", || {
        participant(&one.account_id)
    });
    let mut current = start_socket(Some(&one)).unwrap();
    current.send(hello(&one.account_id)).unwrap();
    old.send(hello(&one.account_id)).unwrap();
    closed(&mut old);
    assert_eq!(participant(&one.account_id).unwrap().id, original.id);

    let two = claim("second-seat");
    let mut second = start_socket(Some(&two)).unwrap();
    second.send(hello(&one.account_id)).unwrap();
    closed(&mut second);
    assert!(participant(&two.account_id).is_none());
    let mut second = start_socket(Some(&two)).unwrap();
    second.send(hello(&two.account_id)).unwrap();
    let new = wait_for("second admitted participant", || {
        participant(&two.account_id)
    });
    assert_eq!(new.name, original.name);
    assert_ne!(new.id, original.id);

    process.0.lock().kill().unwrap();
    process.0.lock().wait().unwrap();
    assert!(
        matches!(start_socket(Some(&one)), Err(tungstenite::Error::Http(reply)) if reply.status().as_u16() == 403)
    );
}
