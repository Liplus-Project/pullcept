//! Current Claude parent transcript metadata (#342). Never infer from PTY text.
use serde_json::Value;
use std::collections::{HashSet, VecDeque};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

pub const LAUNCH_ENV: &str = "PULLCEPT_CLAUDE_LAUNCH";
// Oversized lines are skipped safely; a later normal parent response can recover.
const LINE_MAX: usize = 4 * 1024 * 1024;

/// The allowed transcript root, including account-specific config directories.
pub fn projects(home: &Path, cwd: &Path, env: &[(String, String)]) -> PathBuf {
    let config = env
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case("CLAUDE_CONFIG_DIR"))
        .map(|(_, v)| PathBuf::from(v))
        .or_else(|| std::env::var_os("CLAUDE_CONFIG_DIR").map(PathBuf::from))
        .unwrap_or_else(|| home.join(".claude"));
    let config = if config.is_absolute() {
        config
    } else {
        cwd.join(config)
    };
    config.join("projects")
}

/// The file a Claude Code seat's login is kept in (#495), beside the
/// transcript root `projects` resolved: `.claude.json` inside that config
/// directory, except for the default `~/.claude`, whose file is
/// `~/.claude.json` in the home directory.
pub fn login_file(home: &Path, root: &Path) -> Option<PathBuf> {
    let config = root.parent()?;
    Some(if config == home.join(".claude") {
        home.join(".claude.json")
    } else {
        config.join(".claude.json")
    })
}

/// The logged-in account in that file's text (#495): its id, and the name the
/// panel shows for it — the email, else the display name. `None` when no
/// account is logged in. Only `oauthAccount` is read; no token is in it.
pub fn login(text: &str) -> Option<(String, String)> {
    let data: Value = serde_json::from_str(text).ok()?;
    let account = &data["oauthAccount"];
    let id = account["accountUuid"].as_str().filter(|s| !s.is_empty())?;
    let name = ["emailAddress", "displayName"]
        .iter()
        .find_map(|key| account[key].as_str().filter(|s| !s.is_empty()))?;
    Some((id.into(), name.into()))
}

/// Only a canonical parent file directly under a project directory is adopted.
/// A subagent path, a traversal or a symlink escaping this root cannot qualify.
pub fn checked(root: &Path, parent: &str, reported: &Path) -> Option<PathBuf> {
    if parent.is_empty()
        || parent
            .chars()
            .any(|c| !c.is_ascii_alphanumeric() && c != '-')
    {
        return None;
    }
    let root = root.canonicalize().ok()?;
    let path = reported.canonicalize().ok()?;
    let rel = path.strip_prefix(&root).ok()?;
    let parts: Vec<_> = rel.components().collect();
    if parts.len() != 2
        || path.file_name()?.to_str()? != format!("{parent}.jsonl")
        || !path.is_file()
    {
        return None;
    }
    Some(path)
}

/// Find an existing parent before spawn, so resume starts at its then EOF.
#[derive(Debug, PartialEq)]
pub enum Search {
    Found(PathBuf),
    Missing,
    Unknown,
}
pub fn search(root: &Path, parent: &str) -> Search {
    let Ok(entries) = std::fs::read_dir(root) else {
        return Search::Unknown;
    };
    let mut found = None;
    for entry in entries {
        let Ok(project) = entry else {
            return Search::Unknown;
        };
        let Ok(kind) = project.file_type() else {
            return Search::Unknown;
        };
        if !kind.is_dir() {
            continue;
        }
        let candidate = project.path().join(format!("{parent}.jsonl"));
        match std::fs::metadata(&candidate) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(_) => return Search::Unknown,
            Ok(_) => {}
        }
        let Some(path) = checked(root, parent, &candidate) else {
            return Search::Unknown;
        };
        if found.is_some() {
            return Search::Unknown;
        }
        found = Some(path);
    }
    found.map(Search::Found).unwrap_or(Search::Missing)
}
pub fn existing(root: &Path, parent: &str) -> Option<PathBuf> {
    match search(root, parent) {
        Search::Found(path) => Some(path),
        _ => None,
    }
}

/// Reporter identity does not depend on the transcript having been created.
/// Unknown native parents keep their old metrics/activity, without a watcher.
pub fn reporter_matches(
    parent: &str,
    expected_nonce: &str,
    nonce: Option<&str>,
    body: &[u8],
) -> bool {
    if nonce != Some(expected_nonce) {
        return false;
    }
    let Ok(v) = serde_json::from_slice::<Value>(body) else {
        return false;
    };
    let Some(id) = v["session_id"].as_str().filter(|s| !s.is_empty()) else {
        return false;
    };
    parent.is_empty() || id == parent
}

/// `reporter_matches` for an activity hook whose body was cut at the app's
/// limit (#659), so it is not JSON. The launch alone is not enough: a `/fork`
/// copy carries the same nonce.
pub fn cut_reporter_matches(
    parent: &str,
    expected_nonce: &str,
    nonce: Option<&str>,
    body: &[u8],
) -> bool {
    nonce == Some(expected_nonce)
        && cut_session_id(body).is_some_and(|id| parent.is_empty() || id == parent)
}

/// The top-level `session_id` of a JSON object that ends partway, when its
/// value came whole before the cut. `None` for a body that is whole, or
/// broken in any other way; one cut right after a number's `-`, `.` or `e` reads
/// as broken too.
fn cut_session_id(body: &[u8]) -> Option<String> {
    use serde::de::{Deserializer, IgnoredAny, MapAccess, Visitor};
    struct Top<'a>(&'a mut Option<String>);
    impl<'de> Visitor<'de> for Top<'_> {
        type Value = ();
        fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("a hook's body")
        }
        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<(), A::Error> {
            while let Some(key) = map.next_key::<String>()? {
                if key == "session_id" {
                    // A repeated key's last value is the one that counts.
                    *self.0 = None;
                    *self.0 = map.next_value::<Value>()?.as_str().map(str::to_string);
                } else {
                    map.next_value::<IgnoredAny>()?;
                }
            }
            Ok(())
        }
    }
    let mut id = None;
    let read = serde_json::Deserializer::from_slice(body).deserialize_map(Top(&mut id));
    read.is_err_and(|e| e.is_eof())
        .then_some(id)?
        .filter(|id| !id.is_empty())
}

/// What an authenticated `SessionStart` says about the seat's conversation
/// (#725).
#[derive(Debug, PartialEq)]
pub enum Started {
    /// The one the seat already has: a launch, a resume or a compaction.
    Same,
    /// Another one, in the same terminal: a copy of it, `/clear` or `/resume`.
    Moved(String),
}

/// The conversation a `SessionStart` of this launch names, or `None` when it
/// moves nothing: another launch's, another event's, a subagent's, or an id a
/// resume line could not carry. A launch whose own conversation is unknown
/// stays that way. The background copy `/fork` makes carries this launch's
/// settings too; the reporter (`claude-session.mjs`) keeps that one silent.
pub fn started(
    parent: &str,
    expected_nonce: &str,
    nonce: Option<&str>,
    body: &[u8],
) -> Option<Started> {
    if parent.is_empty() || nonce != Some(expected_nonce) {
        return None;
    }
    let v: Value = serde_json::from_slice(body).ok()?;
    if v["hook_event_name"] != "SessionStart" || !v["agent_id"].is_null() {
        return None;
    }
    let id = v["session_id"]
        .as_str()
        .filter(|id| super::codex::valid_id(id))?;
    Some(if id == parent {
        Started::Same
    } else {
        Started::Moved(id.into())
    })
}

/// The conversation another report of this launch names when it is not the
/// seat's: its `SessionStart` may still be on the way (#725).
pub fn unmoved(
    parent: &str,
    expected_nonce: &str,
    nonce: Option<&str>,
    body: &[u8],
) -> Option<String> {
    if parent.is_empty() || nonce != Some(expected_nonce) {
        return None;
    }
    let v: Value = serde_json::from_slice(body).ok()?;
    v["session_id"]
        .as_str()
        .filter(|id| *id != parent && super::codex::valid_id(id))
        .map(str::to_string)
}

/// `native` is read by RoomSeats using this launch's PTY, not merely its seat.
pub fn running_matches(parent: &str, native: Option<Option<String>>, live: bool) -> bool {
    live && native.is_some_and(|id| parent.is_empty() || id.as_deref() == Some(parent))
}

/// Shared validation for Starting and Running reporters. Event/agent names do
/// not select transcripts: SubagentStop also reports the parent's path.
pub fn report_path(
    root: &Path,
    parent: &str,
    expected_nonce: &str,
    nonce: Option<&str>,
    body: &[u8],
    current: Option<&Path>,
) -> Option<PathBuf> {
    if parent.is_empty() || !reporter_matches(parent, expected_nonce, nonce, body) {
        return None;
    }
    let v: Value = serde_json::from_slice(body).ok()?;
    let path = checked(root, parent, Path::new(v["transcript_path"].as_str()?))?;
    if current.is_some_and(|p| p != path) {
        return None;
    }
    Some(path)
}

pub fn timestamp(value: &Value) -> Option<i64> {
    value
        .as_str()?
        .parse::<jiff::Timestamp>()
        .ok()
        .map(|t| t.as_millisecond())
}

#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    Rejected {
        at: i64,
        id: String,
        reset: Option<i64>,
    },
    Succeeded {
        at: i64,
        id: String,
    },
}

/// UUID/request identity is deduplicated; content is never copied or logged.
pub fn event(parent: &str, value: &Value) -> Option<Event> {
    if value["type"] != "assistant" || value["isSidechain"] != false {
        return None;
    }
    let ids = [value["sessionId"].as_str(), value["session_id"].as_str()];
    if !ids.iter().any(|id| *id == Some(parent)) || ids.iter().flatten().any(|id| *id != parent) {
        return None;
    }
    let at = timestamp(&value["timestamp"])?;
    let id = value["uuid"]
        .as_str()
        .filter(|s| !s.is_empty())
        .or_else(|| value["requestId"].as_str().filter(|s| !s.is_empty()))?
        .to_string();
    if value["isApiErrorMessage"] == true
        && value["error"] == "rate_limit"
        && (value["apiErrorStatus"] == 429 || value["quotaLimits"]["status"] == "rejected")
    {
        return Some(Event::Rejected {
            at,
            id,
            reset: super::claude_notice::reset(value, at),
        });
    }
    let model = value["message"]["model"].as_str()?;
    if (!value["isApiErrorMessage"].is_null() && value["isApiErrorMessage"] != false)
        || !value["error"].is_null()
        || model.is_empty()
        || model.starts_with('<')
        || value["requestId"].as_str().is_none_or(|s| s.is_empty())
    {
        return None;
    }
    Some(Event::Succeeded { at, id })
}

/// How far back from a restarted launch's baseline the last parent event is
/// looked for (#366). A limited parent writes no responses, so its rejection
/// sits near the end; one older than this window restores nothing.
pub const RESTORE_WINDOW: u64 = 4 * 1024 * 1024;

/// The parent's last rejection before `end`, when it is the parent's last
/// event there (#366): `(at_ms, reset)`. A normal response after it, another
/// parent's or a child's line, and an unreadable file all give `None`.
pub fn last_rejection(path: &Path, parent: &str, end: u64) -> Option<(i64, Option<i64>)> {
    let mut f = std::fs::File::open(path).ok()?;
    let end = end.min(f.metadata().ok()?.len());
    let start = end.saturating_sub(RESTORE_WINDOW);
    f.seek(SeekFrom::Start(start)).ok()?;
    let mut bytes = Vec::new();
    f.take(end - start).read_to_end(&mut bytes).ok()?;
    let mut lines = bytes.split(|b| *b == b'\n');
    if start > 0 {
        lines.next(); // A line cut by the window is not read.
    }
    let mut last = None;
    for line in lines {
        if let Some(e) = serde_json::from_slice(line)
            .ok()
            .and_then(|v| event(parent, &v))
        {
            last = Some(e);
        }
    }
    match last? {
        Event::Rejected { at, reset, .. } => Some((at, reset)),
        Event::Succeeded { .. } => None,
    }
}

/// One launch's chronological state. A reset/status report cannot change it.
pub struct State {
    pub limited: bool,
    floor: i64,
    latest: i64,
    rejected: Option<i64>,
    seen: HashSet<String>,
    order: VecDeque<String>,
}
impl State {
    /// `limited` = the launch starts stopped: its parent's last event before
    /// it is an unanswered rejection (#366, `last_rejection`).
    pub fn new(floor: i64, limited: bool) -> Self {
        Self {
            limited,
            floor,
            latest: floor - 1,
            rejected: None,
            seen: HashSet::new(),
            order: VecDeque::new(),
        }
    }
    pub fn apply(&mut self, event: Event) -> bool {
        let (at, id, rejection) = match event {
            Event::Rejected { at, id, .. } => (at, id, true),
            Event::Succeeded { at, id } => (at, id, false),
        };
        if at < self.floor || at < self.latest || self.seen.contains(&id) {
            return false;
        }
        self.seen.insert(id.clone());
        self.order.push_back(id);
        if self.order.len() > 4096 {
            if let Some(id) = self.order.pop_front() {
                self.seen.remove(&id);
            }
        }
        self.latest = at;
        if rejection {
            self.rejected = Some(at);
            self.limited = true;
        } else if self.rejected.is_none_or(|rejected| at > rejected) {
            self.limited = false;
        }
        true
    }
}

/// Incremental, bounded reader, retaining only an incomplete metadata line.
/// Missing files leave the state alone. Replacement restarts reading, while
/// launch timestamp and UUID guards prevent historical/duplicate recovery.
pub struct Tail {
    offset: u64,
    partial: Vec<u8>,
    skipping: bool,
    checkpoint: Option<u64>,
    created: Option<std::time::SystemTime>,
    modified: Option<std::time::SystemTime>,
}
impl Tail {
    pub fn new(path: &Path, offset: u64) -> Self {
        Self {
            offset,
            partial: Vec::new(),
            skipping: false,
            created: std::fs::metadata(path).ok().and_then(|m| m.created().ok()),
            modified: std::fs::metadata(path).ok().and_then(|m| m.modified().ok()),
            checkpoint: std::fs::File::open(path)
                .ok()
                .and_then(|mut f| fingerprint(&mut f, offset).ok()),
        }
    }
    pub fn feed(&mut self, parent: &str, bytes: &[u8]) -> Vec<Event> {
        let mut events = Vec::new();
        for &b in bytes {
            if b == b'\n' {
                if !self.skipping {
                    if let Ok(v) = serde_json::from_slice(&self.partial) {
                        if let Some(e) = event(parent, &v) {
                            events.push(e);
                        }
                    }
                }
                self.partial.clear();
                self.skipping = false;
            } else if !self.skipping {
                if self.partial.len() == LINE_MAX {
                    self.partial.clear();
                    self.skipping = true;
                } else {
                    self.partial.push(b);
                }
            }
        }
        events
    }
    pub fn read(&mut self, path: &Path, parent: &str) -> std::io::Result<Vec<Event>> {
        let mut f = std::fs::File::open(path)?;
        let meta = f.metadata()?;
        if meta.len() < self.offset
            || self
                .created
                .is_some_and(|old| meta.created().ok() != Some(old))
            || (meta.len() == self.offset
                && self
                    .modified
                    .is_some_and(|old| meta.modified().ok() != Some(old)))
            || self
                .checkpoint
                .is_some_and(|old| fingerprint(&mut f, self.offset).ok() != Some(old))
        {
            self.offset = 0;
            self.partial.clear();
            self.skipping = false;
        }
        f.seek(SeekFrom::Start(self.offset))?;
        let mut bytes = Vec::new();
        f.by_ref().take(1024 * 1024).read_to_end(&mut bytes)?;
        self.offset += bytes.len() as u64;
        self.created = meta.created().ok();
        self.modified = meta.modified().ok();
        self.checkpoint = Some(fingerprint(&mut f, self.offset)?);
        let events = self.feed(parent, &bytes);
        Ok(events)
    }
}
fn fingerprint(f: &mut std::fs::File, offset: u64) -> std::io::Result<u64> {
    use std::hash::{Hash, Hasher};
    let start = offset.saturating_sub(128);
    f.seek(SeekFrom::Start(start))?;
    let mut bytes = vec![0; (offset - start) as usize];
    f.read_exact(&mut bytes)?;
    let mut hash = std::collections::hash_map::DefaultHasher::new();
    bytes.hash(&mut hash);
    f.seek(SeekFrom::Start(0))?;
    let mut prefix = vec![0; offset.min(128) as usize];
    f.read_exact(&mut prefix)?;
    prefix.hash(&mut hash);
    Ok(hash.finish())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn login_file_sits_beside_the_config_directory() {
        let home = Path::new("/h");
        assert_eq!(
            login_file(home, &home.join(".claude").join("projects")),
            Some(home.join(".claude.json"))
        );
        let other = Path::new("/c/lin");
        assert_eq!(
            login_file(home, &other.join("projects")),
            Some(other.join(".claude.json"))
        );
    }
    #[test]
    fn login_reads_id_and_email_then_display_name() {
        let text = json!({"oauthAccount": {"accountUuid": "a1", "emailAddress": "x@example.com",
            "displayName": "X"}})
        .to_string();
        assert_eq!(login(&text), Some(("a1".into(), "x@example.com".into())));
        let text = json!({"oauthAccount": {"accountUuid": "a1", "emailAddress": "",
            "displayName": "X"}})
        .to_string();
        assert_eq!(login(&text), Some(("a1".into(), "X".into())));
        assert_eq!(
            login(&json!({"oauthAccount": {"emailAddress": "x@example.com"}}).to_string()),
            None
        );
        assert_eq!(login("{}"), None);
        assert_eq!(login("not json"), None);
    }
    const PARENT: &str = "512c102e-fe28-4e8e-8f23-6cc4226ce2fc";
    fn line(second: u32, rejected: bool) -> Value {
        let mut v = json!({"type":"assistant", "sessionId":PARENT, "session_id":PARENT,
            "isSidechain":false, "timestamp":format!("2026-10-09T14:00:{second:02}.000Z"),
            "uuid":format!("event-{second}"), "requestId":format!("request-{second}"),
            "message":{"model":"claude-opus-5-5"}});
        if rejected {
            v["isApiErrorMessage"] = json!(true);
            v["error"] = json!("rate_limit");
            v["apiErrorStatus"] = json!(429);
            v["quotaLimits"] = json!({"status":"rejected"});
            v["message"]["model"] = json!("<synthetic>");
        }
        v
    }
    fn bytes(v: &Value) -> Vec<u8> {
        let mut b = serde_json::to_vec(v).unwrap();
        b.push(b'\n');
        b
    }
    fn dir() -> PathBuf {
        let p = std::env::temp_dir().join(format!("pullcept-claude-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn observed_parent_reject_normal_without_error_flag_and_reject_again() {
        let mut state = State::new(timestamp(&line(0, false)["timestamp"]).unwrap(), false);
        state.apply(event(PARENT, &line(1, true)).unwrap());
        assert!(state.limited);
        state.apply(event(PARENT, &line(2, false)).unwrap());
        assert!(!state.limited);
        state.apply(event(PARENT, &line(3, true)).unwrap());
        assert!(state.limited);
        state.apply(event(PARENT, &line(2, false)).unwrap());
        assert!(state.limited);
        let mut duplicate = line(2, false);
        duplicate["timestamp"] = line(4, false)["timestamp"].clone();
        state.apply(event(PARENT, &duplicate).unwrap());
        assert!(state.limited);
        state.apply(event(PARENT, &line(4, false)).unwrap());
        assert!(!state.limited);
    }
    #[test]
    fn child_other_parent_synthetic_errors_and_usage_are_not_success() {
        for (key, value) in [
            ("isSidechain", json!(true)),
            ("sessionId", json!("another-parent")),
            ("isApiErrorMessage", json!(true)),
            ("requestId", Value::Null),
        ] {
            let mut v = line(1, false);
            v[key] = value;
            assert_eq!(event(PARENT, &v), None, "{key}");
        }
        let mut v = line(1, false);
        v["message"]["model"] = json!("<synthetic>");
        assert_eq!(event(PARENT, &v), None);
        assert_eq!(
            event(
                PARENT,
                &json!({"type":"status", "rate_limits":{"five_hour":{"used_percentage":0}}})
            ),
            None
        );
        let mut v = line(1, false);
        v["isApiErrorMessage"] = json!(false);
        assert!(event(PARENT, &v).is_some());
    }
    #[test]
    fn history_and_equal_timestamp_do_not_recover_current_rejection() {
        let floor = timestamp(&line(10, false)["timestamp"]).unwrap();
        let mut state = State::new(floor, true);
        state.apply(event(PARENT, &line(9, false)).unwrap());
        assert!(state.limited);
        state.apply(event(PARENT, &line(10, true)).unwrap());
        let mut same_time = line(10, false);
        same_time["uuid"] = json!("same-time");
        state.apply(event(PARENT, &same_time).unwrap());
        assert!(state.limited);
        state.apply(event(PARENT, &line(11, false)).unwrap());
        assert!(!state.limited);
    }
    #[test]
    fn starting_and_bound_reports_validate_generation_parent_and_root_not_event_name() {
        let root = dir();
        let project = root.join("custom-project-name");
        std::fs::create_dir(&project).unwrap();
        let path = project.join(format!("{PARENT}.jsonl"));
        std::fs::write(&path, "").unwrap();
        let body = serde_json::to_vec(&json!({"session_id":PARENT, "transcript_path":path,
            "hook_event_name":"SubagentStop", "agent_id":"child"}))
        .unwrap();
        let current =
            report_path(&root, PARENT, "new-launch", Some("new-launch"), &body, None).unwrap();
        assert!(report_path(
            &root,
            PARENT,
            "new-launch",
            Some("new-launch"),
            &body,
            Some(&current)
        )
        .is_some());
        for nonce in [None, Some("old-launch")] {
            assert!(report_path(&root, PARENT, "new-launch", nonce, &body, None).is_none());
        }
        assert!(report_path(
            &root,
            "other-parent",
            "new-launch",
            Some("new-launch"),
            &body,
            None
        )
        .is_none());
        let child = project.join("subagents");
        std::fs::create_dir(&child).unwrap();
        std::fs::write(child.join(format!("{PARENT}.jsonl")), "").unwrap();
        assert!(checked(&root, PARENT, &child.join(format!("{PARENT}.jsonl"))).is_none());
        let outside = root.join(format!("{PARENT}.jsonl"));
        std::fs::write(&outside, "").unwrap();
        assert!(checked(&root, PARENT, &outside).is_none());
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn config_scope_honors_relative_custom_config_and_named_project() {
        let base = dir();
        let cwd = base.join("work");
        std::fs::create_dir(&cwd).unwrap();
        let root = projects(
            &base,
            &cwd,
            &[("CLAUDE_CONFIG_DIR".into(), "../custom-config".into())],
        );
        let project = root.join("named-project");
        std::fs::create_dir_all(&project).unwrap();
        let path = project.join(format!("{PARENT}.jsonl"));
        std::fs::write(&path, "").unwrap();
        assert_eq!(existing(&root, PARENT), path.canonicalize().ok());
        std::fs::remove_dir_all(base).unwrap();
    }
    #[test]
    fn missing_transcript_preserves_reporters_and_can_be_adopted_later() {
        let root = dir();
        let project = root.join("project");
        std::fs::create_dir(&project).unwrap();
        let path = project.join(format!("{PARENT}.jsonl"));
        let body = serde_json::to_vec(&json!({"session_id":PARENT,"transcript_path":path,"hook_event_name":"UserPromptSubmit"})).unwrap();
        assert!(reporter_matches(PARENT, "launch", Some("launch"), &body));
        assert!(report_path(&root, PARENT, "launch", Some("launch"), &body, None).is_none());
        std::fs::write(&path, "").unwrap();
        assert!(report_path(&root, PARENT, "launch", Some("launch"), &body, None).is_some());
        assert!(reporter_matches("", "launch", Some("launch"), &body));
        assert!(report_path(&root, "", "launch", Some("launch"), &body, None).is_none());
        assert!(!reporter_matches(PARENT, "launch", Some("previous"), &body));
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn a_cut_body_is_matched_on_the_session_id_read_whole_before_the_cut() {
        let matches = |parent, nonce, body: &str| {
            cut_reporter_matches(parent, "launch", nonce, body.as_bytes())
        };
        let own = format!(r#""session_id":"{PARENT}""#);
        let whole = format!(
            r#"{{{own},"cwd":"\u3042\\あ","n":[15,true,null],"tool_response":{{"session_id":"other","out":"あ"}}}}"#
        );
        serde_json::from_str::<Value>(&whole).unwrap();
        // Every cut, inside a character too, once the id's value is closed.
        for end in 0..=whole.len() {
            assert_eq!(
                cut_reporter_matches(PARENT, "launch", Some("launch"), &whole.as_bytes()[..end]),
                (own.len() + 1..whole.len()).contains(&end),
                "{end}"
            );
        }
        let cut = format!(r#"{{{own},"tool_response":"cut"#);
        assert!(matches("", Some("launch"), &cut));
        assert!(!matches("another", Some("launch"), &cut));
        for nonce in [None, Some(""), Some("previous")] {
            assert!(!matches(PARENT, nonce, &cut), "{nonce:?}");
        }
        for refused in [
            // Only the top level names the conversation.
            format!(r#"{{"tool_input":{{{own}}},"tool_response":"cut"#),
            format!(r#"{{"tool_response":"{{\"session_id\":\"{PARENT}\",cut"#),
            format!(r#"[{{{own},"tool_response":"cut"#),
            format!(r#"{{"tool_response":{{{own},"out":"cut"#),
            format!(r#"{{{own},"session_id":"oth"#),
            format!(r#"{{{own},"session_id":"other","tool_response":"cut"#),
            // Broken, not cut.
            format!("{{{own}, not json"),
        ] {
            assert!(!matches(PARENT, Some("launch"), &refused), "{refused}");
        }
        for unnamed in [
            r#"{"session_id":"","a":"cut"#,
            r#"{"session_id":7,"a":"cut"#,
            r#"{"a":"cut"#,
        ] {
            assert!(!matches("", Some("launch"), unnamed), "{unnamed}");
        }
    }
    #[test]
    fn only_this_launchs_own_session_start_names_another_conversation() {
        const COPY: &str = "7b31bcbf-129c-4b91-8a05-c53f6c414626";
        let body = |fields: Value| {
            let mut body =
                json!({"hook_event_name":"SessionStart","source":"fork","session_id":COPY});
            for (key, value) in fields.as_object().unwrap() {
                body[key] = value.clone();
            }
            body.to_string().into_bytes()
        };
        let read = |nonce, body: &[u8]| started(PARENT, "launch", nonce, body);
        for source in ["fork", "clear", "resume"] {
            assert_eq!(
                read(Some("launch"), &body(json!({"source": source}))),
                Some(Started::Moved(COPY.into()))
            );
        }
        assert_eq!(
            read(Some("launch"), &body(json!({"session_id": PARENT}))),
            Some(Started::Same)
        );
        for nonce in [None, Some(""), Some("previous")] {
            assert_eq!(read(nonce, &body(json!({}))), None, "{nonce:?}");
        }
        for wrong in [
            json!({"hook_event_name": "UserPromptSubmit"}),
            json!({"hook_event_name": null}),
            json!({"agent_id": "child"}),
            json!({"session_id": null}),
            json!({"session_id": ""}),
            json!({"session_id": "7b31bcbf-129c-4b91-8a05-c53f6c41462&"}),
        ] {
            assert_eq!(read(Some("launch"), &body(wrong.clone())), None, "{wrong}");
        }
        assert_eq!(read(Some("launch"), b"{ not json"), None);
        assert_eq!(
            started("", "launch", Some("launch"), &body(json!({}))),
            None
        );

        let status = json!({"session_id": COPY}).to_string().into_bytes();
        assert_eq!(
            unmoved(PARENT, "launch", Some("launch"), &status),
            Some(COPY.into())
        );
        assert_eq!(unmoved(PARENT, "launch", Some("previous"), &status), None);
        assert_eq!(unmoved(COPY, "launch", Some("launch"), &status), None);
        assert_eq!(unmoved("", "launch", Some("launch"), &status), None);
    }
    #[test]
    fn snapshots_require_current_live_pty_and_expected_parent() {
        assert!(running_matches(PARENT, Some(Some(PARENT.into())), true));
        assert!(!running_matches(PARENT, None, true)); // Old PTY after relaunch.
        assert!(!running_matches(
            PARENT,
            Some(Some("other-parent".into())),
            true
        ));
        assert!(!running_matches(PARENT, Some(Some(PARENT.into())), false));
        assert!(!running_matches(PARENT, Some(None), true));
        assert!(running_matches("", Some(None), true)); // Metrics only; no parent inference.
    }
    #[test]
    fn ambiguous_or_unreadable_search_is_not_missing_resume() {
        let root = dir();
        assert_eq!(search(&root, PARENT), Search::Missing);
        assert_eq!(search(&root.join("missing-root"), PARENT), Search::Unknown);
        for project in ["a", "b"] {
            let dir = root.join(project);
            std::fs::create_dir(&dir).unwrap();
            std::fs::write(dir.join(format!("{PARENT}.jsonl")), "").unwrap();
        }
        assert_eq!(search(&root, PARENT), Search::Unknown);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn a_success_then_a_rejection_in_the_next_chunk_or_a_partial_line_is_read_in_order() {
        let root = dir();
        let path = root.join("catchup.jsonl");
        let mut all = bytes(&line(2, false));
        all.extend(vec![b'x'; 1024 * 1024]);
        all.push(b'\n');
        all.extend(bytes(&line(3, true)));
        std::fs::write(&path, all).unwrap();
        let mut tail = Tail::new(&path, 0);
        let mut state = State::new(0, true);
        for e in tail.read(&path, PARENT).unwrap() {
            state.apply(e);
        }
        assert!(!state.limited);
        for e in tail.read(&path, PARENT).unwrap() {
            state.apply(e);
        }
        assert!(state.limited);
        let normal = bytes(&line(4, false));
        use std::io::Write;
        let mut file = std::fs::OpenOptions::new()
            .append(true)
            .open(&path)
            .unwrap();
        file.write_all(&normal[..normal.len() - 1]).unwrap();
        assert!(tail.read(&path, PARENT).unwrap().is_empty());
        assert!(state.limited);
        file.write_all(b"\n").unwrap();
        drop(file);
        for e in tail.read(&path, PARENT).unwrap() {
            state.apply(e);
        }
        assert!(!state.limited);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn incremental_partial_duplicate_and_missing_or_replaced_transcript() {
        let root = dir();
        let path = root.join("test.jsonl");
        std::fs::write(&path, bytes(&line(1, true))).unwrap();
        let mut tail = Tail::new(&path, 0);
        let mut state = State::new(0, false);
        for e in tail.read(&path, PARENT).unwrap() {
            state.apply(e);
        }
        assert!(state.limited);
        let normal = bytes(&line(2, false));
        use std::io::Write;
        let mut file = std::fs::OpenOptions::new()
            .append(true)
            .open(&path)
            .unwrap();
        file.write_all(&normal[..normal.len() - 1]).unwrap();
        assert!(tail.read(&path, PARENT).unwrap().is_empty());
        assert!(state.limited);
        file.write_all(b"\n").unwrap();
        drop(file);
        for e in tail.read(&path, PARENT).unwrap() {
            state.apply(e);
        }
        assert!(!state.limited);
        assert!(tail.read(&path, PARENT).unwrap().is_empty());
        std::fs::remove_file(&path).unwrap();
        assert!(tail.read(&path, PARENT).is_err());
        std::fs::write(&path, bytes(&line(3, true))).unwrap();
        for e in tail.read(&path, PARENT).unwrap() {
            state.apply(e);
        }
        assert!(state.limited);
        std::fs::write(&path, bytes(&line(1, false))).unwrap();
        for e in tail.read(&path, PARENT).unwrap() {
            state.apply(e);
        }
        assert!(state.limited);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn resumed_tail_starts_at_pre_spawn_eof() {
        let root = dir();
        let path = root.join("resume.jsonl");
        let old = bytes(&line(1, true));
        std::fs::write(&path, &old).unwrap();
        let mut tail = Tail::new(&path, old.len() as u64);
        let mut appended = old;
        appended.extend(bytes(&line(2, false)));
        std::fs::write(&path, appended).unwrap();
        assert_eq!(
            tail.read(&path, PARENT).unwrap(),
            vec![event(PARENT, &line(2, false)).unwrap()]
        );
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn equal_length_replacement_with_shared_suffix_is_read_again() {
        let root = dir();
        let path = root.join("replace.jsonl");
        let mut first = line(2, false);
        let mut second = line(3, true);
        first["padding"] = json!("x".repeat(300));
        second["padding"] = json!("x".repeat(300));
        let difference = bytes(&second).len() - bytes(&first).len();
        first["padding"] = json!("x".repeat(300 + difference));
        assert_eq!(bytes(&first).len(), bytes(&second).len());
        std::fs::write(&path, bytes(&first)).unwrap();
        let mut tail = Tail::new(&path, 0);
        assert_eq!(
            tail.read(&path, PARENT).unwrap(),
            vec![event(PARENT, &first).unwrap()]
        );
        std::fs::write(&path, bytes(&second)).unwrap();
        assert_eq!(
            tail.read(&path, PARENT).unwrap(),
            vec![event(PARENT, &second).unwrap()]
        );
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn large_normal_and_oversized_line_skip_cannot_forge_partial_recovery() {
        let mut tail = Tail::new(Path::new("unused"), 0);
        let mut normal = line(2, false);
        normal["message"]["content"] = json!("x".repeat(128 * 1024));
        assert_eq!(tail.feed(PARENT, &bytes(&normal)).len(), 1);
        let mut oversized = vec![b'x'; LINE_MAX + 1];
        oversized.extend(bytes(&line(3, false)));
        assert!(tail.feed(PARENT, &oversized).is_empty());
        assert_eq!(tail.feed(PARENT, &bytes(&line(4, false))).len(), 1);
    }
    #[test]
    fn restart_reads_the_parents_last_rejection_and_its_reset() {
        let root = dir();
        let path = root.join(format!("{PARENT}.jsonl"));
        let at = timestamp(&line(5, true)["timestamp"]).unwrap();
        let mut rejected = line(5, true);
        rejected["quotaLimits"]["resetsAt"] = json!(at / 1000 + 3600);
        let mut other = line(6, false);
        other["sessionId"] = json!("another-parent");
        other["session_id"] = json!("another-parent");
        let mut child = line(7, false);
        child["isSidechain"] = json!(true);
        let mut body = bytes(&line(1, false));
        body.extend(bytes(&rejected));
        body.extend(bytes(&other));
        body.extend(bytes(&child));
        body.extend(b"{\"type\":\"user\"}\n");
        std::fs::write(&path, &body).unwrap();
        let end = body.len() as u64;
        // The rejection is the parent's last event: its reset comes back.
        assert_eq!(
            last_rejection(&path, PARENT, end),
            Some((at, Some(at / 1000 + 3600)))
        );
        // Another parent's file reading gives nothing of this parent's.
        assert_eq!(last_rejection(&path, "another-parent", end), None);
        // Only bytes before the baseline count.
        let before = bytes(&line(1, false)).len() as u64;
        assert_eq!(last_rejection(&path, PARENT, before), None);
        // A normal response after the rejection means it was answered.
        let mut answered = body.clone();
        answered.extend(bytes(&line(8, false)));
        std::fs::write(&path, &answered).unwrap();
        assert_eq!(last_rejection(&path, PARENT, answered.len() as u64), None);
        assert_eq!(
            last_rejection(&root.join("missing.jsonl"), PARENT, 10),
            None
        );
        std::fs::remove_dir_all(root).unwrap();
    }
}
