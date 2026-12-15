//! A private app prompt started as a turn on a Codex seat's own thread (#686).
//!
//! A Claude Code seat takes a private prompt through its terminal (#684): the
//! app waits for the launch's status line and types it. A Codex seat has no
//! such sign that its TUI can take input, and text typed into a TUI still
//! starting up is lost. The app is already a client of the seat's thread
//! (`codex_app_server`'s observer), so it starts the turn there with
//! `turn/start` instead, and the TUI follows that turn as it follows one begun
//! from the phone.
//!
//! Pure part only: which prompt is sent when, and when the turn it began has
//! ended. The socket is the observer's, in `src-tauri/src/codex_app_server.rs`.
use serde_json::{json, Value};
use std::collections::VecDeque;

/// Request ids the observer sends `turn/start` with. Above the observer's own
/// requests and `codex_remote::detach`'s (`1_000_001`, `1_000_002`).
pub const FIRST_ID: u64 = 2_000_000;

/// How many ended turn ids are remembered, for a `turn/completed` that
/// arrives before the `turn/start` answer naming the same turn.
const ENDED_KEPT: usize = 8;

pub fn turn_start_params(thread_id: &str, text: &str) -> Value {
    json!({"threadId": thread_id, "input": [{"type": "text", "text": text}]})
}

/// One seat's private prompts: at most one offered, sent or running at a time.
#[derive(Debug)]
pub struct PromptTurns {
    next_id: u64,
    queued: Option<String>,
    asked: Option<u64>,
    running: Option<String>,
    ended: VecDeque<String>,
    failed: bool,
    /// The thread's state as the observer last read it (`take`).
    thread_idle: bool,
}

impl Default for PromptTurns {
    fn default() -> Self {
        Self {
            next_id: FIRST_ID,
            queued: None,
            asked: None,
            running: None,
            ended: VecDeque::new(),
            failed: false,
            thread_idle: false,
        }
    }
}

impl PromptTurns {
    /// Nothing offered, sent or running, and the line still works.
    pub fn free(&self) -> bool {
        !self.failed && self.queued.is_none() && self.asked.is_none() && self.running.is_none()
    }

    /// Free, and the thread was idle when the observer last read it: no turn
    /// of the person's, the room's or the app's is under way. The heartbeat
    /// (#683) is offered only then, so a turn already running is not followed
    /// by one saved up for it.
    pub fn ready(&self) -> bool {
        self.free() && self.thread_idle
    }

    /// The server refused a prompt, or the observer's connection ended. What is
    /// still to be delivered stays in room history.
    pub fn failed(&self) -> bool {
        self.failed
    }

    /// Offer one prompt. Refused while another is in flight or the line failed.
    pub fn offer(&mut self, text: String) -> bool {
        if !self.free() {
            return false;
        }
        self.queued = Some(text);
        true
    }

    /// The prompt to send now, with its request id: only while the thread is
    /// idle, so a turn the person started in the terminal is never stepped on.
    pub fn take(&mut self, thread_idle: bool) -> Option<(u64, String)> {
        self.thread_idle = thread_idle;
        if !thread_idle || self.failed || self.asked.is_some() || self.running.is_some() {
            return None;
        }
        let text = self.queued.take()?;
        let id = self.next_id;
        self.next_id += 1;
        self.asked = Some(id);
        Some((id, text))
    }

    /// One message from the server on the observer's connection.
    pub fn hear(&mut self, thread_id: &str, message: &Value) {
        if let Some(asked) = self.asked {
            if message.get("method").is_none() && message["id"].as_u64() == Some(asked) {
                self.asked = None;
                match message["result"]["turn"]["id"].as_str() {
                    Some(turn) if message.get("error").is_none() => {
                        if !self.ended.iter().any(|ended| ended == turn) {
                            self.running = Some(turn.to_string());
                        }
                    }
                    _ => self.failed = true,
                }
                return;
            }
        }
        if message["method"] == "turn/completed"
            && message["params"]["threadId"].as_str() == Some(thread_id)
        {
            let Some(turn) = message["params"]["turn"]["id"].as_str() else {
                return;
            };
            if self.running.as_deref() == Some(turn) {
                self.running = None;
            }
            if self.ended.len() == ENDED_KEPT {
                self.ended.pop_front();
            }
            self.ended.push_back(turn.to_string());
        }
    }

    /// The observer's connection ended.
    pub fn disconnect(&mut self) {
        self.failed = true;
        self.queued = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const T: &str = "thread-1";

    fn answer(id: u64, turn: &str) -> Value {
        json!({"id": id, "result": {"turn": {"id": turn, "status": "inProgress"}}})
    }

    fn completed(thread: &str, turn: &str) -> Value {
        json!({"method": "turn/completed", "params": {"threadId": thread, "turn": {"id": turn}}})
    }

    #[test]
    fn ready_needs_a_free_line_and_an_idle_thread() {
        let mut turns = PromptTurns::default();
        assert!(!turns.ready());
        assert!(turns.take(true).is_none());
        assert!(turns.ready());
        assert!(turns.take(false).is_none());
        assert!(!turns.ready());
        turns.take(true);
        assert!(turns.offer("hb".into()));
        assert!(!turns.ready());
    }

    #[test]
    fn a_prompt_is_sent_only_while_idle_and_frees_the_line_when_its_turn_ends() {
        let mut turns = PromptTurns::default();
        assert!(turns.free());
        assert!(turns.offer("hello".into()));
        assert!(
            !turns.offer("second".into()),
            "one prompt in flight at a time"
        );
        assert_eq!(
            turns.take(false),
            None,
            "a turn the terminal runs is not stepped on"
        );
        let (id, text) = turns.take(true).expect("sent once idle");
        assert_eq!((id, text.as_str()), (FIRST_ID, "hello"));
        assert_eq!(turns.take(true), None);
        assert!(!turns.free());
        turns.hear(T, &answer(id, "turn-a"));
        assert!(!turns.free(), "the turn is still running");
        turns.hear(T, &completed("other", "turn-a"));
        turns.hear(T, &completed(T, "turn-b"));
        assert!(!turns.free(), "only its own turn's end frees the line");
        turns.hear(T, &completed(T, "turn-a"));
        assert!(turns.free());
        assert!(turns.offer("next".into()));
        assert_eq!(turns.take(true).map(|(id, _)| id), Some(FIRST_ID + 1));
    }

    #[test]
    fn an_end_heard_before_the_answer_still_frees_the_line() {
        let mut turns = PromptTurns::default();
        turns.offer("hello".into());
        let (id, _) = turns.take(true).unwrap();
        turns.hear(T, &completed(T, "turn-a"));
        turns.hear(T, &answer(id, "turn-a"));
        assert!(turns.free());
    }

    #[test]
    fn a_refusal_or_a_lost_connection_fails_the_line() {
        let mut turns = PromptTurns::default();
        turns.offer("hello".into());
        let (id, _) = turns.take(true).unwrap();
        turns.hear(T, &json!({"id": id, "error": {"message": "busy"}}));
        assert!(turns.failed());
        assert!(!turns.free());
        assert!(!turns.offer("again".into()));

        let mut turns = PromptTurns::default();
        turns.offer("hello".into());
        turns.disconnect();
        assert!(turns.failed());
        assert_eq!(turns.take(true), None);
    }

    #[test]
    fn the_turn_start_carries_the_text_as_user_input_on_the_seat_thread() {
        assert_eq!(
            turn_start_params(T, "[pullcept] {}\nbody"),
            json!({"threadId": T, "input": [{"type": "text", "text": "[pullcept] {}\nbody"}]}),
        );
    }
}
