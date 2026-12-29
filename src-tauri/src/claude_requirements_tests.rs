//! A Claude Code seat launched for real under a fixture CLI (#675).
//!
//! The fixture is a `.cmd` that runs Node.js in the seat's pseudo console. It
//! writes down the line and the environment it was started with and everything
//! typed into it, and the tests then report to the room's port exactly as the
//! CLI's hooks and status line do. Its config directory, its working directory
//! and the app's data directory are all temporary.
use crate::codex_requirement_tests::{wait_for, wait_within, Events, Scratch, TestApp};
use crate::config::Account;
use crate::room::{RoomState, UsageBook};
use crate::session::{start_session_with_policy, LaunchPolicy, RoomSeats, StartedSession};
use serde_json::{json, Value};
use std::fs;
use std::io::{ErrorKind, Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};
use tokio_tungstenite::tungstenite::{self, stream::MaybeTlsStream, Message, WebSocket};

/// How long a fixture CLI may take to start and to take in what is typed: the
/// CI runner at times stalls for tens of seconds (#736).
pub(crate) const FIXTURE_WAIT: Duration = Duration::from_secs(90);

const CLI: &str = r#"
const fs = require('node:fs'), path = require('node:path');
let run;
for (let n = 1; ; n += 1) {
  run = path.join(__dirname, 'run-' + n);
  try { fs.mkdirSync(run); break; } catch (error) { if (error.code !== 'EEXIST') throw error; }
}
fs.writeFileSync(path.join(run, 'launch.json'), JSON.stringify({args: process.argv.slice(2), env: process.env}));
process.stdin.setRawMode(true);
process.stdin.on('data', data => {
  fs.appendFileSync(path.join(run, 'typed.txt'), data);
  if (data.toString().includes('\x04')) process.exit(0);
});
fs.writeFileSync(path.join(run, 'ready'), '');
"#;

type Socket = WebSocket<MaybeTlsStream<TcpStream>>;

/// One test's app, its room and one Claude Code account.
pub(crate) struct Claude {
    pub(crate) app: TestApp,
    pub(crate) topic: String,
    pub(crate) port: u16,
    pub(crate) account: Account,
    pub(crate) scratch: Scratch,
}

/// One launch of that account.
pub(crate) struct Run {
    pub(crate) started: StartedSession,
    pub(crate) args: Vec<String>,
    pub(crate) env: Value,
    pub(crate) parent: String,
    pub(crate) nonce: String,
    pub(crate) dir: PathBuf,
}

impl Run {
    pub(crate) fn pty(&self) -> &str {
        &self.started.pty_id
    }

    pub(crate) fn typed(&self) -> String {
        fs::read_to_string(self.dir.join("typed.txt")).unwrap_or_default()
    }

    pub(crate) fn settings(&self) -> Value {
        let at = self.args.iter().position(|arg| arg == "--settings").expect("--settings");
        serde_json::from_str(&self.args[at + 1]).unwrap()
    }
}

impl Claude {
    pub(crate) fn new() -> Self {
        Self::with(json!({}), "")
    }

    /// `fields` over the account's own, and `env` lines under its config directory's.
    pub(crate) fn with(fields: Value, env: &str) -> Self {
        let scratch = Scratch::new();
        let app = TestApp::new();
        let room = app.handle().state::<RoomState>().inner().clone();
        let topic = room.topic().topic_id;
        let port = tauri::async_runtime::block_on(crate::room::start(app.handle().clone(), room))
            .unwrap();
        for dir in ["work", "config"] {
            fs::create_dir(scratch.path().join(dir)).unwrap();
        }
        let command = scratch.path().join("claude.cmd");
        fs::write(&command, "@node \"%~dp0claude.cjs\" %*\r\n").unwrap();
        fs::write(scratch.path().join("claude.cjs"), CLI).unwrap();
        let env = crate::config::seal_account_env(
            format!("CLAUDE_CONFIG_DIR={}\n{env}", scratch.path().join("config").display()),
            Vec::new(),
        )
        .unwrap();
        let mut account = json!({
            "id": "fixture-account", "name": "Fixture seat", "kind": "claude_code",
            "command": command, "args": [], "cwd": scratch.path().join("work"), "env": env,
        });
        merge(&mut account, fields);
        let account = serde_json::from_value(account).unwrap();
        Self { app, topic, port, account, scratch }
    }

    pub(crate) fn app(&self) -> &AppHandle {
        self.app.handle()
    }

    fn cwd(&self) -> PathBuf {
        self.scratch.path().join("work")
    }

    fn data(&self) -> PathBuf {
        self.app().path().app_data_dir().unwrap()
    }

    pub(crate) fn launch(
        &self,
        account: &Account,
        topic: &str,
        policy: LaunchPolicy,
    ) -> Result<StartedSession, String> {
        let app = self.app();
        start_session_with_policy(
            app.clone(), app.state(), app.state(), app.state(), account.clone(), topic.into(), 80, 24, policy,
        )
    }

    /// Launch the account and wait for the fixture to be reading its input.
    pub(crate) fn start(&self, policy: LaunchPolicy) -> Run {
        let dir = (1..)
            .map(|n| self.scratch.path().join(format!("run-{n}")))
            .find(|dir| !dir.exists())
            .unwrap();
        let started = self.launch(&self.account, &self.topic, policy).unwrap();
        wait_within(FIXTURE_WAIT, "the fixture CLI to read its input", || {
            assert!(self.running(&started.pty_id), "the fixture CLI ended before it read its input");
            dir.join("ready").is_file().then_some(())
        });
        let launch: Value =
            serde_json::from_slice(&fs::read(dir.join("launch.json")).unwrap()).unwrap();
        let args: Vec<String> = serde_json::from_value(launch["args"].clone()).unwrap();
        let parent = ["--session-id", "--resume"]
            .iter()
            .find_map(|flag| args.iter().position(|arg| arg == flag))
            .map(|at| args[at + 1].clone())
            .unwrap_or_default();
        Run {
            nonce: launch["env"][mcp_config::claude_limit::LAUNCH_ENV].as_str().unwrap_or_default().into(),
            env: launch["env"].clone(),
            started,
            args,
            parent,
            dir,
        }
    }

    fn running(&self, pty: &str) -> bool {
        self.app().state::<crate::pty::PtyState>().is_running(pty)
    }

    /// End the terminal, as closing its session does.
    pub(crate) fn end(&self, run: &Run) {
        self.app().state::<crate::pty::PtyState>().kill_exact(run.pty()).unwrap();
        assert!(!self.running(run.pty()));
    }

    /// One write the terminal pane makes.
    pub(crate) fn press(&self, run: &Run, data: &str) {
        let app = self.app();
        crate::pty::write_pty(app.clone(), app.state(), run.pty().into(), data.into()).unwrap();
    }

    /// Put the seat on the roster, as its sidecar's hello does.
    pub(crate) fn join(&self) {
        self.app().state::<RoomState>().seat_for_test(
            &self.topic, "fixture-origin", self.account.address_name(), &self.account.id,
        );
    }

    pub(crate) fn save(&self, accounts: &[Value]) {
        fs::create_dir_all(self.data()).unwrap();
        fs::write(self.data().join("config.json"), json!({"accounts": accounts}).to_string()).unwrap();
    }

    /// Save the account to `config.json` with its resume prompt switched.
    pub(crate) fn switch(&self, resume_notice: bool) {
        let mut account = serde_json::to_value(&self.account).unwrap();
        account["resume_notice"] = resume_notice.into();
        self.save(&[account]);
    }

    /// A post from the screen's person, who has seen everything said so far.
    pub(crate) fn say(&self, text: &str) {
        let last = self.posts().last().map(|post| post.message_id.clone());
        let app = self.app();
        let outcome = crate::room::room_post(
            app.clone(), app.state(), self.topic.clone(), "Fixture author".into(), text.into(), last,
        );
        assert!(outcome.unwrap().delivered);
    }

    pub(crate) fn posts(&self) -> Vec<crate::room_log::LoggedPost> {
        crate::room_log::topic_posts(self.app(), &self.topic).unwrap_or_default()
    }

    pub(crate) fn log(&self, name: &str) -> String {
        fs::read_to_string(self.data().join("logs").join(name)).unwrap_or_default()
    }

    pub(crate) fn transcript(&self, run: &Run) -> PathBuf {
        self.scratch.path().join("config/projects/fixture").join(format!("{}.jsonl", run.parent))
    }

    /// A hook's or status line's body from `run`'s own conversation.
    fn body(&self, run: &Run, fields: Value) -> Value {
        let mut body = json!({"session_id": run.parent, "transcript_path": self.transcript(run)});
        merge(&mut body, fields);
        body
    }

    /// `/hooks/<what>/<this seat>`.
    fn target(&self, what: &str) -> String {
        format!("/hooks/{what}/{}/{}", self.topic, self.account.id)
    }

    /// Report one activity hook of `run` and wait for its answer.
    pub(crate) fn hook(&self, run: &Run, event: &str, fields: Value) -> (u16, String) {
        let mut body = self.body(run, fields);
        body["hook_event_name"] = event.into();
        read_answer(self.send(run, &self.target(&format!("activity/{event}")), body.to_string().as_bytes()))
    }

    pub(crate) fn status(&self, run: &Run, fields: Value) -> (u16, String) {
        let body = self.body(run, fields).to_string();
        read_answer(self.send(run, &self.target("status"), body.as_bytes()))
    }

    /// A `SessionStart` as `claude-session.mjs` sends it.
    pub(crate) fn session_start(&self, run: &Run, source: &str) -> u16 {
        let body = json!({"hook_event_name": "SessionStart", "session_id": run.parent, "source": source});
        read_answer(self.send(run, &self.target("claude-session"), body.to_string().as_bytes())).0
    }

    /// A `StopFailure` as the notice hook sends it.
    pub(crate) fn stop_failure(&self, run: &Run, fields: Value) -> (u16, String) {
        let mut body = self.body(run, fields);
        body["hook_event_name"] = "StopFailure".into();
        read_answer(self.send(run, &self.target("claude-limit"), body.to_string().as_bytes()))
    }

    /// A permission request of `run`, on the connection it is held on.
    pub(crate) fn ask(&self, run: &Run, fields: Value) -> TcpStream {
        let mut body = self.body(run, fields);
        body["hook_event_name"] = "PermissionRequest".into();
        self.send(run, &self.target("activity/PermissionRequest"), body.to_string().as_bytes())
    }

    fn send(&self, run: &Run, target: &str, body: &[u8]) -> TcpStream {
        let token = self.app().state::<RoomState>().token();
        self.send_as(&token, run, target, body)
    }

    fn send_as(&self, token: &str, run: &Run, target: &str, body: &[u8]) -> TcpStream {
        let mut stream = self.open(token, run, target, body.len());
        stream.write_all(body).unwrap();
        stream
    }

    /// A request whose `length` bytes of body are still to be written.
    fn open(&self, token: &str, run: &Run, target: &str, length: usize) -> TcpStream {
        let mut stream = TcpStream::connect(("127.0.0.1", self.port)).unwrap();
        stream.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
        let head = format!(
            "POST {target} HTTP/1.1\r\nHost: 127.0.0.1\r\nAuthorization: Bearer {token}\r\n\
             X-Pullcept-Claude-Launch: {}\r\nContent-Type: application/json\r\nContent-Length: {length}\r\n\r\n",
            run.nonce,
        );
        stream.write_all(head.as_bytes()).unwrap();
        stream
    }

    /// Every payload of one app event from now on.
    pub(crate) fn events(&self, name: &str) -> Events {
        Events::of(self.app(), name, Duration::ZERO)
    }

    pub(crate) fn usage(&self) -> Value {
        self.app().state::<UsageBook>().snapshot(&self.topic, &self.account.id)
    }

    /// A session's socket seated in the topic under `account`, and its id there.
    fn connect(&self, account: &str) -> (Socket, String) {
        use tungstenite::{client::IntoClientRequest, http::HeaderValue};
        let room = self.app().state::<RoomState>().inner().clone();
        let mut request = format!("ws://127.0.0.1:{}", self.port).into_client_request().unwrap();
        request.headers_mut().insert(
            "authorization",
            HeaderValue::from_str(&format!("Bearer {}", room.token())).unwrap(),
        );
        let (mut socket, _) = tungstenite::connect(request).unwrap();
        if let MaybeTlsStream::Plain(stream) = socket.get_ref() {
            stream.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
        }
        let hello = json!({"type": "hello", "room": self.topic, "account_id": account,
            "name": account, "protocol": crate::room::PROTOCOL_VERSION});
        socket.send(Message::text(hello.to_string())).unwrap();
        let origin = wait_for("the session on the roster", || {
            room.participants(&self.topic)
                .into_iter()
                .find(|one| one.account.as_deref() == Some(account))
                .map(|one| one.id)
        });
        (socket, origin)
    }
}

fn merge(into: &mut Value, fields: Value) {
    for (key, value) in fields.as_object().unwrap() {
        into[key] = value.clone();
    }
}

/// Append one line to a transcript.
pub(crate) fn append(path: &Path, line: Value) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let mut file = fs::OpenOptions::new().create(true).append(true).open(path).unwrap();
    file.write_all(format!("{line}\n").as_bytes()).unwrap();
}

fn read_answer(mut stream: TcpStream) -> (u16, String) {
    let mut answer = String::new();
    stream.read_to_string(&mut answer).unwrap();
    let (head, body) = answer.split_once("\r\n\r\n").expect("a whole HTTP answer");
    (head.split(' ').nth(1).unwrap().parse().unwrap(), body.into())
}

/// The next frame of `socket` that `pick` takes.
fn frame(socket: &mut Socket, pick: impl Fn(&Value) -> bool) -> Value {
    loop {
        let Ok(text) = socket.read().unwrap().into_text() else { continue };
        if let Some(frame) = serde_json::from_str(&text).ok().filter(&pick) {
            return frame;
        }
    }
}

/// Every file under `dir` holding `text`.
fn files_holding(dir: &Path, text: &str) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            found.extend(files_holding(&path, text));
        } else if String::from_utf8_lossy(&fs::read(&path).unwrap_or_default()).contains(text) {
            found.push(path);
        }
    }
    found
}

fn figures(stats: &Value) -> Value {
    json!([
        stats["model"], stats["effort"], stats["five_hour"], stats["five_hour_resets_at"],
        stats["seven_day"], stats["seven_day_resets_at"], stats["context"],
    ])
}

/// account-env R-2, claude-status-line R-5 (the token is in the environment,
/// not on the line), claude-character R-4, and the app's half of
/// claude-status-line R-13 and claude-hooks R-12: the user's own status line
/// and hooks are neither copied onto the line nor touched in their files.
#[test]
fn a_launch_hands_its_values_over_in_the_environment_and_its_character_only_in_settings() {
    const SECRET: &str = "fixture-secret-value-0123456789";
    const BODY: &str = "fixture character body";
    let claude = Claude::with(
        json!({"character": "fixture-style"}),
        &format!("FIXTURE_TOKEN={SECRET}"),
    );
    let own = claude.cwd().join(".claude/settings.json");
    let user = claude.scratch.path().join("config/settings.json");
    let style = claude.cwd().join(".claude/output-styles/fixture-style.md");
    fs::create_dir_all(style.parent().unwrap()).unwrap();
    fs::write(&style, format!("---\nname: fixture-style\n---\n{BODY}\n")).unwrap();
    let written = r#"{"statusLine":{"type":"command","command":"users-own-status"},
      "hooks":{"Stop":[{"hooks":[{"type":"command","command":"users-own-hook"}]}]}}"#;
    for file in [&own, &user] {
        fs::write(file, written).unwrap();
    }
    claude.save(&[serde_json::to_value(&claude.account).unwrap()]);

    let app = claude.app();
    let shown = tauri::async_runtime::block_on(crate::session::preview_launch_args(
        app.clone(), app.state(), Vec::new(), claude.account.id.clone(), claude.account.kind,
        Some(claude.topic.clone()), claude.account.character.clone(), claude.account.cwd.clone(),
        None, Some(format!("FIXTURE_TOKEN={SECRET}")), Some(claude.account.env.clone()), None, None,
    ))
    .unwrap();
    let shown = serde_json::to_string(&shown).unwrap();
    assert!(shown.contains("--settings"));
    let run = claude.start(LaunchPolicy::Fresh);

    // The fixture reading this is Node.js, a child of the `.cmd` that was launched.
    assert_eq!(run.env["FIXTURE_TOKEN"], SECRET);
    let token = app.state::<RoomState>().token();
    assert_eq!(run.env["PULLCEPT_ROOM_TOKEN"], token.as_str());
    let line = run.args.join("\n");
    for value in [SECRET, token.as_str()] {
        assert!(!line.contains(value));
        assert!(!shown.contains(value));
    }
    assert_eq!(files_holding(&claude.cwd(), SECRET), Vec::<PathBuf>::new());
    assert_eq!(files_holding(&claude.data(), SECRET), Vec::<PathBuf>::new());

    assert_eq!(run.settings()["outputStyle"], "fixture-style");
    assert!(!line.contains(BODY));
    for (at, arg) in run.args.iter().enumerate() {
        let settings = at > 0 && run.args[at - 1] == "--settings";
        assert!(settings || !arg.contains("fixture-style"), "the character is also in {arg}");
    }

    assert!(!line.contains("users-own"));
    assert!(run.settings().get("disableAllHooks").is_none());
    for file in [&own, &user] {
        assert_eq!(fs::read_to_string(file).unwrap(), written);
    }
}

/// claude-status-line R-5, R-9, R-10, R-12 and seat-usage R-2, R-5.
#[test]
fn a_status_report_is_read_field_by_field_kept_and_repeated_until_the_next_one() {
    let claude = Claude::new();
    let heard = claude.events("session-stats");
    let run = claude.start(LaunchPolicy::Fresh);
    let last = || heard.read().last().cloned().unwrap();
    let full = json!({
        "model": {"id": "claude-fixture-1", "display_name": "Fixture One"}, "effort": {"level": "high"},
        "rate_limits": {"five_hour": {"used_percentage": 12.5, "resets_at": 2000000200},
                        "seven_day": {"used_percentage": 34, "resets_at": 2000000300}},
        "context_window": {"used_percentage": 56},
    });
    let nothing = json!([null, null, null, null, null, null, null]);
    let target = claude.target("status");

    // A wrong token is refused and changes nothing.
    let body = claude.body(&run, full.clone()).to_string();
    let (status, _) = read_answer(claude.send_as("not-the-token", &run, &target, body.as_bytes()));
    assert_eq!(status, 401);
    let seen = heard.read().len();
    wait_for("the repeats after the refusal", || (heard.read().len() > seen + 1).then_some(()));
    assert!(heard.read().iter().all(|stats| figures(stats) == nothing));
    assert!(claude.usage()["five_hour"].is_null());

    assert_eq!(claude.status(&run, full.clone()), (200, "{}".into()));
    let read = json!(["Fixture One", "high", 12.5, 2000000200, 34.0, 2000000300, 56.0]);
    assert_eq!(figures(&last()), read);
    let usage = claude.usage();
    assert_eq!(usage["five_hour"]["used_percentage"], 12.5);
    assert_eq!(usage["seven_day"]["used_percentage"], 34.0);
    assert_eq!(usage["context"], 56.0);

    // Repeated every second with nothing new arriving, and not received again.
    let seen = heard.read().len();
    std::thread::sleep(Duration::from_millis(3300));
    let repeats = heard.read()[seen..].to_vec();
    assert!((2..=4).contains(&repeats.len()), "{} repeats", repeats.len());
    assert!(repeats.iter().all(|stats| figures(stats) == read && stats["pty_id"] == run.pty()));
    assert_eq!(claude.usage()["received_at"], usage["received_at"]);
    // The same figures received again are a new receipt.
    claude.status(&run, full);
    let again = claude.usage();
    assert!(again["received_at"].as_i64().unwrap() >= usage["received_at"].as_i64().unwrap() + 3);
    assert_eq!(again["five_hour"], usage["five_hour"]);

    // Not JSON: nothing changes.
    assert_eq!(read_answer(claude.send(&run, &target, b"{ not json")).0, 200);
    assert_eq!(figures(&last()), read);
    assert_eq!(claude.usage(), again);

    // What a report does not carry is absent, not 0 and not the last value; the
    // id stands in for a display name that is not there.
    claude.status(&run, json!({
        "model": {"id": "claude-fixture-1"}, "rate_limits": {"seven_day": {"used_percentage": 0}},
    }));
    assert_eq!(figures(&last()), json!(["claude-fixture-1", null, null, null, 0.0, null, null]));
    let usage = claude.usage();
    assert!(usage["five_hour"].is_null(), "{usage}");

    // The seat's last figures stay when its session ends.
    claude.end(&run);
    std::thread::sleep(Duration::from_millis(1500));
    assert_eq!(claude.usage(), usage);
}

/// claude-hooks R-4, R-8 and R-9.
#[test]
fn a_hook_is_answered_after_the_state_it_changed_and_a_relaunch_starts_from_nothing() {
    let claude = Claude::new();
    // Slow enough that an answer sent before the state changed arrives first.
    let heard = Events::of(claude.app(), "seat-activity", Duration::from_millis(200));
    let last = || heard.read().last().cloned().unwrap();
    let line = || last()["line"].as_str().unwrap().to_string();
    let run = claude.start(LaunchPolicy::Fresh);
    let tool = |id: &str, name: &str| json!({"tool_name": name, "tool_use_id": id, "tool_input": {}});

    let asked = Instant::now();
    assert_eq!(claude.hook(&run, "PreToolUse", tool("a", "Bash")), (200, "{}".into()));
    assert!(asked.elapsed() < Duration::from_secs(5), "{:?}", asked.elapsed());
    assert_eq!(heard.read().len(), 1);
    assert_eq!(last()["pty_id"], run.pty());
    assert!(line().contains("Bash"), "{}", line());
    // The same word again is not another event.
    claude.hook(&run, "PreToolUse", tool("a", "Bash"));
    assert_eq!(heard.read().len(), 1);

    // 4 MiB is read whole; past it the rest is drained and the hook answered.
    let target = claude.target("activity/PreToolUse");
    let padded = |id: &str, name: &str, size: usize| {
        let mut body = claude.body(&run, tool(id, name));
        body["hook_event_name"] = "PreToolUse".into();
        body["pad"] = "".into();
        body["pad"] = "x".repeat(size - body.to_string().len()).into();
        body.to_string()
    };
    let cap = 4 * 1024 * 1024;
    let whole = claude.send(&run, &target, padded("b", "Grep", cap).as_bytes());
    assert_eq!(read_answer(whole), (200, "{}".into()));
    assert!(line().contains("Grep"), "{}", line());
    let before = heard.read().len();
    let body = padded("c", "Glob", cap * 2);
    let token = claude.app().state::<RoomState>().token();
    let mut over = claude.open(&token, &run, &target, body.len());
    over.write_all(&body.as_bytes()[..cap + cap / 2]).unwrap();
    // Still being sent: neither answered nor closed.
    over.set_read_timeout(Some(Duration::from_millis(700))).unwrap();
    let early = over.read(&mut [0; 1]);
    assert!(early.as_ref().is_err_and(|e| matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut)), "{early:?}");
    over.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
    over.write_all(&body.as_bytes()[cap + cap / 2..]).unwrap();
    assert_eq!(read_answer(over), (200, "{}".into()));
    assert_eq!(heard.read().len(), before, "a body past the cap was read whole");

    // No terminal runs under the seat: the hook is not kept.
    claude.end(&run);
    claude.hook(&run, "PreToolUse", tool("d", "Read"));
    assert_eq!(heard.read().len(), before);
    let next = claude.start(LaunchPolicy::Fresh);
    claude.hook(&next, "PreToolUse", tool("e", "Edit"));
    assert_eq!(heard.read().len(), before + 1);
    assert_eq!(last()["pty_id"], next.pty());
    assert!(line().contains("Edit"), "{}", line());
    for old in ["Bash", "Grep", "Glob", "Read"] {
        assert!(!line().contains(old), "{}", line());
    }
    // A hook of the launch before is not this one's.
    claude.hook(&run, "PreToolUse", tool("f", "Write"));
    assert_eq!(heard.read().len(), before + 1);
}

/// seat-activity R-6 and claude-hooks R-9: idle from the launch (#781).
#[test]
fn a_launch_is_told_idle_at_its_session_start_and_again_after_each_turn() {
    let claude = Claude::new();
    let heard = claude.events("seat-activity");
    let last = || {
        let event = heard.read().last().cloned().unwrap();
        (event["pty_id"].clone(), event["thread_status"].clone(), event["word"].clone())
    };
    let status = |run: &Run| {
        let topic = &claude.topic;
        let hooks = claude.app().state::<crate::hook_activity::HookSeats>();
        (last(), hooks.idle(topic, &claude.account.id, run.pty()))
    };
    let told = |run: &Run, thread: Value, idle: bool| ((run.pty().into(), thread, Value::Null), idle);
    let run = claude.start(LaunchPolicy::Fresh);
    // Nothing says yet that this launch's hooks arrive.
    assert!(heard.read().is_empty());
    assert_eq!(claude.session_start(&run, "startup"), 200);
    // Shown idle, and not idle for what types into the seat (#509).
    assert_eq!(status(&run), told(&run, "idle".into(), false));

    claude.hook(&run, "UserPromptSubmit", json!({"prompt": "x"}));
    assert_eq!(status(&run), told(&run, Value::Null, false));
    // A compaction in the middle of the turn starts the same conversation.
    assert_eq!(claude.session_start(&run, "compact"), 200);
    assert_eq!(status(&run), told(&run, Value::Null, false));
    claude.hook(&run, "Stop", json!({"background_tasks": []}));
    assert_eq!(status(&run), told(&run, "idle".into(), true));

    // `/clear` in the middle of a turn: another conversation, at rest.
    claude.hook(&run, "UserPromptSubmit", json!({"prompt": "x"}));
    let mut run = run;
    run.parent = uuid::Uuid::new_v4().to_string();
    assert_eq!(claude.session_start(&run, "clear"), 200);
    assert_eq!(status(&run), told(&run, "idle".into(), false));

    // Launched again: told for the new terminal, and not for the ended one.
    claude.end(&run);
    let seen = heard.read().len();
    claude.session_start(&run, "startup");
    assert_eq!(heard.read().len(), seen);
    let next = claude.start(LaunchPolicy::Fresh);
    assert_eq!(claude.session_start(&next, "startup"), 200);
    assert_eq!(status(&next), told(&next, "idle".into(), false));
}

/// seat-activity R-6 and claude-hooks R-6: a body past the cap (#659).
#[test]
fn a_cut_body_clears_the_seat_only_when_it_names_the_seats_own_conversation() {
    let claude = Claude::new();
    let heard = claude.events("seat-activity");
    let line = || heard.read().last().unwrap()["line"].clone();
    let mut run = claude.start(LaunchPolicy::Fresh);
    let cut = |run: &Run, event: &str, head: String| {
        let body = format!(
            r#"{{{head}"hook_event_name":"{event}","tool_response":{{"session_id":"{}","out":"{}"}}}}"#,
            run.parent,
            "x".repeat(4 * 1024 * 1024),
        );
        serde_json::from_str::<Value>(&body).unwrap();
        let sent = claude.send(run, &claude.target(&format!("activity/{event}")), body.as_bytes());
        assert_eq!(read_answer(sent), (200, "{}".into()));
    };
    let named = |id: &str| format!(r#""session_id":"{id}","#);
    let own = named(&run.parent);

    for event in ["PostToolUse", "PostToolUseFailure", "Stop", "UserPromptSubmit"] {
        claude.hook(&run, "PreToolUse", json!({"tool_name": "Bash", "tool_use_id": event, "tool_input": {}}));
        assert_eq!(line(), "ツール使用中（Bash）", "{event}");
        // Another conversation, or none but the one inside the tool's result.
        for other in [named("7b31bcbf-129c-4b91-8a05-c53f6c414626"), String::new()] {
            cut(&run, event, other);
            assert_eq!(line(), "ツール使用中（Bash）", "{event}");
        }
        // Another launch of the same conversation.
        let nonce = std::mem::replace(&mut run.nonce, "previous".into());
        cut(&run, event, own.clone());
        assert_eq!(line(), "ツール使用中（Bash）", "{event}");
        run.nonce = nonce;

        cut(&run, event, own.clone());
        assert!(line().is_null(), "{event}: {}", line());
    }
    claude.end(&run);
}

/// An event emitted while another is being handed out stays in tauri's queue
/// (#763), and a test reading its events hears it all the same.
#[test]
fn an_event_left_in_the_queue_is_heard_when_the_events_are_read() {
    let app = TestApp::new();
    let app = app.handle();
    let events = Events::of(app, "fixture-queued", Duration::ZERO);
    // The filter runs while tauri hands the event out. Taking no listener, the
    // event hands no queue on when it is through.
    app.emit_filter("fixture-queued", "held back", |_| {
        std::thread::scope(|scope| {
            scope.spawn(|| app.emit("fixture-queued", "queued").unwrap());
        });
        false
    })
    .unwrap();
    assert_eq!(events.read(), ["queued"]);
}

/// permission-prompts R-3, R-5 and R-6, as far as the app's side of them.
#[test]
fn a_permission_request_waits_for_the_screens_one_answer_and_is_shown_nowhere_else() {
    const MARK: &str = "fixture-permission-input";
    let claude = Claude::new();
    let cards = claude.events("permission-request");
    let resolved = claude.events("permission-resolved");
    let run = claude.start(LaunchPolicy::Fresh);
    claude.join();
    claude.say("before the request");
    let app = claude.app();
    let floor = claude.posts().len();
    let held = || crate::hook_activity::permission_requests(app.clone());
    let ask = |run: &Run, agent: Option<&str>| {
        let mut fields = json!({"tool_name": "Bash", "tool_input": {"command": MARK}});
        if let Some(agent) = agent {
            merge(&mut fields, json!({"agent_id": agent, "agent_type": "general-purpose"}));
        }
        let shown = cards.read().len();
        let stream = claude.ask(run, fields);
        let card = wait_for("the permission card", || cards.read().get(shown).cloned());
        (stream, card["id"].as_str().unwrap().to_string(), card)
    };
    let press = |id: &str, decision: &str| {
        crate::hook_activity::permission_answer(app.clone(), id.into(), decision.into(), None)
    };
    let ended = |id: &str, how: &str| {
        wait_for(&format!("the end of the request {how}"), || {
            let resolved = resolved.read();
            let one = resolved.iter().find(|one| one["id"] == id)?;
            Some(one["outcome"].as_str().unwrap().to_string())
        })
    };

    let (stream, id, card) = ask(&run, None);
    assert!(card.to_string().contains(MARK));
    assert_eq!(card["topic_id"], claude.topic.as_str());
    assert_eq!(card["account_id"], claude.account.id.as_str());
    assert_eq!(card["pty_id"], run.pty());
    // A screen opening the topic again reads it back, still waiting.
    assert_eq!(held(), [card.clone()]);

    // Neither the word in a post nor anything a session sends is an answer.
    claude.say("許可");
    claude.say("常に許可");
    let (mut socket, _) = claude.connect("another-account");
    for kind in ["permission_answer", "permission-answer", "permission"] {
        let sent = json!({"type": kind, "id": id, "decision": "allow"});
        socket.send(Message::text(sent.to_string())).unwrap();
    }
    socket.send(Message::text(json!({"type": "usage", "request_id": "after"}).to_string())).unwrap();
    frame(&mut socket, |frame| frame["request_id"] == "after");
    assert_eq!(held().len(), 1);
    assert!(resolved.read().is_empty());

    // On no floor, in no log, typed into no terminal.
    let posts = claude.posts();
    assert_eq!(posts.len(), floor + 2);
    assert!(posts.iter().all(|post| !post.content.contains(MARK)));
    assert_eq!(files_holding(&claude.data(), MARK), Vec::<PathBuf>::new());

    assert_eq!(press(&id, "allow"), Ok(true));
    assert_eq!(press(&id, "deny"), Ok(false), "an answer is taken once");
    let (status, answer) = read_answer(stream);
    let answer: Value = serde_json::from_str(&answer).unwrap();
    assert_eq!(status, 200);
    assert_eq!(answer["hookSpecificOutput"]["decision"]["behavior"], "allow");
    assert!(held().is_empty());
    claude.hook(&run, "PostToolUse", json!({"tool_name": "Bash", "tool_use_id": "a"}));

    // Answered in the terminal: every request of the seat is let go, undecided.
    let (first, first_id, _) = ask(&run, None);
    claude.hook(&run, "SubagentStart", json!({"agent_id": "child-1", "agent_type": "general-purpose"}));
    let (second, second_id, _) = ask(&run, Some("child-1"));
    claude.press(&run, "x");
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(held().len(), 2, "a key that answers nothing let a request go");
    claude.press(&run, "1");
    for (stream, id) in [(first, first_id), (second, second_id)] {
        assert_eq!(read_answer(stream), (200, "{}".into()));
        assert_eq!(ended(&id, "answered in the terminal"), "elsewhere");
        assert_eq!(press(&id, "allow"), Ok(false));
    }

    // The agent's own wait ended.
    let (stream, id, _) = ask(&run, None);
    claude.hook(&run, "PostToolUse", json!({"tool_name": "Bash", "tool_use_id": "b"}));
    assert_eq!(read_answer(stream), (200, "{}".into()));
    assert_eq!(ended(&id, "whose prompt was answered"), "elsewhere");

    // The CLI closed the connection.
    let (stream, id, _) = ask(&run, None);
    drop(stream);
    assert_eq!(ended(&id, "whose connection closed"), "closed");
    assert!(held().is_empty());

    // The seat was launched again.
    let (stream, id, _) = ask(&run, None);
    claude.end(&run);
    let next = claude.start(LaunchPolicy::Fresh);
    claude.hook(&next, "PreToolUse", json!({"tool_name": "Read", "tool_use_id": "c", "tool_input": {}}));
    assert_eq!(read_answer(stream), (200, "{}".into()));
    assert_eq!(ended(&id, "of a seat launched again"), "elsewhere");
    assert!(held().is_empty());
    for run in [&run, &next] {
        assert!(!run.typed().contains(MARK));
    }
    let log = claude.log(mcp_config::permission_prompt::LOG_FILE);
    for reason in ["terminal-key", "wait-ended", "relaunch", "closed"] {
        assert!(log.contains(reason), "{reason} is not in\n{log}");
    }
}

/// nickname R-4 and R-7, and seat-usage R-8 in the app: a saved nickname
/// reaches the live connection and its later posts and changes nothing else;
/// reading one's own usage writes nothing.
#[test]
fn a_saved_nickname_reaches_the_live_seat_and_changes_nothing_it_said_before() {
    let claude = Claude::new();
    let app = claude.app();
    let mut account = serde_json::to_value(&claude.account).unwrap();
    account["character"] = "kept-style".into();
    account["args"] = json!(["--kept-option"]);
    claude.save(&[account.clone()]);
    let (mut socket, origin) = claude.connect(&claude.account.id);
    let (_other, other) = claude.connect("another-account");
    let room = app.state::<RoomState>().inner().clone();
    let seats = || {
        let seats: Vec<String> = room.participants(&claude.topic).into_iter().map(|one| one.id).collect();
        seats
    };
    let joined = seats();
    assert!(joined.contains(&origin) && joined.contains(&other));
    let post = |socket: &mut Socket, text: &str| {
        let last = claude.posts().last().map(|post| post.message_id.clone());
        let id = uuid::Uuid::new_v4().to_string();
        let sent = json!({"type": "post", "message_id": id, "content": text, "last_seen": last});
        socket.send(Message::text(sent.to_string())).unwrap();
        wait_for("the post in the log", || claude.posts().into_iter().find(|one| one.content == text))
    };

    assert_eq!(post(&mut socket, "said before").speaker, "Fixture seat");
    let log_before = serde_json::to_value(claude.posts()).unwrap();
    let mut config = crate::config::read_config(app).unwrap();
    config.accounts[0].nickname = Some("Short".into());
    config.accounts[0].hue = Some(200.0);
    crate::config::save_config(app.clone(), app.state(), config).unwrap();

    let identity = frame(&mut socket, |frame| frame["type"] == "identity" && frame["nickname"] == "Short");
    assert_eq!(identity["name"], "Fixture seat");
    let seat = room.participants(&claude.topic).into_iter().find(|one| one.id == origin).unwrap();
    assert_eq!((seat.name.as_str(), seat.hue), ("Short", Some(200.0)));
    assert_eq!(seats(), joined);

    let saved: Value =
        serde_json::from_slice(&fs::read(claude.data().join("config.json")).unwrap()).unwrap();
    for field in ["id", "name", "kind", "command", "args", "cwd", "character", "env"] {
        assert_eq!(saved["accounts"][0][field], account[field], "{field}");
    }
    assert_eq!(serde_json::to_value(claude.posts()).unwrap(), log_before);
    assert_eq!(post(&mut socket, "said after").speaker, "Short");

    let files = || {
        let sized = |file: PathBuf| (fs::read(&file).unwrap().len(), file);
        files_holding(&claude.data(), "").into_iter().map(sized).collect::<Vec<_>>()
    };
    let (posts, written) = (claude.posts().len(), files());
    socket.send(Message::text(json!({"type": "usage", "request_id": "mine"}).to_string())).unwrap();
    frame(&mut socket, |frame| frame["type"] == "usage_result" && frame["request_id"] == "mine");
    assert_eq!(claude.posts().len(), posts);
    assert_eq!(files(), written);
}

/// account-seats R-1 to R-4, and a person's or a server's account is not
/// started (accounts R-6).
#[test]
fn one_seat_per_topic_is_decided_before_anything_is_written_and_freed_by_the_terminals_end() {
    let claude = Claude::new();
    let app = claude.app();
    let seated = || {
        let seats = app.state::<RoomSeats>().seated(&app.state::<crate::pty::PtyState>());
        serde_json::to_value(seats).unwrap().as_array().unwrap().clone()
    };
    for (kind, reason) in [("admin", "is a person"), ("mcp", "local MCP server")] {
        let mut account = claude.account.clone();
        account.kind = serde_json::from_value(kind.into()).unwrap();
        let refused = claude.launch(&account, &claude.topic, LaunchPolicy::Ui).err().unwrap();
        assert!(refused.contains(reason), "{refused}");
    }
    assert!(seated().is_empty());

    let run = claude.start(LaunchPolicy::Fresh);
    let elsewhere = claude.scratch.path().join("elsewhere");
    fs::create_dir(&elsewhere).unwrap();
    let mut edited = claude.account.clone();
    edited.cwd = Some(elsewhere.to_string_lossy().into());
    edited.command = "renamed-since".into();
    let refused = claude.launch(&edited, &claude.topic, LaunchPolicy::Fresh).err().unwrap();
    assert!(refused.contains("already holds a seat in this topic"), "{refused}");
    assert_eq!(fs::read_dir(&elsewhere).unwrap().count(), 0);

    // The record is the launch's own, not what the account says now.
    let seats = seated();
    assert_eq!(seats.len(), 1);
    let session = &seats[0]["session"];
    assert_eq!(seats[0]["account_id"], claude.account.id.as_str());
    assert_eq!(seats[0]["topic_id"], claude.topic.as_str());
    assert_eq!(session["pty_id"], run.pty());
    assert_eq!(session["started_at"], run.started.started_at.as_str());
    assert_eq!(session["command"], claude.account.command.as_str());
    assert_eq!(session["cwd"].as_str(), claude.account.cwd.as_deref());

    claude.say("so the first topic is kept");
    let second = crate::room::room_new_topic(app.clone(), app.state()).topic_id;
    assert_ne!(claude.topic, second);
    let other = claude.launch(&claude.account, &second, LaunchPolicy::Fresh).unwrap();
    assert_eq!(seated().len(), 2);
    app.state::<crate::pty::PtyState>().kill_exact(&other.pty_id).unwrap();

    // The CLI ends by itself; nothing calls for the seat's release.
    claude.press(&run, "\u{4}");
    wait_within(FIXTURE_WAIT, "the CLI to end", || (!claude.running(run.pty())).then_some(()));
    assert!(seated().is_empty());
    claude.launch(&claude.account, &claude.topic, LaunchPolicy::Fresh).unwrap();
    assert_eq!(seated().len(), 1);
}

/// account-env R-10, launch-field-check R-3, launch-options R-9 and
/// working-directory R-2: the refusal says why, names no value, and leaves no seat and no file.
#[test]
fn a_launch_that_cannot_stand_is_refused_by_name_before_the_seat_is_taken() {
    let claude = Claude::new();
    let app = claude.app();
    let refuse = |fields: Value| {
        let mut account = serde_json::to_value(&claude.account).unwrap();
        merge(&mut account, fields);
        let account = serde_json::from_value(account).unwrap();
        let refused = claude.launch(&account, &claude.topic, LaunchPolicy::Ui).err().unwrap();
        assert!(app.state::<RoomSeats>().seated(&app.state::<crate::pty::PtyState>()).is_empty());
        assert_eq!(fs::read_dir(claude.cwd()).unwrap().count(), 0, "{refused}");
        refused
    };
    let sealed = "dpapi:00112233445566778899aabbccddeeff";
    let unreadable = refuse(json!({"env": [{"name": "FIXTURE_LOST", "sealed": sealed}]}));
    assert!(unreadable.contains("FIXTURE_LOST"), "{unreadable}");
    assert!(!unreadable.contains("00112233"), "{unreadable}");
    for command in ["claude & calc", "claude|more", "claude\"x"] {
        let refused = refuse(json!({"command": command}));
        assert!(refused.contains("起動コマンド"), "{refused}");
        assert!(refused.contains("`& | < > ^ ( ) \"`"), "{refused}");
    }
    for cwd in [Value::Null, "  ".into()] {
        let refused = refuse(json!({"cwd": cwd}));
        assert!(refused.contains("has no working directory"), "{refused}");
    }
    let short_print = refuse(json!({"args": ["-p"]}));
    assert!(short_print.contains("passes -p,"), "{short_print}");
}

/// account-env R-12: what the app's own process carries reaches the child as
/// it is, whatever an account saved earlier, and a bare command name is looked
/// for on PATH and not in the working directory.
#[test]
fn a_bare_command_is_found_on_path_and_not_in_the_working_directory() {
    let mut claude = Claude::new();
    // As `run` does before anything else.
    std::env::set_var(mcp_config::NO_CWD_EXE_ENV, "1");
    let bin = claude.scratch.path().join("bin");
    fs::create_dir(&bin).unwrap();
    let name = "pullcept-fixture-675";
    fs::write(bin.join(format!("{name}.cmd")), "@node \"%~dp0..\\claude.cjs\" %*\r\n").unwrap();
    fs::write(claude.cwd().join(format!("{name}.cmd")), "@echo planted> planted.txt\r\n").unwrap();
    let path = std::env::var("PATH").unwrap();
    // A name saved before it was reserved: sealed here without the reservation.
    let more = account_env::settle(
        &format!("Path={};{path}\nnodefaultcurrentdirectoryinexepath=0", bin.display()),
        &[],
        &[],
    )
    .unwrap();
    claude.account.env.extend(more);
    claude.account.command = name.into();
    let run = claude.start(LaunchPolicy::Fresh);
    assert!(!claude.cwd().join("planted.txt").exists());
    let reached: Vec<_> = run.env.as_object().unwrap().iter()
        .filter(|(key, _)| key.eq_ignore_ascii_case(mcp_config::NO_CWD_EXE_ENV))
        .map(|(_, value)| value.as_str().unwrap())
        .collect();
    assert_eq!(reached, ["1"]);
}

/// resume-command R-4 and R-5, and launch-field-check R-4: no way back, or no
/// recorded conversation, is a fresh session told of the posts it has not
/// seen; a way back the line cannot carry is no launch at all.
#[test]
fn a_seat_with_no_way_back_starts_fresh_and_one_the_line_cannot_carry_does_not_start() {
    let mut claude = Claude::with(json!({"kind": "cli", "args": ["--own-option"]}), "");
    let app = claude.app().clone();
    claude.say("said before any seat");
    let room = app.state::<RoomState>().topic();
    let registered = |claude: &Claude| {
        let file: Value = serde_json::from_slice(&fs::read(claude.cwd().join(".mcp.json")).unwrap()).unwrap();
        file["mcpServers"].as_object().unwrap().values().next().unwrap()["env"]["PULLCEPT_UNSEEN_HISTORY"].clone()
    };
    let command = claude.account.command.clone();
    let fresh = |claude: &Claude| {
        let run = claude.start(LaunchPolicy::Ui);
        assert_eq!((run.started.resumed_from.as_deref(), run.started.dropped_resume.as_deref()), (None, None));
        assert!(run.args.contains(&"--own-option".to_string()), "{:?}", run.args);
        assert!(!run.args.contains(&"--back".to_string()), "{:?}", run.args);
        assert_eq!(registered(claude), "1");
        claude.end(&run);
    };
    // A way back written, and nothing recorded to go back to.
    claude.account.resume_command = Some(format!("\"{command}\" --back {{session_id}}"));
    fresh(&claude);
    // A conversation recorded, and no way back written.
    crate::room_log::record_session(&app, &room, &claude.account.id, "recorded-session").unwrap();
    for none in [None, Some("  ".to_string())] {
        claude.account.resume_command = none;
        fresh(&claude);
    }

    for hazard in ["&", "|", "<", ">", "^", "(", ")"] {
        claude.account.resume_command = Some(format!("\"{command}\" --back {{session_id}} a{hazard}b"));
        let refused = claude.launch(&claude.account, &claude.topic, LaunchPolicy::Ui).err().unwrap();
        assert!(refused.contains("再開コマンド") && refused.contains("この起動は行いません"), "{refused}");
        assert!(app.state::<RoomSeats>().seated(&app.state::<crate::pty::PtyState>()).is_empty());
    }
    // The same line without it goes back.
    claude.account.resume_command = Some(format!("\"{command}\" --back {{session_id}}"));
    let run = claude.start(LaunchPolicy::Ui);
    assert_eq!(run.started.resumed_from.as_deref(), Some("recorded-session"));
    assert!(run.args.windows(2).any(|pair| pair == ["--back", "recorded-session"]), "{:?}", run.args);
    assert!(!run.args.contains(&"--own-option".to_string()));
}
