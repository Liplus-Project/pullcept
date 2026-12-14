use super::*;
use crate::codex_requirement_tests::{wait_for, wait_within, Scratch, TestApp};
use crate::room::{RoomState, UsageBook};
use serde_json::json;
use std::fs;

fn asker(scratch: &Scratch, mode: &str) -> Asker {
    let root = scratch.path();
    let command = root.join("rate-limit.cmd");
    let cwd = root.join("work");
    let home = root.join("home");
    fs::create_dir_all(&cwd).unwrap();
    fs::create_dir_all(&home).unwrap();
    fs::write(&command, "@node \"%~dp0rate-limit.cjs\" %*\r\n").unwrap();
    fs::write(root.join("rate-limit.cjs"), r#"
const {appendFileSync, readFileSync} = require('node:fs');
const lines = require('node:readline').createInterface({input: process.stdin});
const mode = process.env.PULLCEPT_FIXTURE_MODE;
appendFileSync('queries.jsonl', JSON.stringify({args: process.argv.slice(2), home: process.env.CODEX_HOME, mode}) + '\n');
lines.on('line', line => {
  const request = JSON.parse(line);
  appendFileSync('queries.jsonl', JSON.stringify(request) + '\n');
  const answer = result => console.log(JSON.stringify({id: request.id, result}));
  if (request.method === 'initialize') answer({});
  if (request.method === 'account/rateLimits/read' && mode !== 'unresponsive') {
    const window = (minutes, usedPercent, resetsAt) => ({windowDurationMins: minutes, usedPercent, resetsAt});
    answer({ordinaryUsageAllowed: mode !== 'denied', rateLimitsByLimitId: {codex: {
      primary: window(10080, 71, 2000000300), secondary: window(300, 93, 2000000200),
    }}});
  }
  if (request.method === 'account/read') answer({account: {type: 'chatgpt', email: readFileSync('login.txt', 'utf8')}});
});
"#).unwrap();
    fs::write(cwd.join("login.txt"), "initial@example.invalid").unwrap();
    Asker {
        command: command.to_string_lossy().into_owned(),
        cwd,
        home,
        env: vec![("PULLCEPT_FIXTURE_MODE".into(), mode.into())],
    }
}

fn requests(asker: &Asker) -> Vec<Value> {
    fs::read_to_string(asker.cwd.join("queries.jsonl"))
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

#[test]
fn short_lived_stdio_query_inherits_seat_environment_and_times_out_silent_server() {
    let scratch = Scratch::new();
    let mut fixture = asker(&scratch, "denied");
    let (limits, login) = ask_once(&fixture).unwrap();
    assert_eq!(limits["result"]["ordinaryUsageAllowed"], false);
    assert_eq!(
        limit::read_login(&login.unwrap()).as_deref(),
        Some("initial@example.invalid")
    );
    let sent = requests(&fixture);
    assert_eq!(sent[0]["args"], json!(["app-server"]));
    assert_eq!(sent[0]["home"], fixture.home.to_str().unwrap());
    assert_eq!(sent[0]["mode"], "denied");
    assert_eq!(
        sent[1..]
            .iter()
            .map(|request| request["method"].as_str().unwrap())
            .collect::<Vec<_>>(),
        [
            "initialize",
            "initialized",
            "account/rateLimits/read",
            "account/read"
        ]
    );
    assert_eq!(sent[4]["params"]["refreshToken"], false);

    fixture.env[0].1 = "unresponsive".into();
    let started = Instant::now();
    assert_eq!(ask_once(&fixture).unwrap_err(), "no answer in time");
    let elapsed = started.elapsed();
    assert!(
        elapsed >= Duration::from_secs(20) && elapsed < Duration::from_secs(27),
        "{elapsed:?}"
    );
    let sent = requests(&fixture);
    assert_eq!(sent.last().unwrap()["method"], "account/rateLimits/read");
}

#[test]
fn changing_the_auth_timestamp_refreshes_panel_and_my_usage_without_stopping_a_running_seat() {
    let scratch = Scratch::new();
    let app = TestApp::new();
    let app = app.handle();
    let limiter = Limiter {
        app: app.clone(),
        topic_id: "fixture-topic".into(),
        account_id: "fixture-account".into(),
        pty_id: "fixture-pty".into(),
        name: "Fixture seat".into(),
        asker: asker(&scratch, "denied"),
    };
    let auth = limiter.asker.home.join("auth.json");
    fs::write(&auth, "deliberately not JSON").unwrap();
    let status = Status {
        five_hour: Some(25.0),
        seven_day: Some(37.0),
        ..Default::default()
    };
    limiter.open();
    limiter.round(false, None, None);
    let stats = limiter.stats(&status);
    assert_eq!(stats.login.as_deref(), Some("initial@example.invalid"));
    assert_eq!((stats.five_hour, stats.seven_day), (Some(93.0), Some(71.0)));
    assert_eq!(
        (stats.five_hour_resets_at, stats.seven_day_resets_at),
        (Some(2000000200), Some(2000000300))
    );
    let usage = || {
        app.state::<UsageBook>()
            .snapshot(&limiter.topic_id, &limiter.account_id)
    };
    assert_eq!(usage()["five_hour"]["used_percentage"], 93.0);
    assert!(!limiter.is_limited());
    limiter.round(false, None, None);
    assert_eq!(requests(&limiter.asker).len(), 5);

    fs::write(
        limiter.asker.cwd.join("login.txt"),
        "changed@example.invalid",
    )
    .unwrap();
    let file = fs::OpenOptions::new().write(true).open(&auth).unwrap();
    let modified = file.metadata().unwrap().modified().unwrap();
    file.set_modified(modified + Duration::from_secs(5))
        .unwrap();
    limiter.round(false, None, None);
    assert_eq!(
        limiter.stats(&status).login.as_deref(),
        Some("changed@example.invalid")
    );
    assert_eq!(requests(&limiter.asker).len(), 10);
    assert!(!limiter.is_limited());
    limiter.received_usage(&status);
    assert_eq!(limiter.stats(&status).five_hour, Some(25.0));
    assert_eq!(usage()["five_hour"]["used_percentage"], 25.0);
}

#[test]
fn completed_turn_announces_return_once_across_launches() {
    let scratch = Scratch::new();
    let app = TestApp::new();
    let app = app.handle();
    let topic = app.state::<RoomState>().topic().topic_id;
    let mut limiter = Limiter {
        app: app.clone(),
        topic_id: topic.clone(),
        account_id: "fixture-account".into(),
        pty_id: "first-pty".into(),
        name: "Fixture seat".into(),
        asker: asker(&scratch, "denied"),
    };
    limiter.open();
    limiter.with(|entry| entry.limit.resume_typed(now() - limit::ANSWER_WAIT));
    limiter.round(false, None, None);
    limiter.round(false, None, None);
    limiter.forget();
    limiter.pty_id = "new-pty".into();
    limiter.open();
    limiter.round(false, Some(TurnEnd::Failed), None);
    limiter.round(false, Some(TurnEnd::Completed), None);
    limiter.round(false, Some(TurnEnd::Completed), None);

    let posts = crate::room_log::topic_posts(app, &topic).unwrap();
    assert_eq!(posts.len(), 2);
    assert!(posts[0]
        .content
        .contains(&limit::other_cause(&limiter.name)));
    assert!(posts[1]
        .content
        .contains(&limit::back_after_other_cause(&limiter.name)));
}

/// How long the stopped-seat test waits on its terminal fixture: to start, and
/// to take in what is typed into it (#736). The fixture is `cmd.exe` and
/// Node.js in a pseudo console, processes the CI runner has to create and run.
/// That takes about 80 ms there, but the runner at times stalls for longer
/// than `wait_for`'s ten seconds: the fixture once started only after 40 s,
/// while a PowerShell started at the same moment took 30 s to answer. Every
/// wait on the app itself keeps the ten seconds. The requirement run as a
/// whole is given room for this (`scripts/test-tauri-codex.mjs`).
const FIXTURE_WAIT: Duration = Duration::from_secs(90);

/// Wait for the stopped-seat test's terminal fixture to be reading its input.
///
/// Ends the test at once when the terminal ends before that, and in either
/// failure says how far the fixture got (`fixture-steps.txt`), what the
/// terminal showed and how it ended (#736): a bare "timed out" left nothing to
/// tell a fixture that never started from one that started late.
fn wait_for_fixture_start(app: &tauri::AppHandle, pty_id: &str, cwd: &std::path::Path) {
    use crate::pty::PtyState;
    use std::sync::Arc;
    use tauri::Listener;

    let launched = Instant::now();
    let shown = Arc::new(Mutex::new(Vec::<String>::new()));
    let data = Arc::clone(&shown);
    let output = app.listen(format!("pty-data-{pty_id}"), move |event| {
        data.lock().push(format!("{:?} output {}", launched.elapsed(), event.payload()));
    });
    let exit = Arc::clone(&shown);
    let ended = app.listen(format!("pty-exit-{pty_id}"), move |event| {
        exit.lock().push(format!("{:?} exit {}", launched.elapsed(), event.payload()));
    });
    let failure = loop {
        if cwd.join("input-ready").is_file() {
            break None;
        }
        if !app.state::<PtyState>().is_running(pty_id) {
            // Long enough for the reader to pass on the last output and the exit.
            std::thread::sleep(Duration::from_millis(500));
            break Some("the terminal ended before the input fixture was reading");
        }
        if launched.elapsed() > FIXTURE_WAIT {
            break Some("timed out waiting for the terminal input fixture");
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    app.unlisten(output);
    app.unlisten(ended);
    if let Some(failure) = failure {
        panic!(
            "{failure} after {:?}\nsteps reached: {:?}\nterminal since launch: {:#?}",
            launched.elapsed(),
            fs::read_to_string(cwd.join("fixture-steps.txt")).unwrap_or_default(),
            shown.lock(),
        );
    }
}

#[test]
fn stopped_seat_receives_room_input_and_resumes_after_one_public_notice() {
    use crate::{
        config::Account,
        pty::PtyState,
        session::{start_session_with_policy, LaunchPolicy},
    };
    use tauri::Listener;
    use tokio_tungstenite::tungstenite::{
        self, client::IntoClientRequest, http::HeaderValue, Message,
    };

    let scratch = Scratch::new();
    let app = TestApp::new();
    let app = app.handle();
    let room = app.state::<RoomState>().inner().clone();
    let topic = room.topic().topic_id;
    let port =
        tauri::async_runtime::block_on(crate::room::start(app.clone(), room.clone())).unwrap();
    let mailboxes = crate::room_log::mailboxes_path(app, &topic).unwrap();
    let fixture = asker(&scratch, "denied");
    let reader = fixture.cwd.join("input.cjs");
    fs::write(&reader, r#"
const fs = require('node:fs');
const mailboxes = process.argv[2];
const step = name => fs.appendFileSync('fixture-steps.txt', name + '\n');
step('started');
process.stdin.setRawMode(true);
step('raw mode');
process.stdin.on('data', data => {
  fs.appendFileSync('typed.txt', data);
  if (!fs.existsSync('resume-mark') && fs.readFileSync('typed.txt', 'utf8').includes('利用上限の解除を確認しました')) {
    fs.writeFileSync('resume-mark', fs.existsSync(mailboxes) ? 'present' : 'absent');
  }
});
step('reading');
fs.writeFileSync('input-ready', '');
"#).unwrap();
    let account: Account = serde_json::from_value(json!({
        "id":"fixture-account", "name":"Fixture seat", "kind":"cli", "command":"node.exe",
        "cwd":fixture.cwd, "args":[reader, mailboxes],
    }))
    .unwrap();
    let seat = start_session_with_policy(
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
    wait_for_fixture_start(app, &seat.pty_id, &fixture.cwd);
    let mut request = format!("ws://127.0.0.1:{port}")
        .into_client_request()
        .unwrap();
    request.headers_mut().insert(
        "authorization",
        HeaderValue::from_str(&format!("Bearer {}", room.token())).unwrap(),
    );
    let (mut socket, _) = tungstenite::connect(request).unwrap();
    socket
        .send(Message::text(
            json!({"type":"hello", "room":topic, "account_id":account.id,
        "name":account.name, "protocol":crate::room::PROTOCOL_VERSION})
            .to_string(),
        ))
        .unwrap();
    wait_for("the terminal's room participant", || {
        room.participants(&topic)
            .into_iter()
            .find(|p| p.account.as_ref() == Some(&account.id))
    });

    let mut limiter = Limiter {
        app: app.clone(),
        topic_id: topic.clone(),
        account_id: account.id,
        pty_id: seat.pty_id,
        name: account.name,
        asker: fixture,
    };
    limiter.open();
    limiter.round(false, Some(TurnEnd::UsageLimit), None);
    limiter.round(false, Some(TurnEnd::UsageLimit), None);
    assert!(limiter.is_limited());
    let stats = limiter.stats(&Status::default());
    assert_eq!((stats.five_hour, stats.seven_day), (Some(93.0), Some(71.0)));
    assert_eq!(
        app.state::<UsageBook>()
            .snapshot(&topic, &limiter.account_id)["five_hour"]["used_percentage"],
        93.0
    );
    let posts = || crate::room_log::topic_posts(app, &topic).unwrap();
    let stop = posts();
    assert_eq!(stop.len(), 1);
    assert_eq!(stop[0].role.as_deref(), Some(terminal_input::ROLE_APP));
    assert_eq!(stop[0].speaker, crate::room::APP_SPEAKER);
    assert!(stop[0].content.contains(&limit::stop_notice(
        &limiter.name,
        terminal_input::clock(2000000200).as_deref()
    )));
    let input = || fs::read_to_string(limiter.asker.cwd.join("typed.txt")).unwrap_or_default();
    let type_room_post = |text: &str, last_seen: String| {
        crate::room::room_post(
            app.clone(),
            app.state(),
            topic.clone(),
            "Fixture author".into(),
            text.into(),
            Some(last_seen),
        )
        .unwrap()
    };
    assert!(
        type_room_post(
            "ordinary room post while limited",
            stop[0].message_id.clone()
        )
        .delivered
    );
    let before = wait_within(FIXTURE_WAIT, "the limited terminal to receive a room post", || {
        let captured = input();
        captured
            .contains("ordinary room post while limited")
            .then_some(captured)
    });
    assert!(!before.contains(&stop[0].content));
    assert!(limiter.is_limited());

    let (send, receive) = mpsc::channel();
    let marker = mailboxes.clone();
    app.listen("room-message", move |event| {
        let value: Value = serde_json::from_str(event.payload()).unwrap();
        if value["content"]
            .as_str()
            .is_some_and(|text| text.contains("利用上限の解除を確かめました"))
        {
            let _ = send.send(marker.is_file());
        }
    });
    limiter.asker.env[0].1 = "allowed".into();
    assert!(!limiter.with(|entry| entry.limit.due(now())));
    fs::write(
        limiter.asker.home.join("auth.json"),
        "a changed login marker",
    )
    .unwrap();
    limiter.round(false, None, None);
    assert!(!limiter.is_limited());
    assert!(!mailboxes.exists());
    assert!(
        receive.recv_timeout(Duration::from_secs(2)).unwrap(),
        "the public notice preceded mailbox removal"
    );
    let recovery = posts().pop().unwrap();
    assert!(recovery
        .content
        .contains(&limit::recovery_notice(&limiter.name, true)));
    assert!(
        type_room_post(
            "ordinary room post after recovery",
            recovery.message_id.clone()
        )
        .delivered
    );
    limiter.round(false, None, None);
    let after = wait_within(FIXTURE_WAIT, "resume and following room post", || {
        let captured = input();
        captured
            .contains("ordinary room post after recovery")
            .then_some(captured)
    });
    assert_eq!(after.matches(limit::CONTINUE).count(), 1);
    assert!(
        after.find(limit::CONTINUE).unwrap()
            < after.find("ordinary room post after recovery").unwrap()
    );
    assert!(after.contains(&recovery.message_id));
    assert!(!after.contains(&recovery.content));
    assert_eq!(
        fs::read_to_string(limiter.asker.cwd.join("resume-mark")).unwrap(),
        "absent"
    );
    assert_eq!(
        posts()
            .iter()
            .filter(|post| post.role.as_deref() == Some(terminal_input::ROLE_APP))
            .count(),
        2
    );
    app.state::<PtyState>().kill_exact(&limiter.pty_id).unwrap();
}

/// resume-notice R-3, R-5 and R-6 on a Codex seat: with the switch off at the
/// recovery the seat is freed and the room told as ever, and nothing is typed
/// or waited for. Any running terminal stands for the seat's.
#[test]
fn a_recovery_with_the_resume_switched_off_frees_the_seat_and_types_nothing() {
    use crate::{claude_requirements_tests::Claude, session::LaunchPolicy};

    let seat = Claude::with(json!({"kind": "cli"}), "");
    seat.switch(true);
    let run = seat.start(LaunchPolicy::Fresh);
    seat.join();
    let app = seat.app();
    let mut limiter = Limiter {
        app: app.clone(),
        topic_id: seat.topic.clone(),
        account_id: seat.account.id.clone(),
        pty_id: run.pty().into(),
        name: seat.account.name.clone(),
        asker: asker(&seat.scratch, "denied"),
    };
    limiter.open();
    limiter.round(false, Some(TurnEnd::UsageLimit), None);
    assert!(limiter.is_limited());
    assert!(seat.posts()[0].content.contains("解除予定"));
    seat.say("a post while stopped");
    wait_within(FIXTURE_WAIT, "a post while stopped", || {
        run.typed().contains("a post while stopped").then_some(())
    });
    let mailboxes = crate::room_log::mailboxes_path(app, &seat.topic).unwrap();
    assert!(mailboxes.is_file());

    seat.switch(false);
    limiter.asker.env[0].1 = "allowed".into();
    fs::write(limiter.asker.home.join("auth.json"), "a changed login marker").unwrap();
    limiter.round(false, None, None);
    assert!(!limiter.is_limited());
    assert!(!mailboxes.exists());
    let told = seat.posts().pop().unwrap().content;
    assert!(
        told.contains("Fixture seat の利用上限の解除を確かめました。このアカウントは再開の指示を打たない設定のため、端末へは打ちません。"),
        "{told}"
    );
    let log = seat.log(limit::LOG_FILE);
    let skipped = log.lines().last().unwrap();
    assert!(skipped.contains("skipped") && skipped.contains("resume_notice=off"), "{log}");
    assert!(!limiter.with(|entry| entry.limit.unanswered(now() + limit::ANSWER_WAIT + 1)));
    // Typed after whatever the recovery would have typed.
    seat.say("a post after the recovery");
    let typed = wait_within(FIXTURE_WAIT, "a post after the recovery", || {
        Some(run.typed()).filter(|typed| typed.contains("a post after the recovery"))
    });
    assert!(!typed.contains(limit::CONTINUE));
}
