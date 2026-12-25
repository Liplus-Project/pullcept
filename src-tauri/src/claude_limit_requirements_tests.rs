//! A Claude Code seat stopped on its usage limit, with its terminal really
//! running (#675). The stop is read from the parent's transcript as in the
//! app; only the time the resume prompt is due at is brought forward.
use super::*;
use crate::claude_requirements_tests::{append, Claude, Run, FIXTURE_WAIT};
use crate::codex_requirement_tests::{wait_for, wait_within};
use crate::session::LaunchPolicy;
use serde_json::{json, Value};

const PARENT_STOPPED: &str = "の親セッション は利用上限で停止しました。";
const CHILD_REACHED: &str = "Fixture seat のサブエージェント（c1）の解除予定時刻になりました。回復は未確認です。\
    端末で再試行できます。子の予定時刻だけでは親の停止・回復を判定しません。";

fn rejection(run: &Run, reset: i64) -> Value {
    json!({
        "type": "assistant", "isSidechain": false, "sessionId": run.parent,
        "uuid": uuid::Uuid::new_v4().to_string(), "timestamp": crate::room::now_iso(),
        "isApiErrorMessage": true, "error": "rate_limit", "apiErrorStatus": 429,
        "quotaLimits": {"status": "rejected", "resetsAt": reset},
    })
}

/// The transcript's own line, so that it is there to be reported.
fn begin(claude: &Claude, run: &Run) {
    append(&claude.transcript(run), json!({"type": "user", "sessionId": run.parent}));
    claude.hook(run, "SessionStart", json!({}));
    claude.hook(run, "UserPromptSubmit", json!({}));
}

/// Stop the parent on a limit that resets in two hours, as its CLI records it.
fn stop(claude: &Claude, run: &Run) {
    begin(claude, run);
    append(&claude.transcript(run), rejection(run, unix_now() + 7200));
    wait_for("the seat to be limited", || limited(claude, run).then_some(()));
    wait_for("the stop notice", || said(claude, PARENT_STOPPED).pop());
}

fn limited(claude: &Claude, run: &Run) -> bool {
    claude.app().state::<ClaudeLimits>().is_limited(&claude.topic, &claude.account.id, run.pty())
}

/// Bring the resume prompt of the seat's running launch forward to `at`.
fn arm(claude: &Claude, at: i64) {
    let limits = claude.app().state::<ClaudeLimits>();
    let mut seats = limits.seats.lock();
    let entry = seats.get_mut(&(claude.topic.clone(), claude.account.id.clone())).unwrap();
    assert!(entry.state.limited);
    entry.resume = resume::Resume::restored(Some(at - mcp_config::codex::limit::GRACE), at);
}

fn said(claude: &Claude, text: &str) -> Vec<crate::room_log::LoggedPost> {
    claude.posts().into_iter().filter(|post| post.content.contains(text)).collect()
}

fn typed(run: &Run, text: &str) -> String {
    wait_within(FIXTURE_WAIT, "the terminal to take in what is typed", || {
        Some(run.typed()).filter(|typed| typed.contains(text))
    })
}

fn pause(millis: u64) {
    std::thread::sleep(Duration::from_millis(millis));
}

fn child_stop(claude: &Claude, run: &Run, agent: &str, reset: i64) {
    let parent = claude.transcript(run);
    let child = parent.with_extension("").join("subagents").join(format!("agent-{agent}.jsonl"));
    append(&child, rejection(run, reset));
    let (status, _) = claude.stop_failure(run, json!({"agent_id": agent, "error": "rate_limit"}));
    assert_eq!(status, 200);
}

/// claude-usage-limit R-11 and claude-resume R-1.
#[test]
fn a_stopped_seat_is_still_typed_posts_and_then_one_labelled_resume() {
    let claude = Claude::new();
    let run = claude.start(LaunchPolicy::Fresh);
    claude.join();
    stop(&claude, &run);
    claude.say("a post while stopped");
    typed(&run, "a post while stopped");
    assert!(limited(&claude, &run));
    assert!(!run.typed().contains(resume::PROMPT));

    arm(&claude, unix_now());
    let input = typed(&run, resume::PROMPT);
    let notices = said(&claude, &notice::typed("Fixture seat", false));
    assert_eq!(notices.len(), 1);
    let label = input[..input.find(resume::PROMPT).unwrap()].trim_end().lines().last().unwrap();
    let label: Value =
        serde_json::from_str(&label[label.find("[pullcept] ").unwrap() + 11..]).unwrap();
    assert_eq!(label["role"], "app");
    assert_eq!(label["from"], "Pullcept（自動通知）");
    assert_eq!(label["message_id"], notices[0].message_id.as_str());
    pause(2500);
    let input = run.typed();
    assert_eq!(input.matches(resume::PROMPT).count(), 1);
    // What the room was told about this seat is not typed into it.
    assert!(!input.contains(PARENT_STOPPED) && !input.contains(&notices[0].content), "{input}");
    assert_eq!(resume::PROMPT, "利用上限の解除予定時刻を過ぎました。中断していた作業を再開してください。中断していた作業がなければ、そのまま待機してください。");
}

/// claude-resume R-1: kept through a permission wait and behind what a person
/// has begun to type, and not carried to another launch as a post is.
#[test]
fn a_resume_waits_for_the_prompt_and_the_persons_draft_and_ends_with_its_launch() {
    let claude = Claude::new();
    let run = claude.start(LaunchPolicy::Fresh);
    claude.join();
    stop(&claude, &run);
    let told = |count: usize| {
        wait_for("the notice of the resume", || {
            (said(&claude, &notice::typed("Fixture seat", false)).len() == count).then_some(())
        });
        pause(1500);
    };
    let count = || run.typed().matches(resume::PROMPT).count();
    let asked = json!({"tool_name": "Bash", "tool_input": {"command": "fixture"}});

    claude.press(&run, "draft");
    arm(&claude, unix_now());
    told(1);
    assert_eq!(count(), 0, "typed over a draft");
    claude.press(&run, "\r");
    typed(&run, resume::PROMPT);

    let held = claude.ask(&run, asked.clone());
    arm(&claude, unix_now());
    told(2);
    assert_eq!(count(), 1, "typed into a permission prompt");
    claude.hook(&run, "PostToolUse", json!({"tool_name": "Bash", "tool_use_id": "a"}));
    wait_within(FIXTURE_WAIT, "the kept resume", || (count() == 2).then_some(()));
    drop(held);

    let held = claude.ask(&run, asked);
    arm(&claude, unix_now());
    told(3);
    claude.say("a post kept for the next launch");
    claude.end(&run);
    let next = claude.start(LaunchPolicy::Fresh);
    claude.hook(&next, "UserPromptSubmit", json!({}));
    typed(&next, "a post kept for the next launch");
    pause(1500);
    assert!(!next.typed().contains(resume::PROMPT));
    assert_eq!(count(), 2);
    drop(held);
}

/// claude-resume R-2 and R-6.
#[test]
fn a_resume_is_typed_by_whichever_launch_holds_the_seat_and_by_none_when_none_does() {
    let claude = Claude::new();
    let run = claude.start(LaunchPolicy::Fresh);
    claude.join();
    stop(&claude, &run);
    let posts = claude.posts().len();
    arm(&claude, unix_now() + 2);
    claude.end(&run);
    pause(4500);
    assert_eq!(claude.posts().len(), posts, "said with no terminal under the seat");
    assert!(!claude.log(resume::LOG_FILE).contains(" typed "), "{}", claude.log(resume::LOG_FILE));
    assert!(!run.typed().contains(resume::PROMPT));

    // The reset passed meanwhile. The launch resuming that conversation is not
    // the one that stopped, and it is the one typed into.
    let mut past = rejection(&run, unix_now() - 60);
    past["timestamp"] = crate::room::now_iso().replace('Z', "+00:02").into(); // Two minutes ago.
    append(&claude.transcript(&run), past);
    let next = claude.start(LaunchPolicy::Resume(None));
    assert_eq!(next.parent, run.parent);
    assert_ne!(next.pty(), run.pty());
    typed(&next, resume::PROMPT);
    assert!(!run.typed().contains(resume::PROMPT));
    assert_eq!(said(&claude, &notice::typed("Fixture seat", false)).len(), 1);
}

/// claude-usage-limit R-16 and R-17.
#[test]
fn a_childs_reset_is_told_once_by_the_running_launch_and_nothing_else_is_told() {
    let claude = Claude::new();
    let run = claude.start(LaunchPolicy::Fresh);
    claude.join();
    let roster = || {
        let room = claude.app().state::<RoomState>().inner().clone();
        room.participants(&claude.topic).into_iter().map(|one| one.id).collect::<Vec<_>>()
    };
    let joined = roster();
    begin(&claude, &run);

    // A general API error, a child's and the parent's, and a permission prompt.
    claude.stop_failure(&run, json!({"agent_id": "c0", "error": "server_error"}));
    claude.stop_failure(&run, json!({"error": "server_error"}));
    let mut error = rejection(&run, unix_now() + 7200);
    error["error"] = "api_error".into();
    error["apiErrorStatus"] = 500.into();
    error["quotaLimits"] = Value::Null;
    append(&claude.transcript(&run), error);
    let held = claude.ask(&run, json!({"tool_name": "Bash", "tool_input": {"command": "fixture"}}));
    pause(2500);
    assert!(claude.posts().is_empty());
    claude.hook(&run, "PostToolUse", json!({"tool_name": "Bash", "tool_use_id": "a"}));
    drop(held);

    child_stop(&claude, &run, "c1", unix_now() + 3);
    wait_for("the child's stop notice", || said(&claude, "サブエージェント（c1） は利用上限で停止しました。").pop());
    assert!(said(&claude, CHILD_REACHED).is_empty());
    wait_for("the child's reset notice", || said(&claude, CHILD_REACHED).pop());
    // The parent's own reset is the resume prompt's, not a notice's.
    append(&claude.transcript(&run), rejection(&run, unix_now() + 2));
    wait_for("the parent's stop notice", || said(&claude, PARENT_STOPPED).pop());
    pause(4000);
    assert_eq!(said(&claude, "解除予定時刻になりました").len(), 1);
    assert_eq!(claude.posts().len(), 3);

    // Told by the launch's own watcher only: nothing once it is gone.
    child_stop(&claude, &run, "c2", unix_now() + 3);
    wait_for("the second child's stop notice", || said(&claude, "（c2） は利用上限で停止しました。").pop());
    claude.end(&run);
    let (status, _) = claude.stop_failure(&run, json!({"agent_id": "c3", "error": "rate_limit"}));
    assert_eq!(status, 409);
    pause(4500);
    assert_eq!(claude.posts().len(), 4);
    assert!(claude.posts().iter().all(|post| post.role.as_deref() == Some(terminal_input::ROLE_APP)));
    assert_eq!(roster(), joined);
}

/// resume-notice R-3 and R-6 on a Claude Code seat.
#[test]
fn the_resume_switch_is_read_when_the_prompt_is_due_and_stops_the_prompt_alone() {
    let claude = Claude::new();
    claude.switch(true);
    let run = claude.start(LaunchPolicy::Fresh);
    claude.join();
    claude.switch(false);
    stop(&claude, &run);
    let notice = said(&claude, PARENT_STOPPED).pop().unwrap().content;
    assert!(notice.contains("解除予定は ") && notice.contains("再開の指示を打たない設定"), "{notice}");
    assert!(limited(&claude, &run));
    claude.say("a post with the switch off");
    typed(&run, "a post with the switch off");
    child_stop(&claude, &run, "c1", unix_now() + 2);
    wait_for("the child's reset notice", || said(&claude, CHILD_REACHED).pop());

    let posts = claude.posts().len();
    arm(&claude, unix_now());
    wait_for("the skipped line", || claude.log(resume::LOG_FILE).contains("resume_notice=off").then_some(()));
    pause(1500);
    assert_eq!(run.typed().matches(resume::PROMPT).count(), 0);
    assert_eq!(claude.posts().len(), posts);
    assert!(limited(&claude, &run));

    // Read again at each reset: on, then no such account, then not readable.
    let saved = claude.app().path().app_data_dir().unwrap().join("config.json");
    for (count, save) in [(1, "on"), (2, "no account"), (3, "unreadable")] {
        match save {
            "on" => claude.switch(true),
            "no account" => claude.save(&[]),
            _ => std::fs::write(&saved, "{ not json").unwrap(),
        }
        arm(&claude, unix_now());
        wait_within(FIXTURE_WAIT, save, || {
            (run.typed().matches(resume::PROMPT).count() == count).then_some(())
        });
    }
}

/// The seat as its CLI names itself after going on in a copy: the same launch,
/// another conversation whose file already holds the other's lines, under its
/// own id and with their own times.
fn copied(claude: &Claude, run: Run) -> (Run, String) {
    let history = std::fs::read_to_string(claude.transcript(&run)).unwrap();
    let old = run.parent.clone();
    let run = Run { parent: uuid::Uuid::new_v4().to_string(), ..run };
    for line in history.replace(&old, &run.parent).lines() {
        append(&claude.transcript(&run), serde_json::from_str(line).unwrap());
    }
    (run, old)
}

/// The conversation the running session holds, and the one a relaunch resumes.
fn conversation(claude: &Claude, run: &Run) -> (Option<String>, Option<String>) {
    let app = claude.app();
    let held = app.state::<crate::session::RoomSeats>()
        .native_id_of(&claude.topic, &claude.account.id, run.pty())
        .flatten();
    (held, crate::room_log::session_of(app, &claude.topic, &claude.account.id))
}

/// claude-usage-limit R-18, claude-status-line R-6, claude-hooks R-6 and R-13,
/// topics R-12.
#[test]
fn a_seat_that_goes_on_in_a_copy_is_read_there_and_comes_back_there() {
    let claude = Claude::new();
    let stats = claude.events("session-stats");
    let activity = claude.events("seat-activity");
    let mut run = claude.start(LaunchPolicy::Fresh);
    claude.join();
    begin(&claude, &run);
    let figures = |context: u32| {
        json!({"model": {"id": "fixture"}, "rate_limits": {"five_hour": {"used_percentage": context}},
            "context_window": {"used_percentage": context}})
    };
    claude.status(&run, figures(10));
    let tool = |id: &str, name: &str| json!({"tool_name": name, "tool_use_id": id, "tool_input": {}});
    claude.hook(&run, "PreToolUse", tool("a", "Bash"));
    let first = run.parent.clone();
    let at = |id: &str| (Some(id.to_string()), Some(id.to_string()));
    assert_eq!(conversation(&claude, &run), at(&first));
    // Its own launch and a compaction name the conversation it is in.
    assert_eq!(claude.session_start(&run, "startup"), 200);
    assert!(activity.read().last().unwrap()["line"].as_str().unwrap().contains("Bash"));

    let (copy, _) = copied(&claude, run);
    run = copy;
    // Another launch's word moves nothing, nor does another report of this one.
    let nonce = std::mem::replace(&mut run.nonce, uuid::Uuid::new_v4().to_string());
    assert_eq!(claude.session_start(&run, "fork"), 409);
    run.nonce = nonce;
    claude.status(&run, figures(20));
    claude.hook(&run, "PreToolUse", tool("b", "Grep"));
    assert_eq!(conversation(&claude, &run), at(&first));
    assert_eq!(claude.usage()["context"], 10.0);

    // This launch's does, and takes the status line that came before it.
    let moved = claude.session_start(&run, "fork");
    assert_eq!(conversation(&claude, &run), at(&run.parent));
    assert_eq!(moved, 200);
    assert_eq!(stats.read().last().unwrap()["context"], 20.0);
    assert_eq!(claude.usage()["context"], 20.0);
    assert!(activity.read().last().unwrap()["line"].is_null(), "{:?}", activity.read().last());
    claude.status(&run, figures(30));
    assert_eq!(stats.read().last().unwrap()["context"], 30.0);
    claude.hook(&run, "PreToolUse", tool("c", "Read"));
    assert!(activity.read().last().unwrap()["line"].as_str().unwrap().contains("Read"));

    // What the conversation left behind still reports is not the seat's.
    let copy = std::mem::replace(&mut run.parent, first.clone());
    claude.status(&run, figures(40));
    append(&claude.transcript(&run), rejection(&run, unix_now() + 7200));
    pause(2500);
    assert!(!limited(&claude, &run));
    assert_eq!(stats.read().last().unwrap()["context"], 30.0);
    run.parent = copy;
    append(&claude.transcript(&run), rejection(&run, unix_now() + 7200));
    wait_for("the copy's stop", || limited(&claude, &run).then_some(()));
    wait_for("its notice", || said(&claude, PARENT_STOPPED).pop());
    assert_eq!(said(&claude, PARENT_STOPPED).len(), 1);

    let log = claude.log(resume::LOG_FILE);
    assert!(log.contains(&format!("from={first} to={}", run.parent)), "{log}");
    let token = claude.app().state::<RoomState>().token();
    assert!(!log.contains(&run.nonce) && !log.contains(&token));

    // A restart is of the copy.
    let topic = claude.app().state::<RoomState>().topic_of(&claude.topic).unwrap();
    let back = crate::session::preflight_resume(claude.app(), &claude.account, &topic);
    assert_eq!(back.as_ref(), Ok(&run.parent));
    claude.end(&run);
    let next = claude.start(LaunchPolicy::Resume(back.ok()));
    assert_eq!(next.parent, run.parent);
    // The launch before has no more say.
    run.parent = uuid::Uuid::new_v4().to_string();
    assert_eq!(claude.session_start(&run, "clear"), 409);
    assert_eq!(conversation(&claude, &next), at(&next.parent));
}

/// claude-usage-limit R-18: nothing the conversation before was stopped on is
/// told or typed in the next one, though the copy holds the rejection too.
#[test]
fn a_stop_and_its_resumes_stay_with_the_conversation_they_were_in() {
    let claude = Claude::new();
    let run = claude.start(LaunchPolicy::Fresh);
    claude.join();
    stop(&claude, &run);
    let (run, _) = copied(&claude, run);
    arm(&claude, unix_now() + 2);
    let posts = claude.posts().len();
    let moved = claude.session_start(&run, "fork");
    assert!(!limited(&claude, &run));
    assert_eq!(moved, 200);
    pause(5000);
    assert_eq!(claude.posts().len(), posts);
    assert!(!run.typed().contains(resume::PROMPT));
    assert!(!limited(&claude, &run));

    // A child's, scheduled in the copy, goes with it as well.
    claude.hook(&run, "UserPromptSubmit", json!({}));
    child_stop(&claude, &run, "c1", unix_now() + 2);
    wait_for("the child's stop notice", || said(&claude, "（c1） は利用上限で停止しました。").pop());
    let waiting = || {
        let limits = claude.app().state::<ClaudeLimits>();
        let seats = limits.seats.lock();
        seats[&(claude.topic.clone(), claude.account.id.clone())].child.pending()
    };
    assert!(waiting());
    let next = Run { parent: uuid::Uuid::new_v4().to_string(), ..run };
    assert_eq!(claude.session_start(&next, "clear"), 200);
    assert!(!waiting());
    pause(4000);
    assert!(said(&claude, CHILD_REACHED).is_empty());
    let log = claude.log(resume::LOG_FILE);
    for subject in ["parent", "child"] {
        assert!(log.contains(&format!("subject={subject} after=moved")), "{log}");
    }
}

/// claude-usage-limit R-18: a launch that moved before it held its seat.
#[test]
fn a_move_made_while_the_seat_is_starting_outlives_the_launchs_own_record() {
    let claude = Claude::new();
    let activity = claude.events("seat-activity");
    let run = claude.start(LaunchPolicy::Fresh);
    let key = (claude.topic.clone(), claude.account.id.clone());
    let limits = claude.app().state::<ClaudeLimits>();
    let launched = run.parent.clone();
    let run = Run { parent: uuid::Uuid::new_v4().to_string(), ..run };
    limits.seats.lock().get_mut(&key).unwrap().pty = None;
    assert_eq!(claude.session_start(&run, "fork"), 200);
    let topic = claude.app().state::<RoomState>().topic_of(&claude.topic).unwrap();
    crate::room_log::record_session(claude.app(), &topic, &claude.account.id, &launched).unwrap();
    assert!(activity.read().is_empty());
    limits.bind(claude.app(), &claude.topic, &claude.account.id, &run.nonce, run.pty());
    limits.settle(claude.app(), &topic, &claude.account.id, &run.nonce, run.pty(), &launched);
    let there = Some(run.parent.clone());
    assert_eq!(conversation(&claude, &run), (there.clone(), there));
    // The start heard before the terminal was known is told now (#781).
    let told = activity.read();
    assert_eq!((told.len(), &told[0]["thread_status"]), (1, &json!("idle")));
    assert_eq!(told[0]["pty_id"], run.pty());
}

/// claude-hooks R-13: the hook on the line, run as the CLI runs it.
#[test]
fn the_declared_session_start_hook_moves_the_seat_and_a_background_copys_does_not() {
    let claude = Claude::new();
    let run = claude.start(LaunchPolicy::Fresh);
    let hook = run.settings()["hooks"]["SessionStart"][0]["hooks"][0]["command"].clone();
    let words: Vec<&str> = hook.as_str().unwrap().split(' ').collect();
    let fire = |id: &str, background: bool| {
        use std::io::Write;
        let mut command = std::process::Command::new(words[0]);
        command.args(&words[1..]).env_remove("CLAUDE_JOB_DIR");
        for (name, value) in run.env.as_object().unwrap() {
            command.env(name, value.as_str().unwrap());
        }
        if background {
            command.env("CLAUDE_JOB_DIR", claude.scratch.path());
        }
        let mut child = command.stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        let body = json!({"session_id": id, "transcript_path": "unused", "cwd": "unused",
            "hook_event_name": "SessionStart", "source": "fork"});
        // A background copy ends without reading it.
        let _ = child.stdin.take().unwrap().write_all(body.to_string().as_bytes());
        let ended = child.wait_with_output().unwrap();
        assert!(ended.status.success());
        assert!(ended.stdout.is_empty(), "printed into Claude's context");
    };
    let copy = uuid::Uuid::new_v4().to_string();
    fire(&copy, true);
    let first = Some(run.parent.clone());
    assert_eq!(conversation(&claude, &run), (first.clone(), first));
    fire(&copy, false);
    assert_eq!(conversation(&claude, &run), (Some(copy.clone()), Some(copy)));
}
