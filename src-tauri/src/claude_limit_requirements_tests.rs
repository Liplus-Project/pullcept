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
