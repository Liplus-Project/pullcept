//! The room's log, kept one file per topic.
//!
//! What was said in the room, so an exchange can be read back after the window
//! that showed it has closed. The room itself keeps nothing: its lines live in
//! the DOM, and closing the app took them (#48).
//!
//! **A topic is the unit.** The log used to be one file per room and one flow
//! of posts, which is the shape #48 left behind and #115 replaces: a topic is
//! not a section of a transcript, it is the vessel a conversation happens in.
//! Opening one puts it back in the room and the talk continues in it. The
//! boundary between two topics is drawn by hand — 新規 — and has nothing to do
//! with when the app was started: one run may hold several topics, and one
//! topic may span several runs.
//!
//! The layout that follows from that:
//!
//! ```text
//! logs/{room}/index.json      one entry per topic: name, when it was made,
//!                             and the session each account was in
//! logs/{room}/{topic}.sqlite  one topic's posts, one row each, appended to
//! ```
//!
//! One file per topic rather than one file with a `topic_id` column, for two
//! reasons that both have to hold. Reading one topic reads one file, where a
//! column would make every read a read of everything ever said (#114). And a
//! topic has something to carry that a post does not: the session each account
//! was in while it was open. A per-post column has nowhere to put that; the
//! index does.
//!
//! **The directory is what exists; the index annotates it.** A topic's posts
//! are the file, and `read_index` adopts any topic file it finds without an
//! entry. That is what makes lazy creation safe: a launch mints a topic and
//! writes nothing, so a run where nothing was said leaves no row in the list
//! (#115, 決定5から導かれること) — and the one window that would otherwise
//! open, a crash between the post reaching the file and the entry reaching the
//! index, closes because the file alone is enough to rebuild the entry.
//!
//! **The store itself is the `topic-index` crate; this file is the app's door
//! to it.** What is here needs tauri — the path to the room's directory comes
//! out of `AppHandle`, the lock over read-modify-write of the index is held
//! here, and the screen is told from here that the list changed. What is not
//! here is everything that only ever needed the directory: the shapes, the
//! reconciliation, the title, the parse, and the delete. That split is the one
//! docs/5-development.md named under テストの配置 before it existed, and #119
//! is what made it load-bearing rather than tidy — deleting a topic has to take
//! the file, because an index with the entry taken out and the file left is a
//! topic the very next read adopts back.
//!
//! `logs/{room}.jsonl` from before this — the single flow — is carried in as
//! one topic the first time the index is built. It is moved, not copied and not
//! dropped (#115, decision 8), and the scan above is what gives it its entry.
//!
//! **A topic's posts are a SQLite file, one row per post (#687).** They were a
//! `.jsonl` file, one line per post, until then. The crate carries a topic's
//! `.jsonl` into its SQLite file the first time anything touches the topic, and
//! sets the `.jsonl` aside rather than deleting it; nothing writes JSON lines
//! any more. The single flow above is moved in as a `.jsonl` and carried in by
//! the same step.
//!
//! One row is one post, and it carries the six fields a post is:
//! `message_id` / `speaker` / `account` / `content` / `to` / `ts`. `account` is
//! present only when the speaker declared one, as `to` is only when there is an
//! addressee, and a line from before it existed reads as declaring none.
//!
//! `account` is among them because it is who spoke, the way `speaker` is (#193).
//! What the screen folds is a line said as an `mcp` account, and a line read back
//! has to fold the way it did live; the name cannot carry that, because a name is
//! edited and may collide. It is not an identity here any more than it is on the
//! seat (#59): nothing reading the log decides who is who by it.
//!
//! `hue` is not among them. It is a declaration the speaker made at the moment
//! of joining, and the seat that held it is gone by the time this file is read
//! back; what a later reader would draw is a colour nobody is declaring any
//! more. `own` is not among them either, and could not be: the type it comes
//! from says so itself — it is a property of whoever is looking, not of whoever
//! spoke (`room.rs`) — so a log that recorded it would be recording one
//! viewer's position as if it were part of the utterance.
//!
//! The room's name occupies a position in the path and is fixed at `main`:
//! several rooms are not implemented, and the path is shaped so that
//! implementing them adds a value here rather than a directory level (#48).
//!
//! No rotation and no ceiling, per topic or across them. A log that drops its
//! own oldest entries answers the question this exists for — what was actually
//! said — with silence at exactly the distance that makes the question worth
//! asking.

use parking_lot::Mutex;
use room_floor::Post;
use serde::Serialize;
use std::path::PathBuf;
use tauri::{AppHandle, Emitter, Manager};
use topic_index::TopicIndex;

/// The shapes and the store, from the crate that holds them.
///
/// Re-exported because they are what this module's commands hand back, and a
/// caller inside the app should not have to know which side of the tauri
/// boundary a topic's shape lives on.
pub use topic_index::{LoggedPost, Topic};

/// The room whose log this is, as it appears in the path.
///
/// One room, and this constant is the seam rather than the omission: what a
/// second room would need is another value here, not another shape of path.
const ROOM_NAME: &str = "main";

/// The event a failure on this surface reaches the screen on.
///
/// A post is never lost to a log failure — it is in the room before anything is
/// written, and the write cannot take it back out. What can be lost is the
/// record of it, and that is the thing this event exists to stop happening
/// quietly (#48).
const LOG_ERROR_EVENT: &str = "room-log-error";

/// The event the topic list reaches the screen on.
///
/// Emitted whenever the index changes under the screen rather than because of
/// it: a topic realised by its own first post, or a session id recorded by a
/// launch. What the screen did itself it already knows about, and is told again
/// here rather than being trusted to keep a second copy in step.
const TOPICS_EVENT: &str = "room-topics";

/// One acquisition for every read-modify-write of the index.
///
/// The index is a single small file read and rewritten whole. Two writers
/// interleaving would drop one of the two changes — a launch recording a
/// session id while a post realises the topic it landed in is the concrete
/// pair — and neither is a change anyone would notice losing until the topic
/// failed to resume.
static INDEX_LOCK: Mutex<()> = Mutex::new(());

/// A post plus server-derived delivery origin evidence.
///
/// A mapping rather than a `Serialize` on `Post`: `Post` carries `hue` as well,
/// and a derive would put it in the file. What is dropped here is dropped on
/// purpose, and this is where that is legible. A free function rather than an
/// inherent method, because the type it builds belongs to the `topic-index`
/// crate now — and this is the half that could not go with it, since `Post` is
/// the room's own shape.
///
/// `from_app` is kept, unlike `hue`: whether the app itself said it is who
/// said it, which stays true after the fact, and a line read back draws the
/// app's icon only if the file says so (#340).
fn logged(post: &Post, role: &str) -> LoggedPost {
    LoggedPost {
        role: Some(role.to_string()),
        message_id: post.message_id.clone(),
        speaker: post.speaker.clone(),
        full_name: post.full_name.clone(),
        account: post.account.clone(),
        from_app: post.from_app,
        content: post.content.clone(),
        to: post.to.clone(),
        ts: post.ts.clone(),
    }
}

/// The topic the room is in, before anything has been said in it.
///
/// Held by the room rather than written down. A launch opens a new topic
/// (#115, Master 判断5) and most of what an app run does is not speaking, so a
/// row written at launch would be a row for every time the app was opened.
#[derive(Debug, Clone, Serialize)]
pub struct TopicRef {
    pub topic_id: String,
    pub created_at: String,
}

impl TopicRef {
    pub fn new(created_at: String) -> Self {
        TopicRef {
            topic_id: uuid::Uuid::new_v4().to_string(),
            created_at,
        }
    }
}

/// Where this room's topics live.
pub(crate) fn room_dir(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("Failed to resolve app data dir: {e}"))?;
    Ok(dir.join("logs").join(ROOM_NAME))
}

/// Where one topic's stopped Codex seats keep their marks (#312, #403): beside
/// the topic's posts, so deleting the topic deletes them (`topic_index::delete`).
pub fn mailboxes_path(app: &AppHandle, topic_id: &str) -> Result<PathBuf, String> {
    Ok(topic_index::mailboxes_path(&room_dir(app)?, topic_id))
}

/// The single flow this log kept before topics existed.
fn legacy_path(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("Failed to resolve app data dir: {e}"))?;
    Ok(dir.join("logs").join(format!("{ROOM_NAME}.jsonl")))
}

/// A probe's file, `logs/<name>` beside the room's directory, opened to append
/// (`codex-activity-probe.log`, #329), or `None` when it cannot be. A file
/// because the app's stderr is not where Master can look: a release build has
/// none. A failure to resolve, open or write is dropped — the probe observes,
/// and a missing line is itself what it reports. A writer that appends many
/// lines (one seat's connection) holds it open and writes each line whole, in
/// one call, so lines from two seats do not interleave.
pub fn open_probe(app: &AppHandle, name: &str) -> Option<std::fs::File> {
    open_probe_with_write(app, name, false)
}

/// The activity probe also needs write access to truncate an oversized file.
pub fn open_activity_probe(app: &AppHandle, name: &str) -> Option<std::fs::File> {
    open_probe_with_write(app, name, true)
}

fn open_probe_with_write(app: &AppHandle, name: &str, write: bool) -> Option<std::fs::File> {
    let dir = app.path().app_data_dir().ok()?.join("logs");
    std::fs::create_dir_all(&dir).ok()?;
    std::fs::OpenOptions::new()
        .create(true)
        .append(!write)
        .write(write)
        .open(dir.join(name))
        .ok()
}

/// Carry the pre-topic single flow in as one topic.
///
/// Moved rather than copied. Two files holding one conversation is a second
/// ordering of it, and the one thing the room is the authority on is that there
/// is one (`room.rs`). Nothing is dropped: the posts are the file, and the file
/// is what moves (#115, decision 8). The entry it gets is the scan's, like any
/// other file in the directory.
///
/// It stays on this side of the boundary rather than going into the crate with
/// the rest of the store: what it reads is `logs/{room}.jsonl`, one level above
/// the room's own directory, and the crate is given that directory and nothing
/// around it.
///
/// Call under `INDEX_LOCK`.
fn migrate_legacy(app: &AppHandle) -> Result<(), String> {
    let legacy = legacy_path(app)?;
    if !legacy.is_file() {
        return Ok(());
    }
    let dir = room_dir(app)?;
    std::fs::create_dir_all(&dir).map_err(|e| format!("Failed to create the room log dir: {e}"))?;
    let destination = topic_index::legacy_topic_path(&dir, &uuid::Uuid::new_v4().to_string());
    if std::fs::rename(&legacy, &destination).is_ok() {
        return Ok(());
    }
    // `rename` fails across volumes, which is not a case this app's own app
    // data directory produces. The fallback's result is taken from the remove:
    // a copy that succeeded and a remove that failed is the one way this ends
    // with the conversation in two places.
    std::fs::copy(&legacy, &destination)
        .map_err(|e| format!("Failed to carry the existing log into a topic: {e}"))?;
    std::fs::remove_file(&legacy)
        .map_err(|e| format!("Failed to remove the log after carrying it into a topic: {e}"))
}

/// Read the index off disk and reconcile it with the directory.
///
/// The reconciliation is the crate's (`topic_index::read`); what is added here
/// is the legacy carry-in ahead of it, and writing back whatever the read
/// changed. A read that adopts is a read that has to be written down: the entry
/// it built is what the next reader would otherwise build again, and the
/// session ids recorded against it in between would land on an entry no file
/// agrees with.
///
/// Call under `INDEX_LOCK`.
fn read_index(app: &AppHandle) -> Result<TopicIndex, String> {
    migrate_legacy(app)?;

    let dir = room_dir(app)?;
    let (index, needs_write) = topic_index::read(&dir, &crate::room::now_iso())?;
    if needs_write {
        topic_index::write(&dir, &index)?;
    }
    Ok(index)
}

/// Call under `INDEX_LOCK`.
fn write_index(app: &AppHandle, index: &TopicIndex) -> Result<(), String> {
    topic_index::write(&room_dir(app)?, index)
}

/// Say on the screen that the log failed.
///
/// The room went on without it, so nothing here stops anything. What it stops is
/// the failure being invisible: a log that had quietly stopped recording would
/// still look like a log, and would read as nothing having been said (#48).
pub fn report(app: &AppHandle, message: String) {
    eprintln!("[room] {message}");
    let _ = app.emit(LOG_ERROR_EVENT, message);
}

/// Hand the screen the topic list as it now stands.
///
/// Reachable from `room.rs` as well as from here: deleting a topic changes this
/// list from a command that is not on this surface, and the screen is told
/// about the list from one place regardless of who changed it.
pub(crate) fn announce(app: &AppHandle) {
    let read = {
        let _guard = INDEX_LOCK.lock();
        read_index(app)
    };
    match read {
        Ok(index) => {
            let _ = app.emit(TOPICS_EVENT, index.topics);
        }
        Err(err) => report(app, err),
    }
}

/// Put one post at the end of a topic.
///
/// Called from inside the room's own critical section, which is what makes the
/// rows' order the floor's order. The alternative — appending once the lock is
/// dropped — leaves two speakers the floor has already ordered to reach the disk
/// in whichever order the scheduler hands them, and the room would then hold two
/// orderings of one conversation instead of one (`room.rs`).
///
/// Returns whether this was the first post of its topic, so the caller can
/// realise and name the topic once it is out of the lock. The index is a second
/// file read and rewritten whole, and it has no business happening with the room
/// stopped; nothing about a post waits on it.
///
/// Returns the failure rather than reporting it, for the same reason: the caller
/// is holding the room lock at this point, and emitting from under it would be
/// doing the screen's work with the room stopped; `room.rs` reports once it is
/// out.
///
/// The write is the crate's (`topic_index::append`): one row in one
/// transaction, so no post is half put down.
pub fn append(app: &AppHandle, topic_id: &str, post: &Post, role: &str) -> Result<bool, String> {
    topic_index::append(&room_dir(app)?, topic_id, &logged(post, role))
}

/// Give a topic its entry and its name, from the first thing said in it.
///
/// Out of the room's lock. Silent about a title when the topic already has one:
/// a title the person edited is theirs, and a first post arriving in a topic
/// renamed before anyone spoke would otherwise take it back.
pub fn realize_from_first_post(app: &AppHandle, topic: &TopicRef, content: &str) {
    let written = {
        let _guard = INDEX_LOCK.lock();
        match read_index(app) {
            Err(err) => {
                report(app, err);
                return;
            }
            Ok(mut index) => {
                let entry = index.realize(&topic.topic_id, &topic.created_at);
                if entry.title.is_empty() {
                    entry.title = topic_index::title_from(content);
                }
                match write_index(app, &index) {
                    Ok(()) => true,
                    Err(err) => {
                        report(app, err);
                        false
                    }
                }
            }
        }
    };
    if written {
        announce(app);
    }
}

/// One topic's posts, for a caller inside this process.
///
/// The pull the sidecar's read tool reaches (`room.rs`), and the same read the
/// screen makes. One function, so the two surfaces cannot disagree about what a
/// topic contains.
pub fn topic_posts(app: &AppHandle, topic_id: &str) -> Result<Vec<LoggedPost>, String> {
    let (posts, skipped) = topic_index::read_posts(&room_dir(app)?, topic_id)?;
    if skipped > 0 {
        report(app, format!("読めなかった記録が {skipped} 件あります"));
    }
    Ok(posts)
}

/// One topic as a seat's topic list names it (#729).
///
/// The id to read it by, the title, and how much has been said in it and when
/// last — enough to choose which one to read, and no post body: reading the
/// topic is what the pull is for. `post_count` is `None` when the topic's file
/// could not be read, which is a different answer from no posts.
///
/// `archived_at` is there only when the seat asked for archived topics too
/// (#775): then every topic carries its state, the stamp for an archived one
/// and null for a normal one. A list of normal topics alone has nothing to
/// tell apart, and carries no such field.
#[derive(Debug, Clone, Serialize)]
pub struct TopicListing {
    pub topic_id: String,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_post_at: Option<String>,
    pub post_count: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub archived_at: Option<Option<String>>,
}

/// Every topic in the index, oldest first as the index keeps them, with how
/// many posts each holds and the stamp of its last (#729).
///
/// Archived topics are left out unless `include_archived` (#775), and then
/// each topic says whether it is archived. Putting a topic away is what keeps
/// it out of the list a seat reads to find where the work is.
///
/// The index is read under its lock and the lock released before any topic's
/// file is opened, as the pull does. A topic whose file cannot be read is still
/// listed, with no count, and the failure goes where a failed read goes.
pub fn topic_listings(app: &AppHandle, include_archived: bool) -> Result<Vec<TopicListing>, String> {
    let topics = {
        let _guard = INDEX_LOCK.lock();
        read_index(app)?.topics
    };
    let dir = room_dir(app)?;
    Ok(topics
        .into_iter()
        .filter(|topic| include_archived || topic.archived_at.is_none())
        .map(|topic| {
            let (post_count, last_post_at) = match topic_index::summary(&dir, &topic.topic_id) {
                Ok((count, last)) => (Some(count), last),
                Err(err) => {
                    report(app, err);
                    (None, None)
                }
            };
            TopicListing {
                topic_id: topic.topic_id,
                title: topic.title,
                last_post_at,
                post_count,
                archived_at: include_archived.then_some(topic.archived_at),
            }
        })
        .collect())
}

/// When a topic was archived, or `None` for a normal topic or one the index
/// does not name (#775). What a pull asks, to say so at the top of its answer.
pub fn topic_archived_at(app: &AppHandle, topic_id: &str) -> Option<String> {
    let _guard = INDEX_LOCK.lock();
    read_index(app).ok()?.find(topic_id)?.archived_at.clone()
}

/// Archive a topic as of `at`, or put it back among the normal ones with `None`
/// (#775). Only the entry's mark changes (`topic_index::Topic::archived_at`).
///
/// Refused when the index does not name the topic, as a delete is: only a row
/// of the list carries the act, and every row is an entry.
///
/// The screen is told the list changed by the caller: archiving moves the
/// screen first (`room::room_archive_topic`).
pub fn set_archived(app: &AppHandle, topic_id: &str, at: Option<&str>) -> Result<(), String> {
    let _guard = INDEX_LOCK.lock();
    let mut index = read_index(app)?;
    let changed = match at {
        Some(at) => index.archive(topic_id, at),
        None => index.unarchive(topic_id),
    };
    match changed {
        None => Err(format!("トピック {topic_id} は見つかりません。")),
        Some(false) => Ok(()),
        Some(true) => write_index(app, &index),
    }
}

/// Whether anything has been said in a topic, without reading what.
///
/// What a launch asks to decide whether the session it is seating is being put
/// in front of posts it does not have (`session.rs`, #133). Not
/// [`topic_posts`]: the answer needed is whether, and reading the topic to get
/// it would charge every launch the length of the conversation.
///
/// A room directory that cannot be resolved is answered as no history. Nothing is reported on the error surface: this
/// is a question asked to word one sentence of the manners, and a failure to
/// answer it costs the session a sentence it can still reach the pull without.
pub fn topic_has_posts(app: &AppHandle, topic_id: &str) -> bool {
    room_dir(app)
        .map(|dir| topic_index::has_posts(&dir, topic_id))
        .unwrap_or(false)
}

/// The session `account_id` was in while `topic_id` was open, if one is on
/// record.
pub fn session_of(app: &AppHandle, topic_id: &str, account_id: &str) -> Option<String> {
    let _guard = INDEX_LOCK.lock();
    read_index(app)
        .ok()?
        .find(topic_id)?
        .sessions
        .get(account_id)
        .cloned()
}

/// Whether a topic has an entry in the index.
///
/// What selecting one from the list is checked against. A topic the room is
/// currently in but nothing has realised yet answers false here, and the room
/// answers for that one itself (`room.rs`).
pub fn topic_exists(app: &AppHandle, topic_id: &str) -> bool {
    let _guard = INDEX_LOCK.lock();
    read_index(app)
        .map(|index| index.find(topic_id).is_some())
        .unwrap_or(false)
}

/// Give a topic its entry because a session was started in it, with no id to
/// record.
///
/// What `record_session` does for a launch that hands the CLI an id, done for
/// one that does not. Before #141 such a launch left the topic unrealised, which
/// cost nothing while leaving the topic also left the session: every session
/// followed the screen. A session now stays in the topic it was started in
/// while the screen opens another (decision 2), and a topic missing from the
/// list is then a running session nothing on the screen can get back to — no
/// row to open it from, and no mark saying it is running (decision 5).
///
/// Starting a session is the deliberate act the index already admits, so this
/// is not a new kind of write: it is the same one without the id.
pub fn realize_topic(app: &AppHandle, topic: &TopicRef) -> Result<(), String> {
    let written = {
        let _guard = INDEX_LOCK.lock();
        let mut index = read_index(app)?;
        if index.find(&topic.topic_id).is_some() {
            false
        } else {
            index.realize(&topic.topic_id, &topic.created_at);
            write_index(app, &index)?;
            true
        }
    };
    if written {
        announce(app);
    }
    Ok(())
}

/// Record which session an account was launched into a topic under.
///
/// Written at launch rather than at exit, because the id is decided before the
/// CLI starts and a session that ends badly is exactly the one worth being able
/// to resume. It realises the topic: starting a session in a topic is a
/// deliberate act, and the id has to outlive the run to be worth anything.
pub fn record_session(
    app: &AppHandle,
    topic: &TopicRef,
    account_id: &str,
    session_id: &str,
) -> Result<(), String> {
    {
        let _guard = INDEX_LOCK.lock();
        let mut index = read_index(app)?;
        index
            .realize(&topic.topic_id, &topic.created_at)
            .sessions
            .insert(account_id.to_string(), session_id.to_string());
        write_index(app, &index)?;
    }
    announce(app);
    Ok(())
}

/// Take a session id off a topic, because there is no conversation behind it.
///
/// The undo of [`record_session`], and it exists because that record is written
/// one step too early to be sure of itself. The id is written when the spawn
/// returns, which says a process started and does not say a conversation was
/// made — a CLI that stops at a confirm prompt and is closed there leaves an id
/// the next resume fails on, and every resume after it (#127). Nothing falls
/// back on its own, so the pair (account, topic) stays broken until the record
/// goes.
///
/// Two callers reach it, from either side of the launch. The next launch is the
/// first: it looks for the conversation before choosing the resume line, and
/// drops the record where it finds nothing (`session::resolve_launch`, #131).
/// The screen is the second, and is what remains for a conversation that is on
/// disk and refused anyway — the resume ran and the room never saw the session
/// (#127). The first covers nearly everything the second used to, and the
/// second is kept rather than folded in, because what it observes is the CLI's
/// answer and not the file system's (#131, decision 4).
///
/// The id is named, so this undoes the record it was told about and not a later
/// one; the match is the crate's (`TopicIndex::forget_session`). Answering
/// false is a normal outcome and not a failure — see there.
///
/// The topic's entry stays, and so do its posts. What is dropped is the way
/// back into one session, which is the one thing here that was never true.
pub fn forget_session(
    app: &AppHandle,
    topic_id: &str,
    account_id: &str,
    session_id: &str,
) -> Result<bool, String> {
    let forgotten = {
        let _guard = INDEX_LOCK.lock();
        let mut index = read_index(app)?;
        let forgotten = index.forget_session(topic_id, account_id, session_id);
        // Written only when something changed. A read that adopted a file has
        // already been written back by `read_index`, so there is nothing else
        // here waiting on this write.
        if forgotten {
            write_index(app, &index)?;
        }
        forgotten
    };
    if forgotten {
        announce(app);
    }
    Ok(forgotten)
}

/// Delete one topic: its posts, and the entry that annotated them.
///
/// The store half of the delete. What surrounds it — stopping the sessions that
/// were running in the topic, and moving the room off it when it is the one the
/// room is in — is `room::room_delete_topic`, because neither of those is the
/// log's to do.
///
/// Both halves go, and the file goes first (`topic_index::delete`). The entry
/// is an annotation of the file, so an index with the entry taken out and the
/// file still there is a topic the very next read adopts back under a rebuilt
/// entry — a delete that quietly undoes itself, reporting nothing while it does
/// (#119, decision 1).
///
/// Refused when the index does not name the topic. Nothing the screen can press
/// reaches that: the current topic before anything has realised it is drawn from
/// the room rather than from the list, and it carries no delete (#119, decision
/// 5). What the refusal covers is the same thing `room_select_topic`'s does — a
/// caller naming a topic this room does not have — and it says so the same way.
///
/// The screen is told the list changed by the caller, once the room has been put
/// somewhere the deleted topic is not.
pub fn delete_topic(app: &AppHandle, topic_id: &str) -> Result<(), String> {
    let _guard = INDEX_LOCK.lock();
    let dir = room_dir(app)?;
    let mut index = read_index(app)?;
    if index.find(topic_id).is_none() {
        return Err(format!("トピック {topic_id} は見つかりません。"));
    }
    topic_index::delete(&dir, &mut index, topic_id)?;
    write_index(app, &index)
}

// ── Commands ─────────────────────────────────────────────────────────────────

/// The topics, oldest first.
///
/// The topic the room is currently in is in this list only once something has
/// realised it. The screen holds its own current topic and draws it whether or
/// not the list names it (`room_current_topic`).
#[tauri::command]
pub fn room_topics(app: AppHandle) -> Result<Vec<Topic>, String> {
    let _guard = INDEX_LOCK.lock();
    Ok(read_index(&app)?.topics)
}

/// Put an archived topic back among the normal ones (#775).
///
/// The one way out of the archive: 元に戻す on its row. A post arriving in an
/// archived topic does not do it.
#[tauri::command]
pub fn room_unarchive_topic(app: AppHandle, topic_id: String) -> Result<(), String> {
    set_archived(&app, &topic_id, None)?;
    announce(&app);
    Ok(())
}

/// One topic's posts, oldest first.
///
/// For the screen. The topic is named rather than assumed, because the screen
/// reads a topic that is not the current one every time the list is used: that
/// is what selecting one is.
#[tauri::command]
pub fn room_topic_log(app: AppHandle, topic_id: String) -> Result<Vec<LoggedPost>, String> {
    topic_posts(&app, &topic_id)
}

/// How many of a topic's found posts the screen is handed; the rest are a
/// number (#783).
const FOUND_POSTS: usize = 3;

/// One topic a search found something in (#783). Named by its id alone: the
/// screen has the list, and draws the name and the archived mark from it.
#[derive(Debug, Clone, Serialize)]
pub struct FoundTopic {
    pub topic_id: String,
    pub count: usize,
    pub posts: Vec<topic_index::FoundPost>,
}

/// One topic a search could not read, and why (#783).
#[derive(Debug, Clone, Serialize)]
pub struct UnreadTopic {
    pub topic_id: String,
    pub reason: String,
}

/// What a search found, oldest topic first as the index keeps them (#783).
#[derive(Debug, Clone, Default, Serialize)]
pub struct TopicSearch {
    pub found: Vec<FoundTopic>,
    pub unread: Vec<UnreadTopic>,
}

/// What one topic of the index gave a search: how many posts, and the newest
/// of them, or why its file could not be read.
type TopicFinds = (Topic, Result<(usize, Vec<topic_index::FoundPost>), String>);

/// Look for a phrase in every topic of the index, archived ones included
/// (#783), or in the topic `only` names (#785). At most `limit` posts a topic.
/// The one search behind the screen's and the seats'.
///
/// The index is read under its lock and the lock released before any topic's
/// file is opened, as in [`topic_listings`]. A topic whose file cannot be read
/// is answered as unread beside what the others gave.
fn search_index(app: &AppHandle, phrase: &str, only: Option<&str>, limit: usize) -> Result<Vec<TopicFinds>, String> {
    let topics = {
        let _guard = INDEX_LOCK.lock();
        read_index(app)?.topics
    };
    let dir = room_dir(app)?;
    Ok(topics
        .into_iter()
        .filter(|topic| only.is_none_or(|id| id == topic.topic_id))
        .map(|topic| {
            let found = topic_index::search(&dir, &topic.topic_id, phrase, limit);
            (topic, found)
        })
        .collect())
}

/// The screen's reading of a search (#783).
fn search_topics(app: &AppHandle, phrase: &str) -> Result<TopicSearch, String> {
    let mut answer = TopicSearch::default();
    for (topic, found) in search_index(app, phrase, None, FOUND_POSTS)? {
        let topic_id = topic.topic_id;
        match found {
            Ok((0, _)) => {}
            Ok((count, posts)) => answer.found.push(FoundTopic { topic_id, count, posts }),
            Err(reason) => answer.unread.push(UnreadTopic { topic_id, reason }),
        }
    }
    Ok(answer)
}

/// The most topics one seat's search answers with, of those found or of those
/// unread (#785). With [`FOUND_POSTS`] each, that is [`SEAT_FOUND_POSTS`].
const SEAT_FOUND_TOPICS: usize = 10;

/// How many posts a seat's search answers with when it names one topic (#785).
const SEAT_FOUND_POSTS: usize = 30;

/// The longest phrase a seat may search for, in characters (#785). SQLite
/// refuses a pattern of a great length file by file, which would read as every
/// topic being unreadable.
const SEAT_PHRASE_CHARS: usize = 200;

/// One topic a seat's search found something in (#785). It carries what the
/// screen's [`FoundTopic`] leaves to its list: a seat has no list beside it.
#[derive(Debug, Clone, Serialize)]
pub struct SeatFoundTopic {
    pub topic_id: String,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub archived_at: Option<String>,
    pub count: usize,
    pub posts: Vec<topic_index::FoundPost>,
}

/// What a seat's search found (#785), the newest topic first as its topic list
/// is read. What did not fit is a number, never left unsaid.
#[derive(Debug, Clone, Default, Serialize)]
pub struct SeatSearch {
    pub found: Vec<SeatFoundTopic>,
    /// The topics with a hit that are not in `found`, and the posts in them.
    pub more_topics: usize,
    pub more_posts: usize,
    pub unread: Vec<UnreadTopic>,
    pub more_unread: usize,
}

/// A seat's search over the topics, or in the one `only` names (#785). Reads
/// files, so not for a thread something else is waiting on.
pub fn seat_search(app: &AppHandle, phrase: &str, only: Option<&str>) -> Result<SeatSearch, String> {
    let phrase = phrase.trim();
    if phrase.is_empty() {
        return Err("a phrase to search for is required".into());
    }
    if phrase.chars().count() > SEAT_PHRASE_CHARS {
        return Err(format!("the phrase is longer than {SEAT_PHRASE_CHARS} characters"));
    }
    let limit = if only.is_some() { SEAT_FOUND_POSTS } else { FOUND_POSTS };
    let mut answer = SeatSearch::default();
    for (topic, found) in search_index(app, phrase, only, limit)?.into_iter().rev() {
        match found {
            Ok((0, _)) => {}
            Ok((count, posts)) if answer.found.len() < SEAT_FOUND_TOPICS => answer.found.push(SeatFoundTopic {
                topic_id: topic.topic_id,
                title: topic.title,
                archived_at: topic.archived_at,
                count,
                posts,
            }),
            Ok((count, _)) => {
                answer.more_topics += 1;
                answer.more_posts += count;
            }
            Err(reason) if answer.unread.len() < SEAT_FOUND_TOPICS => {
                answer.unread.push(UnreadTopic { topic_id: topic.topic_id, reason });
            }
            Err(_) => answer.more_unread += 1,
        }
    }
    Ok(answer)
}

/// The screen's search over the topics (#783). Off the main thread: it opens
/// every topic's file, and the window has to keep answering meanwhile.
#[tauri::command]
pub async fn room_search_topics(app: AppHandle, phrase: String) -> Result<TopicSearch, String> {
    tauri::async_runtime::spawn_blocking(move || search_topics(&app, &phrase))
        .await
        .map_err(|e| format!("Failed to search the topics: {e}"))?
}

/// Drop a session id a resume could not go back into.
///
/// The screen's door to [`forget_session`], and the screen is the caller
/// because the screen is what can tell that this happened. The two halves of
/// the judgment are a launch that went in on the resume line — the seat carries
/// that — and a session that ended without the room ever having seen it, which
/// is the roster, read on the same side that already draws 起動中 from it. The
/// CLI's own words are not read for it, and neither is its exit code: the
/// condition this app can observe is that nobody arrived (#127).
///
/// Answers whether a record was actually dropped, so the screen says only what
/// happened. It does not relaunch: the record is off, the next press starts a
/// normal session, and whether to press is the person's (#127, AI 判断2).
#[tauri::command]
pub fn room_forget_session(
    app: AppHandle,
    topic_id: String,
    account_id: String,
    session_id: String,
) -> Result<bool, String> {
    forget_session(&app, &topic_id, &account_id, &session_id)
}

/// Rename a topic.
///
/// The generated title is a starting point in an editable field, which is the
/// same thing an account's name is (#115, decision 9). Blank is refused rather
/// than stored: an empty title is the state a topic has before anything is said
/// in it, and a topic deliberately cleared would read as one nobody has spoken
/// in.
///
/// Realising is deliberate here too — naming a topic before speaking in it is
/// the person deciding it exists.
#[tauri::command]
pub fn room_rename_topic(
    app: AppHandle,
    state: tauri::State<crate::room::RoomState>,
    topic_id: String,
    title: String,
) -> Result<(), String> {
    let title = title.trim().to_string();
    if title.is_empty() {
        return Err("トピック名を入力してください。".to_string());
    }
    {
        let _guard = INDEX_LOCK.lock();
        let mut index = read_index(&app)?;
        match index.find_mut(&topic_id) {
            Some(topic) => topic.title = title,
            // A topic this run holds a room for and nothing has realised yet
            // (#141: any of them, not only the one on the screen).
            None => {
                let Some(held) = state.topic_of(&topic_id) else {
                    return Err(format!("トピック {topic_id} は見つかりません。"));
                };
                index.realize(&held.topic_id, &held.created_at).title = title;
            }
        }
        write_index(&app, &index)?;
    }
    announce(&app);
    Ok(())
}

// ── Attachments (#223) ───────────────────────────────────────────────────────
//
// What is attached to a post is saved under the topic and the post carries its
// path in the text: a post reaches a session as text typed into its terminal
// (`terminal_input`), and a file's contents cannot be typed. The path is
// something a CLI can open.
//
// Saved when the post is sent, not when the chip appears: a chip taken off
// again leaves nothing behind. The screen calls one of the two doors below for
// each chip and then posts, so the file is in place before any session reads
// the path.
//
// Under the index lock, so a save and a delete of the same topic are ordered:
// a save that ran after the delete had taken the folder would put a folder
// back under a topic that is gone.

/// Save what a person dropped onto the composer: a file by its path.
///
/// Copied rather than pointed at (`topic_index::save_attachment`). Off the
/// main thread, because what is dropped can be large and the copy is the whole
/// of the work.
#[tauri::command]
pub async fn room_attach_path(
    app: AppHandle,
    topic_id: String,
    path: String,
) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let source = std::path::Path::new(&path);
        let name = source
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        // A folder opens without error on some platforms and copies as
        // nothing; it is said here rather than saved as an empty file.
        if std::fs::metadata(source).map(|meta| meta.is_dir()).unwrap_or(false) {
            return Err(format!("{name} はフォルダです。添付できるのはファイルだけです。"));
        }
        let mut file = std::fs::File::open(source)
            .map_err(|e| format!("{name} を開けませんでした: {e}"))?;
        let dir = room_dir(&app)?;
        let _guard = INDEX_LOCK.lock();
        let saved = topic_index::save_attachment(&dir, &topic_id, &name, &mut file)?;
        Ok(saved.to_string_lossy().into_owned())
    })
    .await
    .map_err(|e| format!("Failed to save the attachment: {e}"))?
}

/// Save what the webview holds as bytes: a file picked with the button, or an
/// image pasted with Ctrl+V. Neither has a path the webview can see.
///
/// The bytes are the request's raw body rather than a JSON array of numbers,
/// which would be several times the size of the file on the way across. The
/// topic and the name ride in headers: `Pullcept-Topic`, and `Pullcept-Name`
/// as a JSON string with everything outside ASCII escaped, because a header
/// carries ASCII and a name is Japanese as often as not.
#[tauri::command]
pub async fn room_attach_bytes(
    app: AppHandle,
    request: tauri::ipc::Request<'_>,
) -> Result<String, String> {
    let header = |key: &str| {
        request
            .headers()
            .get(key)
            .and_then(|value| value.to_str().ok())
            .map(str::to_string)
    };
    let topic_id = header("pullcept-topic").ok_or("添付の宛先のトピックが届きませんでした。")?;
    let name: String = header("pullcept-name")
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default();
    let tauri::ipc::InvokeBody::Raw(bytes) = request.body() else {
        return Err(format!("{name} の中身が届きませんでした。"));
    };
    let bytes = bytes.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let dir = room_dir(&app)?;
        let _guard = INDEX_LOCK.lock();
        let saved =
            topic_index::save_attachment(&dir, &topic_id, &name, &mut bytes.as_slice())?;
        Ok(saved.to_string_lossy().into_owned())
    })
    .await
    .map_err(|e| format!("Failed to save the attachment: {e}"))?
}

/// Where this room's attachments are saved, spelled the way the paths the
/// posts carry begin (#318). The screen reads a post's `添付:` block as
/// attachments only when every path in it starts here; any other path is left
/// as the text it is. That is a reading of the text, not the guard: what the
/// screen may load is decided by `room_attachment`.
#[tauri::command]
pub fn room_attachments_dir(app: AppHandle) -> Result<String, String> {
    Ok(room_dir(&app)?
        .join(topic_index::ATTACHMENTS_DIR)
        .to_string_lossy()
        .into_owned())
}

/// The bytes of one attachment a post names, for the screen to draw (#318).
///
/// The only door through which the screen reads a file a post names, and it
/// opens onto the room's attachments folder alone: the path is resolved here,
/// links and `..` followed, and refused unless it lands on a file inside
/// `logs/main/attachments/` (`topic_index::resolve_attachment`). A post is
/// written by anyone in the room, so a path in it is not taken at its word.
/// A command rather than the asset protocol, so the check is this code,
/// covered by the crate's tests, and no scope of the protocol's has to be
/// trusted to follow a junction.
///
/// Raw bytes, as `account_avatar` answers. Off the main thread: a picture can
/// be large. A refusal is not said on screen; the screen shows the file's
/// chip instead of the picture.
#[tauri::command]
pub async fn room_attachment(
    app: AppHandle,
    path: String,
) -> Result<tauri::ipc::Response, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let dir = room_dir(&app)?;
        let bytes = topic_index::read_attachment(&dir, std::path::Path::new(&path))?;
        Ok(tauri::ipc::Response::new(bytes))
    })
    .await
    .map_err(|e| format!("Failed to read the attachment: {e}"))?
}

#[cfg(all(test, windows))]
mod requirements_tests {
    use super::*;
    use crate::codex_requirement_tests::TestApp;

    /// topics R-16 (#783): every topic of the index is searched, archived ones
    /// too; one that cannot be read is named beside what the others gave, and
    /// a deleted one is in neither.
    #[test]
    fn a_search_covers_archived_topics_and_names_the_ones_it_could_not_read() {
        let app = TestApp::new();
        let app = app.handle();
        let dir = room_dir(app).unwrap();
        let post = |content: &str| -> LoggedPost {
            serde_json::from_value(serde_json::json!({
                "message_id": uuid::Uuid::new_v4().to_string(), "speaker": "Lin",
                "content": content, "ts": "2026-12-25T10:00:00+09:00",
            }))
            .unwrap()
        };
        for (topic, posts) in [("kept", 5), ("shelved", 1), ("gone", 1)] {
            for _ in 0..posts {
                topic_index::append(&dir, topic, &post("過去の話を探す")).unwrap();
            }
        }
        topic_index::append(&dir, "other", &post("別の話")).unwrap();
        std::fs::write(topic_index::topic_path(&dir, "broken"), "not a database".repeat(200)).unwrap();
        set_archived(app, "shelved", Some("2026-12-25T11:00:00+09:00")).unwrap();
        delete_topic(app, "gone").unwrap();

        let answer = search_topics(app, "話を探").unwrap();
        let mut found: Vec<_> = answer.found.iter().map(|one| (one.topic_id.as_str(), one.count, one.posts.len())).collect();
        found.sort();
        assert_eq!(found, [("kept", 5, FOUND_POSTS), ("shelved", 1, 1)]);
        let unread: Vec<_> = answer.unread.iter().map(|one| one.topic_id.as_str()).collect();
        assert_eq!(unread, ["broken"]);
        assert!(!answer.unread[0].reason.is_empty());

        // topics R-17 (#785): a seat's search is the same one, with what a
        // seat has no list to read from, and may be kept to one topic.
        let seat = seat_search(app, " 話を探 ", None).unwrap();
        let mut found: Vec<_> = seat.found.iter()
            .map(|one| (one.topic_id.as_str(), one.count, one.posts.len(), one.archived_at.is_some())).collect();
        found.sort();
        assert_eq!(found, [("kept", 5, FOUND_POSTS, false), ("shelved", 1, 1, true)]);
        assert_eq!(seat.unread.iter().map(|one| one.topic_id.as_str()).collect::<Vec<_>>(), ["broken"]);
        let one = seat_search(app, "話を探", Some("kept")).unwrap();
        assert_eq!((one.found.len(), one.found[0].posts.len(), one.unread.len()), (1, 5, 0));
        assert!(seat_search(app, "無い語", Some("kept")).unwrap().found.is_empty());
        assert!(seat_search(app, "  ", None).is_err());
        assert!(seat_search(app, &"長".repeat(SEAT_PHRASE_CHARS + 1), None).is_err());
    }

    /// topics R-17 (#785): a seat is answered with so many topics and so many
    /// posts at most, and told how many are left.
    #[test]
    fn a_seats_search_is_bounded_and_counts_what_is_left() {
        let app = TestApp::new();
        let app = app.handle();
        let dir = room_dir(app).unwrap();
        let post = |content: &str| -> LoggedPost {
            serde_json::from_value(serde_json::json!({
                "message_id": uuid::Uuid::new_v4().to_string(), "speaker": "Lin",
                "content": content, "ts": "2026-12-25T10:00:00+09:00",
            }))
            .unwrap()
        };
        for topic in 0..SEAT_FOUND_TOPICS + 2 {
            for _ in 0..2 {
                topic_index::append(&dir, &format!("t{topic}"), &post("よくある語")).unwrap();
            }
        }
        for _ in 0..SEAT_FOUND_POSTS + 5 {
            topic_index::append(&dir, "long", &post("一か所の語")).unwrap();
        }
        let all = seat_search(app, "よくある語", None).unwrap();
        assert_eq!((all.found.len(), all.more_topics, all.more_posts), (SEAT_FOUND_TOPICS, 2, 4));
        let one = seat_search(app, "一か所", Some("long")).unwrap();
        assert_eq!((one.found[0].count, one.found[0].posts.len()), (SEAT_FOUND_POSTS + 5, SEAT_FOUND_POSTS));
    }

    /// room-log R-10 (#673): the single log kept before topics is moved, not
    /// copied, into the room's directory on the next read of the index, and is
    /// one topic there with every line it had.
    #[test]
    fn the_log_from_before_topics_becomes_one_topic_with_every_line() {
        let app = TestApp::new();
        let app = app.handle();
        let legacy = legacy_path(app).unwrap();
        std::fs::create_dir_all(legacy.parent().unwrap()).unwrap();
        let lines = [
            r#"{"message_id":"old-1","speaker":"Master","content":"最初","ts":"2026-01-01T00:00:00+09:00"}"#,
            r#"{"message_id":"old-2","speaker":"Lin","content":"次","ts":"2026-01-01T00:01:00+09:00","to":"Master"}"#,
        ];
        std::fs::write(&legacy, format!("{}\n", lines.join("\n"))).unwrap();

        let topics = room_topics(app.clone()).unwrap();
        assert!(!legacy.exists(), "moved, not copied");
        assert_eq!(topics.len(), 1);
        let posts = topic_posts(app, &topics[0].topic_id).unwrap();
        let ids: Vec<_> = posts.iter().map(|post| post.message_id.as_str()).collect();
        assert_eq!(ids, ["old-1", "old-2"]);
        assert_eq!(posts[1].to, ["Master"]);

        // Read again, it is still one topic.
        assert_eq!(room_topics(app.clone()).unwrap().len(), 1);
    }
}
