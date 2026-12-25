//! The topics of one room: a directory of topic files, and the index that
//! annotates it.
//!
//! ```text
//! {dir}/index.json      one entry per topic: name, when it was made,
//!                       and the session each account was in
//! {dir}/{topic}.sqlite  one topic's posts, one row each, appended to (#687)
//! {dir}/attachments/{topic}/{name}
//!                       the files attached to its posts (#223)
//! {dir}/jsonl-archive/{topic}.jsonl
//!                       a topic's posts as they were kept before #687,
//!                       set aside once they are in its SQLite file
//! ```
//!
//! **The directory is what exists; the index annotates it.** A topic's posts
//! are the file, and [`read`] adopts any topic file it finds without an entry.
//! That is what makes lazy creation safe — a launch mints a topic and writes
//! nothing, so a run where nothing was said leaves no row in the list, and a
//! crash between the post reaching the file and the entry reaching the index
//! closes because the file alone is enough to rebuild the entry (#115).
//!
//! It is also what fixes the shape of a delete. The entry is an annotation, so
//! removing it removes an annotation: the file is still there, and the next
//! read adopts it back under a rebuilt entry. A topic is deleted by deleting
//! the file, and the entry goes with it (#119, decision 1). [`delete`] does
//! both in that order, and the test that matters here is the one that runs the
//! other order and watches the topic come back.
//!
//! **A topic's posts were a `.jsonl` file before #687, and are carried into
//! its SQLite file the first time anything touches the topic.** Every door
//! to a topic's posts — the append, the reads, the scan in [`read`] — imports
//! first, so no row is ever written ahead of the rows it came after. The
//! `.jsonl` is then moved under [`LEGACY_ARCHIVE_DIR`], not deleted: moved,
//! not dropped (#115). Nothing is written to it again.
//!
//! Everything in this crate takes the room's directory as an argument. The path
//! to it is resolved by the app (`src-tauri/src/room_log.rs`), which is also
//! where the lock over read-modify-write of the index lives, and where the
//! screen is told the list has changed. What is here is the part that had to be
//! reachable by `cargo test`: `src-tauri` is compiled but not tested, for the
//! reason docs/5-development.md gives under テストの配置.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
pub mod work_status;

/// The index, as it is named inside the room's directory.
pub const INDEX_FILE: &str = "index.json";

/// The extension a topic's posts are kept under: one SQLite file per topic
/// (#687).
pub const TOPIC_EXTENSION: &str = "sqlite";

/// The extension a topic's posts were kept under before #687, one JSON line
/// per post. Read once, to carry the posts into the topic's SQLite file.
pub const LEGACY_EXTENSION: &str = "jsonl";

/// The directory, inside the room's, that a topic's `.jsonl` is moved to once
/// its posts are in the SQLite file (#687). One level down for the reason the
/// attachments are: the scan in [`read`] imports what it finds next to the
/// index, and a file set aside is not to be imported again.
pub const LEGACY_ARCHIVE_DIR: &str = "jsonl-archive";

/// The files SQLite keeps beside a database while it is open: the write-ahead
/// log, its index, and the rollback journal. They are the topic's as much as
/// the database is, and go with it on a delete.
const SQLITE_SIDE_SUFFIXES: [&str; 3] = ["-wal", "-shm", "-journal"];

/// The `meta` key whose presence says the topic's `.jsonl` has been carried
/// in. Its value is how many of that file's lines did not parse.
const IMPORTED_KEY: &str = "jsonl_skipped_lines";

/// One acquisition for carrying a `.jsonl` in and for deleting a topic's files.
///
/// The import is a read of one file and a write of another, and two of them
/// at once — the room appending while the screen reads, on a topic whose
/// `.jsonl` is still there — would put the posts in twice. A delete taken in
/// the middle of one would leave the half the import had not reached yet.
/// Only taken when a `.jsonl` is there, or on a delete, so an append to a
/// topic already carried in never waits on it.
static STORE_LOCK: Mutex<()> = Mutex::new(());

fn store_lock() -> std::sync::MutexGuard<'static, ()> {
    STORE_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// The directory, inside the room's, that the topics' attachments are kept
/// under: one directory per topic below it (#223).
///
/// Not a topic file's sibling of the same stem: the scan in [`read`] adopts
/// what it finds next to the index, and keeping every attachment one level
/// further down keeps that scan reading `.jsonl` files and nothing else.
pub const ATTACHMENTS_DIR: &str = "attachments";

/// The directory, inside the room's, that the stopped Codex seats' marks
/// are kept under: one file per topic below it (#312, #403). One level down for the
/// reason the attachments are.
pub const MAILBOXES_DIR: &str = "mailboxes";

/// How long an attachment's name may be, in characters.
///
/// The path the name ends is typed into a session as text and read back by a
/// CLI that may still be bound by the 260-character path of Windows. The app
/// data directory, `logs/main/attachments/` and a topic's UUID take about 170
/// of those already.
const ATTACHMENT_NAME_CHARS: usize = 80;

/// The extension kept whole when a name is cut to [`ATTACHMENT_NAME_CHARS`].
/// Longer than this and it is not an extension anyone reads a file type from.
const ATTACHMENT_EXTENSION_CHARS: usize = 16;

/// How many numbered names are tried before an attachment is refused.
const ATTACHMENT_TRIES: u32 = 10_000;

/// How long an auto-generated title is allowed to be, in characters.
///
/// Characters rather than bytes: the titles are Japanese more often than not,
/// and a byte cut would land inside one.
const TITLE_CHARS: usize = 40;

/// One post, as the log holds it.
///
/// The post fields and optional delivery-time role going in and coming out.
/// `hue` and `own` are not among
/// them, and why each is absent — and why `account` is not — is written down
/// where the mapping from a post is made (`src-tauri/src/room_log.rs`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoggedPost {
    /// Delivery-time server origin label; absent in legacy logs, never inferred.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    pub message_id: String,
    pub speaker: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub full_name: Option<String>,
    /// The account the speaker declared, or absent when they declared none.
    /// Omitted rather than written as null, as `to` is; a line written before
    /// this field existed reads as declaring none (#193).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account: Option<String>,
    /// True when the app itself said it (#340). Written only when true, as
    /// `account` is written only when present; a line without it, and every
    /// line written before it existed, reads as not the app's.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub from_app: bool,
    pub content: String,
    /// The names this was addressed to, or empty when it was said to the room.
    /// Written as a list, and omitted rather than written empty or as null, so
    /// the two states are the field's presence (#204).
    ///
    /// A line written while a post could have only one addressee carries it as
    /// a bare string, and reads back as a list of that one name. The file is
    /// not rewritten to the new shape: a log is what was written, and the read
    /// is what widens.
    #[serde(
        default,
        skip_serializing_if = "Vec::is_empty",
        deserialize_with = "one_or_many"
    )]
    pub to: Vec<String>,
    pub ts: String,
}

/// `to` as a line holds it: a list, or the single name a line written before
/// #204 carries, or null.
fn one_or_many<'de, D>(deserializer: D) -> Result<Vec<String>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Written {
        One(String),
        Many(Vec<String>),
    }
    Ok(match Option::<Written>::deserialize(deserializer)? {
        None => Vec::new(),
        Some(Written::One(name)) => vec![name],
        Some(Written::Many(names)) => names,
    })
}

/// One topic, as the index holds it.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Topic {
    /// Opaque, minted once, and the file name of this topic's posts. Never a
    /// title: a title is edited, and a file whose name moved with it would
    /// leave the posts behind.
    pub topic_id: String,
    /// What the list shows. Generated from the opening of the first post said
    /// in it and editable afterwards (#115, decision 9). Empty until that first
    /// post lands, which is a state the screen draws rather than a value
    /// missing.
    pub title: String,
    /// When it was made, RFC 3339. The room's clock, or the first post's own
    /// stamp for a topic adopted from a file.
    pub created_at: String,
    /// The session each account was in while this topic was open, keyed by
    /// account id.
    ///
    /// This is what makes a topic a vessel rather than a transcript: reopening
    /// it hands these back to the launch, and the participant returns carrying
    /// its own context instead of being read a summary of it (#115, decisions 3
    /// and 4). Deleting a topic throws them away with it — the conversation and
    /// the way back to whoever was in it are one thing, and #119 decision 1 is
    /// the decision to treat them as one.
    #[serde(default)]
    pub sessions: BTreeMap<String, String>,
    /// When the topic was archived, RFC 3339, or absent while it is a normal
    /// topic (#775).
    ///
    /// A mark on the entry and nothing more: the posts, the attachments and
    /// the way back into each session stay where they are, because a seat's
    /// resume, a `topic_id` handed to a session and a read of the room's
    /// history all reach the topic by where it is. Omitted rather than written
    /// as null, as a post's `account` is; an entry written before this field
    /// existed reads as not archived.
    ///
    /// Set and cleared by hand only ([`TopicIndex::archive`],
    /// [`TopicIndex::unarchive`]). Nothing said in the topic clears it: a late
    /// reply arriving just after the topic was put away is not the person
    /// taking it back out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub archived_at: Option<String>,
}

/// The topics, as the file holds them.
///
/// Oldest first, by `created_at`. The screen reverses it — a list is read
/// newest first — and the file keeps the order the conversation happened in.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TopicIndex {
    #[serde(default)]
    pub topics: Vec<Topic>,
}

impl TopicIndex {
    pub fn find(&self, topic_id: &str) -> Option<&Topic> {
        self.topics.iter().find(|one| one.topic_id == topic_id)
    }

    pub fn find_mut(&mut self, topic_id: &str) -> Option<&mut Topic> {
        self.topics.iter_mut().find(|one| one.topic_id == topic_id)
    }

    /// Make sure `topic_id` has an entry, and hand back a mutable hold on it.
    ///
    /// The one place a topic reaches the index. Every caller is a deliberate act
    /// that has to survive the app closing — the first post, a session id, a
    /// rename — and none of them is "the app was opened".
    pub fn realize(&mut self, topic_id: &str, created_at: &str) -> &mut Topic {
        if self.find(topic_id).is_none() {
            self.topics.push(Topic {
                topic_id: topic_id.to_string(),
                title: String::new(),
                created_at: created_at.to_string(),
                sessions: BTreeMap::new(),
                archived_at: None,
            });
        }
        self.find_mut(topic_id).expect("just inserted when absent")
    }

    /// Mark one topic archived as of `at` (#775). `None` when the index does not
    /// name the topic; otherwise whether anything changed.
    ///
    /// A topic already archived keeps the stamp it has: archiving it again is
    /// the same state, not a later one. Only the entry changes — see
    /// [`Topic::archived_at`].
    pub fn archive(&mut self, topic_id: &str, at: &str) -> Option<bool> {
        let topic = self.find_mut(topic_id)?;
        if topic.archived_at.is_some() {
            return Some(false);
        }
        topic.archived_at = Some(at.to_string());
        Some(true)
    }

    /// Put one archived topic back among the normal ones (#775). `None` when the
    /// index does not name the topic; otherwise whether anything changed.
    pub fn unarchive(&mut self, topic_id: &str) -> Option<bool> {
        Some(self.find_mut(topic_id)?.archived_at.take().is_some())
    }

    /// Take one account's session id off a topic, when the topic still holds
    /// exactly that id. Answers whether anything was taken.
    ///
    /// The id is named rather than assumed, so this removes the record it was
    /// told about and never a later one. A resume that could not go back and a
    /// fresh launch that recorded a new id are the same account in the same
    /// topic; matching on the id is what keeps the first from reaching into the
    /// second (#127).
    ///
    /// A topic this index does not name, an account with nothing on record, and
    /// a record holding some other id all answer false. None of the three is an
    /// error: the caller is undoing a record it may already have lost the race
    /// for, and there being nothing to undo is a legitimate outcome of that.
    ///
    /// The entry itself stays. What is dropped is the way back into one
    /// session; the topic is the conversation, and the conversation did happen.
    pub fn forget_session(&mut self, topic_id: &str, account_id: &str, session_id: &str) -> bool {
        let Some(topic) = self.find_mut(topic_id) else {
            return false;
        };
        if topic.sessions.get(account_id).map(String::as_str) != Some(session_id) {
            return false;
        }
        topic.sessions.remove(account_id).is_some()
    }

    /// Take one topic's entry out. Answers whether there was one.
    ///
    /// Private, and a delete path cannot be built out of it by accident: the
    /// entry is an annotation of a file that is still there, so a read after
    /// this adopts the file back (see [`delete`]).
    fn forget(&mut self, topic_id: &str) -> bool {
        let before = self.topics.len();
        self.topics.retain(|one| one.topic_id != topic_id);
        self.topics.len() != before
    }
}

/// Where the index lives inside the room's directory.
pub fn index_path(dir: &Path) -> PathBuf {
    dir.join(INDEX_FILE)
}

/// Where one topic's posts live.
///
/// The id is a UUID minted by the app, so nothing a person types reaches a
/// path. A title with a slash in it would otherwise be a directory.
pub fn topic_path(dir: &Path, topic_id: &str) -> PathBuf {
    dir.join(format!("{topic_id}.{TOPIC_EXTENSION}"))
}

/// Where one topic's posts were kept before #687.
pub fn legacy_topic_path(dir: &Path, topic_id: &str) -> PathBuf {
    dir.join(format!("{topic_id}.{LEGACY_EXTENSION}"))
}

/// Where one topic's `.jsonl` is set aside once it has been carried in.
pub fn archived_legacy_path(dir: &Path, topic_id: &str) -> PathBuf {
    dir.join(LEGACY_ARCHIVE_DIR)
        .join(format!("{topic_id}.{LEGACY_EXTENSION}"))
}

/// Whether `topic_id` names one file in the room's directory and nothing else.
///
/// The ids this app mints are UUIDs, and the ids it adopts are file stems from
/// one non-recursive scan of that directory, so nothing reachable through the
/// app fails this. It is checked anyway on the one operation that removes a
/// file: an id carrying a separator makes [`topic_path`] a path out of the
/// directory, and being wrong there costs somebody else's file rather than a
/// failed read.
fn names_one_file(topic_id: &str) -> bool {
    !topic_id.is_empty()
        && !topic_id.contains(['/', '\\', ':'])
        && topic_id != "."
        && topic_id != ".."
}

/// Where one topic's attachments live (#223).
pub fn attachments_path(dir: &Path, topic_id: &str) -> PathBuf {
    dir.join(ATTACHMENTS_DIR).join(topic_id)
}

/// Where one topic's stopped-seat marks live (#312, #403). What is in the file is
/// `mcp_config::codex::limit::Mailboxes`; here is only where it is, so that
/// [`delete`] takes it with the topic.
pub fn mailboxes_path(dir: &Path, topic_id: &str) -> PathBuf {
    dir.join(MAILBOXES_DIR).join(format!("{topic_id}.json"))
}

/// The name an attachment is saved under, from the name it arrived with.
///
/// The name is the last part of the path the post carries, and the path is
/// typed into a session as part of the text. So what is taken out is whatever
/// would stop that text reaching the session as the same path:
///
/// - What Windows refuses in a name (`<>:"/\|?*`), and every control character
///   — the terminal reads those as keys, and the input path drops them
///   (`terminal_input`), which would leave the text naming another file.
/// - `@` and `＠`. The room moves an `@名前` naming someone in it out of the
///   text (#206), and a file called `memo @Lin.txt` would arrive as a path
///   with a piece missing.
/// - Trailing dots and spaces, which Windows drops when it makes the file, so
///   the path written would not be the path that exists. And the device names
///   (`CON`, `NUL`, `COM1` …), which are not files at all.
///
/// Each of the first two becomes `_` rather than going, so the name still
/// reads as the one that was attached. Cut at [`ATTACHMENT_NAME_CHARS`],
/// keeping the extension: the extension is what a reader takes the file's
/// type from. A name with nothing left is `file`.
pub fn attachment_name(raw: &str) -> String {
    let base = raw.rsplit(['/', '\\']).next().unwrap_or("");
    let replaced: String = base
        .chars()
        .map(|c| {
            if c.is_control() || matches!(c, '<' | '>' | ':' | '"' | '|' | '?' | '*' | '@' | '＠')
            {
                '_'
            } else {
                c
            }
        })
        .collect();
    let mut name = replaced.trim().trim_end_matches(['.', ' ']).to_string();
    if name.chars().count() > ATTACHMENT_NAME_CHARS {
        name = cut_name(&name);
    }
    if name.is_empty() {
        return "file".to_string();
    }
    let stem = name.split('.').next().unwrap_or("").to_ascii_uppercase();
    let reserved = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || ((stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.len() == 4
            && stem.as_bytes()[3].is_ascii_digit());
    if reserved {
        name.insert(0, '_');
    }
    name
}

/// A name over [`ATTACHMENT_NAME_CHARS`], cut to it with its extension kept.
fn cut_name(name: &str) -> String {
    let (stem, ext) = split_extension(name);
    let ext_chars = ext.chars().count();
    if ext_chars == 0 || ext_chars > ATTACHMENT_EXTENSION_CHARS {
        return name.chars().take(ATTACHMENT_NAME_CHARS).collect();
    }
    let keep = ATTACHMENT_NAME_CHARS - ext_chars - 1;
    let stem: String = stem.chars().take(keep).collect();
    // A cut that ends on a space or a dot would end the stem the way Windows
    // trims, and the extension after it would then sit after nothing.
    format!("{}.{ext}", stem.trim_end_matches(['.', ' ']))
}

/// A name's stem and its extension, the extension without its dot. A name that
/// starts with its only dot (`.env`) has no extension.
fn split_extension(name: &str) -> (&str, &str) {
    match name.rfind('.') {
        Some(at) if at > 0 => (&name[..at], &name[at + 1..]),
        _ => (name, ""),
    }
}

/// The `n`th name tried for an attachment: the name itself first, then
/// `stem (2).ext`, `stem (3).ext` … — what Explorer does with a second copy.
fn numbered(name: &str, n: u32) -> String {
    if n == 1 {
        return name.to_string();
    }
    match split_extension(name) {
        (stem, "") => format!("{stem} ({n})"),
        (stem, ext) => format!("{stem} ({n}).{ext}"),
    }
}

/// Save one attachment under a topic, and answer the path it was saved at.
///
/// Named after what it arrived as ([`attachment_name`]), so the path read in
/// the post says what the file is. Two attachments with one name in a topic —
/// every pasted screenshot is `image.png` — are told apart the way Explorer
/// tells two copies apart, by a number after the stem. The file is created
/// only when nothing has that name yet (`create_new`), so two saves at once
/// cannot both take it and one write over the other.
///
/// What is saved is a copy, read out of `content`. A file dropped onto the
/// composer is copied rather than pointed at: the path is written into the log
/// for good, and the file it was dropped from can be moved or deleted the
/// next minute.
///
/// A write that fails takes its half-written file with it. Left there, it
/// would be a file under the name the post was about to carry, holding part
/// of what was attached.
pub fn save_attachment(
    dir: &Path,
    topic_id: &str,
    raw_name: &str,
    content: &mut impl std::io::Read,
) -> Result<PathBuf, String> {
    if !names_one_file(topic_id) {
        return Err(format!(
            "Refusing to attach to a topic whose id is not one file name: {topic_id}"
        ));
    }
    let folder = attachments_path(dir, topic_id);
    std::fs::create_dir_all(&folder)
        .map_err(|e| format!("Failed to create the attachments dir: {e}"))?;
    let name = attachment_name(raw_name);
    for n in 1..=ATTACHMENT_TRIES {
        let path = folder.join(numbered(&name, n));
        let mut file = match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
        {
            Ok(file) => file,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(format!("Failed to create the attachment: {e}")),
        };
        if let Err(e) = std::io::copy(content, &mut file) {
            drop(file);
            std::fs::remove_file(&path).ok();
            return Err(format!("Failed to write the attachment: {e}"));
        }
        return Ok(path);
    }
    Err(format!("Too many attachments named {name} in this topic"))
}

/// How large an attachment the screen is handed to draw, in bytes (#318).
/// Larger than this and the post shows the file's chip instead of the
/// picture: a thumbnail is not worth carrying that much across.
pub const ATTACHMENT_VIEW_MAX_BYTES: u64 = 32 * 1024 * 1024;

/// The file a post's path names, if it is an attachment of this room: a file
/// at `{dir}/attachments/{topic}/{name}` once every link on the way is followed
/// (#318).
///
/// The screen draws what a post's `添付:` block names, and a post can be
/// written by anyone in the room. So the path is not trusted for what it says:
/// both it and the attachments folder are resolved to what they really are
/// (`canonicalize`, which follows symlinks and junctions and folds `..`), and
/// the path is taken only when what it resolves to lies inside the folder,
/// exactly one topic folder down, and is a file. A link inside the folder that
/// leads out of it resolves outside and is refused.
///
/// The resolved path is what is answered, so whoever opens it next opens what
/// was checked and not the spelling that was handed in.
pub fn resolve_attachment(dir: &Path, path: &Path) -> Result<PathBuf, String> {
    if !path.is_absolute() {
        return Err("Not an attachment: the path is not absolute".to_string());
    }
    let root = std::fs::canonicalize(dir.join(ATTACHMENTS_DIR))
        .map_err(|e| format!("Failed to resolve the attachments dir: {e}"))?;
    let target =
        std::fs::canonicalize(path).map_err(|e| format!("Failed to resolve the attachment: {e}"))?;
    let inside = target
        .strip_prefix(&root)
        .map_err(|_| "Not an attachment: the path is outside the attachments dir".to_string())?;
    let depth = inside
        .components()
        .filter(|part| matches!(part, std::path::Component::Normal(_)))
        .count();
    if depth != 2 || inside.components().count() != 2 {
        return Err("Not an attachment: the path is not one topic's file".to_string());
    }
    let meta = std::fs::metadata(&target)
        .map_err(|e| format!("Failed to read the attachment: {e}"))?;
    if !meta.is_file() {
        return Err("Not an attachment: the path is not a file".to_string());
    }
    Ok(target)
}

/// The bytes of the attachment a post's path names (#318), for the screen to
/// draw. Only what [`resolve_attachment`] takes is read, and nothing over
/// [`ATTACHMENT_VIEW_MAX_BYTES`].
pub fn read_attachment(dir: &Path, path: &Path) -> Result<Vec<u8>, String> {
    let target = resolve_attachment(dir, path)?;
    let mut file =
        std::fs::File::open(&target).map_err(|e| format!("Failed to open the attachment: {e}"))?;
    let len = file
        .metadata()
        .map_err(|e| format!("Failed to read the attachment: {e}"))?
        .len();
    if len > ATTACHMENT_VIEW_MAX_BYTES {
        return Err("The attachment is too large to draw".to_string());
    }
    let mut bytes = Vec::with_capacity(len as usize);
    std::io::Read::read_to_end(
        &mut std::io::Read::take(&mut file, ATTACHMENT_VIEW_MAX_BYTES + 1),
        &mut bytes,
    )
    .map_err(|e| format!("Failed to read the attachment: {e}"))?;
    if bytes.len() as u64 > ATTACHMENT_VIEW_MAX_BYTES {
        return Err("The attachment is too large to draw".to_string());
    }
    Ok(bytes)
}

/// A title from the opening of the first thing said in the topic.
///
/// The first line, whitespace collapsed, cut at `TITLE_CHARS`. A list of
/// timestamps is a list nobody can read (#115, decision 9), and the opening of
/// the first post is what a person would have written there anyway.
pub fn title_from(content: &str) -> String {
    let flat = content.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.is_empty() {
        return String::new();
    }
    let mut chars = flat.chars();
    let head: String = chars.by_ref().take(TITLE_CHARS).collect();
    if chars.next().is_some() {
        format!("{head}…")
    } else {
        head
    }
}

/// Whether anything has been said in `topic_id` yet, without reading it.
///
/// One row looked for and no more, which is the same question [`read_posts`]
/// answers and a different cost: a launch asks this to decide one sentence of
/// the manners it hands the session, and paying the length of the topic for
/// that sentence would put the cost #115 kept off every launch back on it. A
/// count would need the read; that is why no count is handed to the session
/// (#133).
///
/// A missing file and one with no rows are the same state here, as they are for
/// the first-post check the append makes. A `.jsonl` not carried in yet answers
/// by its size, as it did before #687, and so does a file that cannot be
/// opened: it answers true, and the pull that follows says what is wrong.
/// Over-answering costs one call nobody had to make; under-answering costs the
/// session the fact that it is missing something.
pub fn has_posts(dir: &Path, topic_id: &str) -> bool {
    let legacy = std::fs::metadata(legacy_topic_path(dir, topic_id))
        .map(|meta| meta.len() > 0)
        .unwrap_or(false);
    if legacy {
        return true;
    }
    let path = topic_path(dir, topic_id);
    if !path.is_file() {
        return false;
    }
    match open_to_read(&path) {
        Ok(Some(conn)) => conn
            .query_row("SELECT EXISTS(SELECT 1 FROM posts)", [], |row| row.get(0))
            .unwrap_or(true),
        Ok(None) => false,
        Err(_) => true,
    }
}

/// How many posts a topic holds and the stamp of its last one, without reading
/// what was said (#729).
///
/// What a seat's topic list names a topic by, beside its id and title: enough
/// to choose which topic to read, and no post body, which is what reading the
/// topic itself is for. Counted in SQL rather than by [`read_posts`], so
/// listing every topic does not charge the length of every conversation.
///
/// No file is no posts, as it is for [`read_posts`]. The last stamp is the
/// post the floor put last (`seq`), not the greatest `ts`: a post's stamp is
/// its own and is not an order.
pub fn summary(dir: &Path, topic_id: &str) -> Result<(usize, Option<String>), String> {
    import_legacy(dir, topic_id)?;
    let Some(conn) = open_to_read(&topic_path(dir, topic_id))? else {
        return Ok((0, None));
    };
    conn.query_row(
        "SELECT COUNT(*), (SELECT ts FROM posts ORDER BY seq DESC LIMIT 1) FROM posts",
        [],
        |row| Ok((row.get::<_, i64>(0)?.max(0) as usize, row.get::<_, Option<String>>(1)?)),
    )
    .map_err(|e| format!("Failed to read the topic's log: {e}"))
}

/// The table a topic's posts are rows of, and the table that says whether its
/// `.jsonl` has been carried in (#687).
///
/// One column per field of [`LoggedPost`], so a later reader can narrow by
/// speaker, time or text in SQL rather than by reading every row. `seq` is the
/// order the floor gave them (`room.rs`), which is the order they are read
/// back in; `ts` is each post's own stamp and is not an order. A field a post
/// does not have is NULL, as it was a key left out of the line. `to_names` is
/// the JSON list of addressees, NULL when the post was said to the room.
const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS posts (
    seq        INTEGER PRIMARY KEY,
    message_id TEXT    NOT NULL,
    role       TEXT,
    speaker    TEXT    NOT NULL,
    full_name  TEXT,
    account    TEXT,
    from_app   INTEGER NOT NULL DEFAULT 0,
    content    TEXT    NOT NULL,
    to_names   TEXT,
    ts         TEXT    NOT NULL
);
CREATE TABLE IF NOT EXISTS meta (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);
";

/// How long a write waits, in all, for other connections to a topic's database
/// to get out of its way, and how long one statement of a read does.
///
/// The room appends with everyone waiting (`room.rs`), so it has to end.
const LOCK_WAIT: std::time::Duration = std::time::Duration::from_secs(5);

/// The pause between two tries at preparing a database another connection is
/// preparing.
const PREPARE_RETRY: std::time::Duration = std::time::Duration::from_millis(5);

fn connect(path: &Path, flags: rusqlite::OpenFlags) -> Result<rusqlite::Connection, String> {
    use rusqlite::OpenFlags;
    let flags = flags | OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    rusqlite::Connection::open_with_flags(path, flags)
        .map_err(|e| format!("Failed to open the topic's log: {e}"))
}

/// Open a topic's database to write to it, creating and preparing it as needed.
///
/// Write-ahead logging, so the screen reading a topic does not hold up the room
/// appending to it, and a commit is not a sync of the disk: the room appends
/// with everyone waiting (`room.rs`), and `synchronous = NORMAL` in this mode
/// keeps every commit whole and costs at most the last few posts on a power
/// loss — the same a `.jsonl` append, which never synced, already cost.
///
/// The switch to write-ahead logging is tried again while it answers "locked"
/// (#762). SQLite makes the switch by turning a read it has begun into a write,
/// and where another connection is already writing it answers at once, without
/// the wait `busy_timeout` asks for.
///
/// [`LOCK_WAIT`] covers the preparing and the write after it together: what the
/// preparing used up is taken off what the connection is left to wait.
fn open_to_write(path: &Path) -> Result<rusqlite::Connection, String> {
    let deadline = std::time::Instant::now() + LOCK_WAIT;
    let left = || deadline.saturating_duration_since(std::time::Instant::now());
    let conn = connect(path, rusqlite::OpenFlags::SQLITE_OPEN_CREATE)?;
    let prepare = || -> rusqlite::Result<()> {
        conn.busy_timeout(left())?;
        conn.pragma_update_and_check(None, "journal_mode", "WAL", |row| row.get::<_, String>(0))?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        conn.execute_batch(SCHEMA)?;
        conn.busy_timeout(left())
    };
    loop {
        match prepare() {
            Ok(()) => break,
            Err(e)
                if e.sqlite_error_code() == Some(rusqlite::ErrorCode::DatabaseBusy)
                    && !left().is_zero() =>
            {
                std::thread::sleep(PREPARE_RETRY.min(left()));
            }
            Err(e) => return Err(format!("Failed to prepare the topic's log: {e}")),
        }
    }
    Ok(conn)
}

/// Open a topic's database to read it. `None` when there is nothing to read:
/// no file, or one whose tables its first write has not made yet.
///
/// A read prepares nothing (#762): preparing is a write, and one made by a read
/// is what got in the way of the topic's first post. Opened read-write all the
/// same, because reading a write-ahead log left by a run that ended takes it.
fn open_to_read(path: &Path) -> Result<Option<rusqlite::Connection>, String> {
    if !path.is_file() {
        return Ok(None);
    }
    let conn = connect(path, rusqlite::OpenFlags::empty())?;
    // `meta` is the last table of `SCHEMA`: where it is, `posts` is too.
    let prepared = conn.busy_timeout(LOCK_WAIT).and_then(|()| {
        conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'meta')",
            [],
            |row| row.get::<_, bool>(0),
        )
    });
    match prepared {
        Ok(true) => Ok(Some(conn)),
        Ok(false) => Ok(None),
        Err(e) => Err(format!("Failed to read the topic's log: {e}")),
    }
}

/// Put one post into an open topic's table, after the rows already there.
fn insert(conn: &rusqlite::Connection, post: &LoggedPost) -> rusqlite::Result<()> {
    let to_names = if post.to.is_empty() {
        None
    } else {
        Some(serde_json::to_string(&post.to).expect("a list of strings serializes"))
    };
    conn.execute(
        "INSERT INTO posts (message_id, role, speaker, full_name, account, from_app, content, to_names, ts)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        rusqlite::params![
            post.message_id,
            post.role,
            post.speaker,
            post.full_name,
            post.account,
            post.from_app,
            post.content,
            to_names,
            post.ts,
        ],
    )?;
    Ok(())
}

/// The posts in a `.jsonl` as it was written before #687, and how many lines
/// did not parse.
///
/// A line that does not parse is skipped rather than failing the import: the
/// case it covers is a torn tail from a run that ended mid-write, and refusing
/// the whole topic over the last line of it would lose everything to protect
/// nothing. The count is kept with the topic and said on every read of it
/// (see [`read_posts`]). Bytes that are not UTF-8 are read as replacement
/// characters rather than failing the file.
fn parse_legacy(content: &str) -> (Vec<LoggedPost>, usize) {
    let mut posts = Vec::new();
    let mut skipped = 0usize;
    for line in content.lines() {
        if line.trim().is_empty() {
            continue;
        }
        match serde_json::from_str::<LoggedPost>(line) {
            Ok(post) => posts.push(post),
            Err(_) => skipped += 1,
        }
    }
    (posts, skipped)
}

/// Carry a topic's `.jsonl` into its SQLite file, if it still has one (#687).
///
/// Called by every door to a topic's posts before it opens the database, so the
/// rows of the `.jsonl` are always the first rows: nothing can be appended to a
/// topic ahead of what was said in it before.
///
/// The rows and the mark saying they are in go in one transaction, and the
/// `.jsonl` is moved aside only after it commits. A run that ends before the
/// commit leaves no rows and no mark, and the next call carries the file in
/// again; one that ends after it leaves the mark, and the next call only moves
/// the file. The posts are never in the database twice, and never only in a
/// file that is about to be moved.
///
/// Moved, not deleted (#115, "移す、捨てない"): the `.jsonl` goes under
/// [`LEGACY_ARCHIVE_DIR`] as it was. A name already taken there is numbered
/// rather than written over.
pub fn import_legacy(dir: &Path, topic_id: &str) -> Result<(), String> {
    if !legacy_topic_path(dir, topic_id).is_file() {
        return Ok(());
    }
    if !names_one_file(topic_id) {
        return Err(format!(
            "Refusing to import a topic whose id is not one file name: {topic_id}"
        ));
    }
    let _guard = store_lock();
    let legacy = legacy_topic_path(dir, topic_id);
    // Another caller may have carried it in while this one waited.
    if !legacy.is_file() {
        return Ok(());
    }
    let mut conn = open_to_write(&topic_path(dir, topic_id))?;
    let imported: Option<String> = conn
        .query_row("SELECT value FROM meta WHERE key = ?1", [IMPORTED_KEY], |row| row.get(0))
        .map(Some)
        .or_else(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => Ok(None),
            e => Err(e),
        })
        .map_err(|e| format!("Failed to read the topic's log: {e}"))?;
    if imported.is_none() {
        let bytes = std::fs::read(&legacy)
            .map_err(|e| format!("Failed to read the topic's old log: {e}"))?;
        let (posts, skipped) = parse_legacy(&String::from_utf8_lossy(&bytes));
        let carried = (|| -> rusqlite::Result<()> {
            let tx = conn.transaction()?;
            for post in &posts {
                insert(&tx, post)?;
            }
            tx.execute(
                "INSERT INTO meta (key, value) VALUES (?1, ?2)",
                rusqlite::params![IMPORTED_KEY, skipped.to_string()],
            )?;
            tx.commit()
        })();
        carried.map_err(|e| format!("Failed to carry the topic's old log in: {e}"))?;
    }
    drop(conn);

    let archive = dir.join(LEGACY_ARCHIVE_DIR);
    std::fs::create_dir_all(&archive)
        .map_err(|e| format!("Failed to create the old log archive: {e}"))?;
    let name = format!("{topic_id}.{LEGACY_EXTENSION}");
    for n in 1..=ATTACHMENT_TRIES {
        let destination = archive.join(numbered(&name, n));
        if destination.exists() {
            continue;
        }
        return std::fs::rename(&legacy, &destination)
            .map_err(|e| format!("Failed to set the topic's old log aside: {e}"));
    }
    Err(format!("Too many old logs of topic {topic_id} set aside"))
}

/// Put one post at the end of a topic, and answer whether it was the first.
///
/// "First" is read in the same transaction as the write, so it means the first
/// in the topic and not the first this process wrote. A topic with no file and
/// one with no rows are the same state here.
///
/// The ordering of posts is the caller's: the app calls this from inside the
/// room's own critical section, so the rows' order is the floor's (`room.rs`).
pub fn append(dir: &Path, topic_id: &str, post: &LoggedPost) -> Result<bool, String> {
    if !names_one_file(topic_id) {
        return Err(format!(
            "Refusing to write to a topic whose id is not one file name: {topic_id}"
        ));
    }
    std::fs::create_dir_all(dir).map_err(|e| format!("Failed to create the room log dir: {e}"))?;
    import_legacy(dir, topic_id)?;
    let mut conn = open_to_write(&topic_path(dir, topic_id))?;
    let written = (|| -> rusqlite::Result<bool> {
        let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let had_posts: bool =
            tx.query_row("SELECT EXISTS(SELECT 1 FROM posts)", [], |row| row.get(0))?;
        insert(&tx, post)?;
        tx.commit()?;
        Ok(!had_posts)
    })();
    written.map_err(|e| format!("Failed to append to the room log: {e}"))
}

/// One topic's posts, oldest first, and how many records could not be read.
///
/// The count is the lines of the topic's `.jsonl` that did not parse when it
/// was carried in, plus any row whose addressees are not a list of names. A
/// record that cannot be read is skipped rather than failing the read, and it
/// is not skipped quietly — the caller says how many, on the same surface a
/// failed append is said on.
///
/// No file is no history, not a failure. It is what a topic nobody has spoken
/// in yet looks like.
pub fn read_posts(dir: &Path, topic_id: &str) -> Result<(Vec<LoggedPost>, usize), String> {
    import_legacy(dir, topic_id)?;
    let Some(conn) = open_to_read(&topic_path(dir, topic_id))? else {
        return Ok((Vec::new(), 0));
    };
    let read = (|| -> rusqlite::Result<(Vec<LoggedPost>, usize)> {
        let mut skipped: usize = match conn.query_row(
            "SELECT value FROM meta WHERE key = ?1",
            [IMPORTED_KEY],
            |row| row.get::<_, String>(0),
        ) {
            Ok(value) => value.parse().unwrap_or(0),
            Err(rusqlite::Error::QueryReturnedNoRows) => 0,
            Err(e) => return Err(e),
        };
        let mut stmt = conn.prepare(
            "SELECT message_id, role, speaker, full_name, account, from_app, content, to_names, ts
             FROM posts ORDER BY seq",
        )?;
        let mut rows = stmt.query([])?;
        let mut posts = Vec::new();
        while let Some(row) = rows.next()? {
            let to_names: Option<String> = row.get(7)?;
            let to = match to_names {
                None => Vec::new(),
                Some(text) => match serde_json::from_str::<Vec<String>>(&text) {
                    Ok(names) => names,
                    Err(_) => {
                        skipped += 1;
                        continue;
                    }
                },
            };
            posts.push(LoggedPost {
                message_id: row.get(0)?,
                role: row.get(1)?,
                speaker: row.get(2)?,
                full_name: row.get(3)?,
                account: row.get(4)?,
                from_app: row.get(5)?,
                content: row.get(6)?,
                to,
                ts: row.get(8)?,
            });
        }
        Ok((posts, skipped))
    })();
    read.map_err(|e| format!("Failed to read the topic's log: {e}"))
}

/// How much of a post is shown before and after the phrase it was found by,
/// in characters. More after than before: the phrase stays near the start of
/// the excerpt, where a narrow column still shows it.
const FOUND_BEFORE_CHARS: usize = 16;
const FOUND_AFTER_CHARS: usize = 60;

/// One post a search found (#783): which one, who said it and when, and the
/// text around the first place the phrase is in it. `…` stands where the text was cut.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FoundPost {
    /// What a seat reads the talk around the post by (#785).
    pub message_id: String,
    pub speaker: String,
    pub ts: String,
    pub before: String,
    /// The phrase as the post has it, which may differ in letter case.
    pub hit: String,
    pub after: String,
}

/// The posts of one topic that contain `phrase`: how many there are, and the
/// newest `limit` of them, newest first (#783).
///
/// A plain scan with `LIKE`, and no index kept: a kept index is a second copy
/// of what was said, which a delete would have to reach as well. A phrase is
/// matched anywhere, so Japanese needs no word boundaries; ASCII letters match
/// in either case. `%`, `_` and `\` in the phrase are those characters.
///
/// An empty phrase finds nothing. No file is no posts, as for [`read_posts`].
pub fn search(
    dir: &Path,
    topic_id: &str,
    phrase: &str,
    limit: usize,
) -> Result<(usize, Vec<FoundPost>), String> {
    if phrase.is_empty() {
        return Ok((0, Vec::new()));
    }
    import_legacy(dir, topic_id)?;
    let Some(conn) = open_to_read(&topic_path(dir, topic_id))? else {
        return Ok((0, Vec::new()));
    };
    let mut pattern = String::from("%");
    for c in phrase.chars() {
        if matches!(c, '%' | '_' | '\\') {
            pattern.push('\\');
        }
        pattern.push(c);
    }
    pattern.push('%');
    let read = (|| -> rusqlite::Result<(usize, Vec<FoundPost>)> {
        // The count is taken in the same statement, so a post appended
        // meanwhile is in both answers or in neither.
        let mut stmt = conn.prepare(
            "SELECT speaker, ts, content, COUNT(*) OVER (), message_id FROM posts
             WHERE content LIKE ?1 ESCAPE '\\' ORDER BY seq DESC LIMIT ?2",
        )?;
        let mut rows = stmt.query(rusqlite::params![pattern, limit as i64])?;
        let mut count = 0;
        let mut found = Vec::new();
        while let Some(row) = rows.next()? {
            count = row.get::<_, i64>(3)?.max(0) as usize;
            let (before, hit, after) = excerpt(&row.get::<_, String>(2)?, phrase);
            found.push(FoundPost {
                message_id: row.get(4)?,
                speaker: row.get(0)?,
                ts: row.get(1)?,
                before,
                hit,
                after,
            });
        }
        Ok((count, found))
    })();
    read.map_err(|e| format!("Failed to search the topic's log: {e}"))
}

/// The text around the first place `phrase` is in `content`, cut to a line's
/// worth on each side.
fn excerpt(content: &str, phrase: &str) -> (String, String, String) {
    // Lowering ASCII letters only is what `LIKE` compares by, and it moves no
    // byte, so the place found is the place in `content`.
    let start = content
        .to_ascii_lowercase()
        .find(&phrase.to_ascii_lowercase())
        .unwrap_or(0);
    let end = (start + phrase.len()).min(content.len());
    let (Some(head), Some(hit), Some(tail)) =
        (content.get(..start), content.get(start..end), content.get(end..))
    else {
        return (String::new(), String::new(), content.chars().take(FOUND_AFTER_CHARS).collect());
    };
    let before = match head.char_indices().rev().nth(FOUND_BEFORE_CHARS - 1) {
        Some((at, _)) if at > 0 => format!("…{}", &head[at..]),
        _ => head.to_string(),
    };
    let after = match tail.char_indices().nth(FOUND_AFTER_CHARS) {
        Some((at, _)) => format!("{}…", &tail[..at]),
        None => tail.to_string(),
    };
    (before, hit.to_string(), after)
}

/// Read the index off disk and reconcile it with the directory.
///
/// The reconciliation is not a repair path bolted on: it is what lets a topic
/// exist before any entry is written for it. An entry with no file stays — a
/// topic whose session was launched but which nobody has spoken in yet is that
/// case, and its session id is the whole reason to keep it.
///
/// `fallback_created_at` dates an adopted file with nothing readable in it. A
/// topic made through the app carries its own stamp and never reaches that
/// branch.
///
/// The second half of the answer is whether the caller should write the index
/// back: something was adopted, or there was no index file to begin with.
pub fn read(dir: &Path, fallback_created_at: &str) -> Result<(TopicIndex, bool), String> {
    let path = index_path(dir);
    let existed = path.exists();
    let mut index = if existed {
        let content = std::fs::read_to_string(&path)
            .map_err(|e| format!("Failed to read the topic index: {e}"))?;
        serde_json::from_str::<TopicIndex>(&content)
            .map_err(|e| format!("Failed to parse the topic index: {e}"))?
    } else {
        TopicIndex::default()
    };

    import_all_legacy(dir)?;
    let adopted = adopt_orphans(dir, &mut index, fallback_created_at);
    index
        .topics
        .sort_by(|a, b| a.created_at.cmp(&b.created_at).then(a.topic_id.cmp(&b.topic_id)));
    Ok((index, adopted || !existed))
}

/// Carry every `.jsonl` next to the index into its topic's SQLite file
/// ([`import_legacy`]), so the scan after it sees each topic as one file.
///
/// A failure fails the read of the index, as a failed carry-in of the single
/// flow before topics does (`room_log.rs`): a list read past it would be
/// missing the topic whose file could not be carried in, and say nothing.
fn import_all_legacy(dir: &Path) -> Result<(), String> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Ok(());
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some(LEGACY_EXTENSION) {
            continue;
        }
        let Some(topic_id) = path.file_stem().and_then(|stem| stem.to_str()) else {
            continue;
        };
        import_legacy(dir, topic_id)?;
    }
    Ok(())
}

/// Give an entry to every topic file the index does not name.
///
/// Answers true when it changed anything.
fn adopt_orphans(dir: &Path, index: &mut TopicIndex, fallback_created_at: &str) -> bool {
    let Ok(entries) = std::fs::read_dir(dir) else {
        // No directory is no topics, not a failure. It is the first run.
        return false;
    };
    let mut adopted = false;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some(TOPIC_EXTENSION) {
            continue;
        }
        let Some(topic_id) = path.file_stem().and_then(|stem| stem.to_str()) else {
            continue;
        };
        if index.find(topic_id).is_some() {
            continue;
        }
        // A file that cannot be read still gets its entry, dated by the
        // fallback: leaving it out would hide a topic that is there.
        let (posts, _) = read_posts(dir, topic_id).unwrap_or_default();
        let first = posts.first();
        index.topics.push(Topic {
            topic_id: topic_id.to_string(),
            title: first.map(|post| title_from(&post.content)).unwrap_or_default(),
            // The first thing said in it, which is the closest thing a file
            // carries to when it began.
            created_at: first
                .map(|post| post.ts.clone())
                .unwrap_or_else(|| fallback_created_at.to_string()),
            sessions: BTreeMap::new(),
            // An adopted file is a topic nobody has put away.
            archived_at: None,
        });
        adopted = true;
    }
    adopted
}

/// Put the index back on disk.
pub fn write(dir: &Path, index: &TopicIndex) -> Result<(), String> {
    let path = index_path(dir);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create the room log dir: {e}"))?;
    }
    let content = serde_json::to_string_pretty(index)
        .map_err(|e| format!("Failed to serialize the topic index: {e}"))?;
    std::fs::write(&path, content).map_err(|e| format!("Failed to write the topic index: {e}"))
}

/// Delete one topic: its posts, the files attached to them, and the entry that
/// annotated them.
///
/// **Both, and the file first.** The entry is an annotation of the file, so an
/// index with the entry taken out and the file left behind is not a deleted
/// topic — it is a topic with no annotation, and [`read`] adopts it back under
/// a rebuilt entry the next time anything reads the list (#119, decision 1).
/// The order follows from that: the file is the half that has to go, so it goes
/// first, and a failure between the two leaves an entry whose file is gone.
/// That state is visible in the list and is the one #117 already describes; the
/// other order fails by putting the topic back, and reports nothing while it
/// does.
///
/// A missing file is not a failure. It is #117's own state — an entry the index
/// carries for a file that never existed — and taking the entry out is exactly
/// what is wanted for it.
///
/// The posts are the SQLite file and what SQLite keeps beside it, the `.jsonl`
/// not carried in yet, and the `.jsonl` set aside by the carry-in (#687). The
/// `.jsonl` not carried in goes first: left, it is what the next read carries
/// in as the topic again.
///
/// The attachments go with the posts that carried their paths (#223). Kept,
/// they would be files nothing names any more, in a topic that is gone.
///
/// The caller writes the index back. It is holding the lock over the whole
/// read-modify-write, and this is one modify inside it.
pub fn delete(dir: &Path, index: &mut TopicIndex, topic_id: &str) -> Result<(), String> {
    if !names_one_file(topic_id) {
        return Err(format!(
            "Refusing to delete a topic whose id is not one file name: {topic_id}"
        ));
    }
    {
        let _guard = store_lock();
        // The `.jsonl` not carried in yet before the database: left behind, it
        // is what the next read would carry in as the topic again.
        remove_if_there(&legacy_topic_path(dir, topic_id), "log")?;
        remove_if_there(&topic_path(dir, topic_id), "log")?;
        for suffix in SQLITE_SIDE_SUFFIXES {
            let mut side = topic_path(dir, topic_id).into_os_string();
            side.push(suffix);
            remove_if_there(Path::new(&side), "log")?;
        }
        // The `.jsonl` set aside by the carry-in (#687): kept against the
        // carry-in having gone wrong, and a topic deleted is not one to check
        // that against any more.
        if let Ok(entries) = std::fs::read_dir(dir.join(LEGACY_ARCHIVE_DIR)) {
            let exact = format!("{topic_id}.{LEGACY_EXTENSION}");
            let numbered = format!("{topic_id} (");
            for entry in entries.flatten() {
                let name = entry.file_name();
                let Some(name) = name.to_str() else { continue };
                if name == exact || name.starts_with(&numbered) {
                    remove_if_there(&entry.path(), "old log")?;
                }
            }
        }
    }
    // The attachments after the posts: the posts are the topic, and a failure
    // between the two leaves the entry #117 describes with the files still
    // under it, which the next press of delete takes. A topic nothing was ever
    // attached to has no directory, and that is not a failure.
    match std::fs::remove_dir_all(attachments_path(dir, topic_id)) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(format!("Failed to delete the topic's attachments: {e}")),
    }
    // The marks of its stopped seats (#312): of a topic that is gone.
    match std::fs::remove_file(mailboxes_path(dir, topic_id)) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(format!("Failed to delete the topic's mailboxes: {e}")),
    }
    match std::fs::remove_file(work_status::path(dir, topic_id)?) {
        Ok(()) => {},
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {},
        Err(e) => return Err(format!("Failed to delete work status: {e}")),
    }
    index.forget(topic_id);
    Ok(())
}

/// Remove one file of a topic's; a file that is not there is not a failure.
fn remove_if_there(path: &Path, what: &str) -> Result<(), String> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(format!("Failed to delete the topic's {what}: {e}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    struct Scratch(PathBuf);

    impl Scratch {
        fn new() -> Self {
            let dir = std::env::temp_dir().join(format!("pullcept-topic-test-{}", Uuid::new_v4()));
            std::fs::create_dir_all(&dir).expect("scratch dir");
            Scratch(dir)
        }
        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            std::fs::remove_dir_all(&self.0).ok();
        }
    }

    const NOW: &str = "2026-08-28T00:00:00+09:00";

    /// One topic file with one post in it.
    fn put_topic(dir: &Path, topic_id: &str, content: &str, ts: &str) {
        let post = LoggedPost {
            role: None,
            message_id: Uuid::new_v4().to_string(),
            speaker: "Lin".to_string(),
            full_name: None,
            account: None,
            from_app: false,
            content: content.to_string(),
            to: Vec::new(),
            ts: ts.to_string(),
        };
        append(dir, topic_id, &post).expect("append");
    }

    fn read_now(dir: &Path) -> TopicIndex {
        let (index, _) = read(dir, NOW).expect("read");
        index
    }

    #[test]
    fn adopts_a_topic_file_the_index_does_not_name() {
        let scratch = Scratch::new();
        put_topic(scratch.path(), "alpha", "最初の一言", "2026-08-27T10:00:00+09:00");

        let (index, needs_write) = read(scratch.path(), NOW).expect("read");

        assert!(needs_write, "an adoption is a change the caller has to write");
        let topic = index.find("alpha").expect("adopted");
        assert_eq!(topic.title, "最初の一言");
        assert_eq!(topic.created_at, "2026-08-27T10:00:00+09:00");
    }

    #[test]
    fn a_topic_with_posts_is_told_from_one_without_them() {
        let scratch = Scratch::new();
        put_topic(scratch.path(), "spoken", "先に言われたこと", "2026-08-27T10:00:00+09:00");
        std::fs::write(topic_path(scratch.path(), "opened"), "").expect("write empty topic");

        assert!(
            has_posts(scratch.path(), "spoken"),
            "a topic that was spoken in has posts"
        );
        assert!(
            !has_posts(scratch.path(), "opened"),
            "a topic realised by a launch and never spoken in has none"
        );
        assert!(
            !has_posts(scratch.path(), "never-made"),
            "a topic with no file at all has none"
        );
    }

    /// topics R-11 (#729): a topic is listed by how many posts it holds and
    /// the stamp of the one said last, read without its bodies. A topic with
    /// no file, or an empty one, holds none and has no last stamp.
    #[test]
    fn a_summary_counts_the_posts_and_names_the_last_one_said() {
        let scratch = Scratch::new();
        put_topic(scratch.path(), "spoken", "一つめ", "2026-08-27T10:00:00+09:00");
        // Stamped earlier, said later: the last is the floor's, not the oldest stamp's.
        put_topic(scratch.path(), "spoken", "二つめ", "2026-08-27T09:00:00+09:00");
        std::fs::write(topic_path(scratch.path(), "opened"), "").expect("write empty topic");

        assert_eq!(
            summary(scratch.path(), "spoken").expect("summary"),
            (2, Some("2026-08-27T09:00:00+09:00".to_string()))
        );
        assert_eq!(summary(scratch.path(), "opened").expect("summary"), (0, None));
        assert_eq!(summary(scratch.path(), "never-made").expect("summary"), (0, None));
        assert!(
            !topic_path(scratch.path(), "never-made").exists(),
            "a summary creates no file"
        );
    }

    /// topics R-14 (#775): archiving marks the entry and nothing else. The
    /// posts, the file and the way back into each session stay where they
    /// were, and the mark survives a write and a read.
    #[test]
    fn archiving_marks_the_entry_and_moves_nothing() {
        let scratch = Scratch::new();
        put_topic(scratch.path(), "alpha", "しまう話", "2026-08-27T10:00:00+09:00");
        put_topic(scratch.path(), "beta", "続く話", "2026-08-27T11:00:00+09:00");
        let mut index = read_now(scratch.path());
        index
            .find_mut("alpha")
            .expect("alpha")
            .sessions
            .insert("lay".to_string(), "kept".to_string());

        assert_eq!(index.archive("alpha", NOW), Some(true));
        write(scratch.path(), &index).expect("write");

        let index = read_now(scratch.path());
        let alpha = index.find("alpha").expect("still in the index");
        assert_eq!(alpha.archived_at.as_deref(), Some(NOW));
        assert_eq!(alpha.sessions.get("lay").map(String::as_str), Some("kept"));
        assert_eq!(index.find("beta").expect("beta").archived_at, None, "only the one named");
        assert!(topic_path(scratch.path(), "alpha").exists(), "the posts stay where they are");
        let (posts, _) = read_posts(scratch.path(), "alpha").expect("read");
        assert_eq!(posts[0].content, "しまう話");
    }

    /// topics R-14 (#775): archiving twice keeps the first stamp, unarchiving
    /// clears it, and a topic the index does not name is answered as such.
    #[test]
    fn archiving_is_set_and_cleared_by_hand_only() {
        let mut index = TopicIndex::default();
        index.realize("alpha", NOW);

        assert_eq!(index.archive("alpha", NOW), Some(true));
        assert_eq!(index.archive("alpha", "2026-08-29T00:00:00+09:00"), Some(false));
        assert_eq!(index.find("alpha").unwrap().archived_at.as_deref(), Some(NOW));

        assert_eq!(index.unarchive("alpha"), Some(true));
        assert_eq!(index.find("alpha").unwrap().archived_at, None);
        assert_eq!(index.unarchive("alpha"), Some(false));

        assert_eq!(index.archive("missing", NOW), None);
        assert_eq!(index.unarchive("missing"), None);
    }

    /// topics R-14 (#775): an index written before archiving existed reads as
    /// every topic normal, and a normal topic is written without the field.
    #[test]
    fn an_entry_without_the_mark_is_a_normal_topic() {
        let scratch = Scratch::new();
        std::fs::write(
            index_path(scratch.path()),
            r#"{"topics":[{"topic_id":"alpha","title":"前から在る","created_at":"2026-08-27T10:00:00+09:00","sessions":{}}]}"#,
        )
        .expect("write old index");

        let index = read_now(scratch.path());
        assert_eq!(index.find("alpha").expect("alpha").archived_at, None);

        write(scratch.path(), &index).expect("write");
        let written = std::fs::read_to_string(index_path(scratch.path())).expect("read back");
        assert!(!written.contains("archived_at"), "{written}");
    }

    #[test]
    fn deleting_takes_the_file_and_the_entry_together() {
        let scratch = Scratch::new();
        put_topic(scratch.path(), "alpha", "消す方", "2026-08-27T10:00:00+09:00");
        let mut index = read_now(scratch.path());
        assert!(index.find("alpha").is_some());

        delete(scratch.path(), &mut index, "alpha").expect("delete");
        write(scratch.path(), &index).expect("write");

        assert!(!topic_path(scratch.path(), "alpha").exists());
        assert!(
            read_now(scratch.path()).find("alpha").is_none(),
            "a deleted topic does not come back on the next read"
        );
    }

    /// The reason [`delete`] removes the file.
    ///
    /// This is the index-only delete decision 1 refused, run as itself: the
    /// entry goes, the file stays, and the very next read adopts the file back
    /// under a rebuilt entry. Nothing reports a failure along the way, which is
    /// why the shape had to be settled in the code rather than left to whoever
    /// writes the next delete path.
    #[test]
    fn removing_only_the_entry_lets_the_next_read_resurrect_the_topic() {
        let scratch = Scratch::new();
        put_topic(scratch.path(), "alpha", "消えない方", "2026-08-27T10:00:00+09:00");
        let mut index = read_now(scratch.path());

        index.forget("alpha");
        write(scratch.path(), &index).expect("write");
        assert!(
            read_now(scratch.path()).find("alpha").is_some(),
            "the file is still there, so the read adopts it back"
        );

        // The same topic, deleted the way `delete` does it, stays deleted.
        let mut index = read_now(scratch.path());
        delete(scratch.path(), &mut index, "alpha").expect("delete");
        write(scratch.path(), &index).expect("write");
        assert!(read_now(scratch.path()).find("alpha").is_none());
    }

    #[test]
    fn deleting_one_topic_leaves_the_others_where_they_were() {
        let scratch = Scratch::new();
        put_topic(scratch.path(), "alpha", "残る方", "2026-08-27T10:00:00+09:00");
        put_topic(scratch.path(), "beta", "消す方", "2026-08-27T11:00:00+09:00");
        put_topic(scratch.path(), "gamma", "残る方も", "2026-08-27T12:00:00+09:00");
        let mut index = read_now(scratch.path());

        delete(scratch.path(), &mut index, "beta").expect("delete");
        write(scratch.path(), &index).expect("write");

        let index = read_now(scratch.path());
        let ids: Vec<&str> = index.topics.iter().map(|one| one.topic_id.as_str()).collect();
        assert_eq!(ids, vec!["alpha", "gamma"]);
        assert!(topic_path(scratch.path(), "alpha").exists());
        assert!(topic_path(scratch.path(), "gamma").exists());
    }

    /// #117's own state: an entry the index carries for a file that is not
    /// there. Nothing else reaches it, and this is the way out.
    #[test]
    fn deleting_an_entry_whose_file_is_missing_is_not_a_failure() {
        let scratch = Scratch::new();
        let mut index = TopicIndex::default();
        index.realize("orphaned", NOW);
        write(scratch.path(), &index).expect("write");

        let mut index = read_now(scratch.path());
        assert!(index.find("orphaned").is_some(), "an entry with no file stays");

        delete(scratch.path(), &mut index, "orphaned").expect("delete");
        write(scratch.path(), &index).expect("write");

        assert!(read_now(scratch.path()).find("orphaned").is_none());
    }

    /// The way back out of a session id that no conversation stands behind.
    ///
    /// The record is written at spawn, which is earlier than the moment a
    /// conversation exists, so a launch that ended before the CLI made one
    /// leaves an id that every later resume fails on (#127). Taking it off is
    /// what puts the next launch back on the normal line.
    #[test]
    fn forgetting_a_session_leaves_the_topic_and_the_other_accounts() {
        let mut index = TopicIndex::default();
        let topic = index.realize("alpha", NOW);
        topic.sessions.insert("lay".to_string(), "dead".to_string());
        topic.sessions.insert("lin".to_string(), "alive".to_string());

        assert!(index.forget_session("alpha", "lay", "dead"));

        let topic = index.find("alpha").expect("the topic itself stays");
        assert_eq!(topic.sessions.get("lay"), None);
        assert_eq!(
            topic.sessions.get("lin").map(String::as_str),
            Some("alive"),
            "one account's dead id is not another account's"
        );
    }

    /// The guard that keeps a late undo from reaching a live record.
    ///
    /// The account is seatless the moment its session ends, so it can be
    /// launched again before the exit is acted on. That launch records a new
    /// id under the same topic and the same account, and it is the id — not the
    /// pair — that says which of the two this is.
    #[test]
    fn forgetting_takes_only_the_id_it_was_told_about() {
        let mut index = TopicIndex::default();
        index
            .realize("alpha", NOW)
            .sessions
            .insert("lay".to_string(), "fresh".to_string());

        assert!(!index.forget_session("alpha", "lay", "dead"));
        assert_eq!(
            index.find("alpha").expect("topic").sessions.get("lay").map(String::as_str),
            Some("fresh"),
            "a record that has moved on is not this caller's to undo"
        );

        assert!(!index.forget_session("alpha", "nobody", "dead"));
        assert!(!index.forget_session("missing", "lay", "fresh"));
    }

    #[test]
    fn refuses_an_id_that_is_not_one_file_name() {
        let scratch = Scratch::new();
        let outsider = scratch.path().join("outsider.jsonl");
        std::fs::write(&outsider, "").expect("write outsider");
        let inner = scratch.path().join("room");
        std::fs::create_dir_all(&inner).expect("inner dir");
        let mut index = TopicIndex::default();

        for id in ["../outsider", "..\\outsider", "..", ".", ""] {
            let refused = delete(&inner, &mut index, id);
            assert!(refused.is_err(), "id {id:?} names more than one file");
        }
        assert!(
            outsider.exists(),
            "nothing outside the room's directory was touched"
        );
    }

    #[test]
    fn a_title_is_the_first_line_collapsed_and_cut() {
        assert_eq!(title_from("  こんにちは   部屋  "), "こんにちは 部屋");
        assert_eq!(title_from("一行目\n二行目"), "一行目 二行目");
        assert_eq!(title_from("   "), "");

        let long = "あ".repeat(TITLE_CHARS + 5);
        let cut = title_from(&long);
        assert_eq!(cut.chars().count(), TITLE_CHARS + 1, "the cut plus its mark");
        assert!(cut.ends_with('…'));

        let exact = "い".repeat(TITLE_CHARS);
        assert_eq!(title_from(&exact), exact, "no mark when nothing was cut");
    }

    #[test]
    fn a_torn_line_is_skipped_and_counted_rather_than_failing_the_read() {
        let scratch = Scratch::new();
        let line = r#"{"message_id":"a","speaker":"Lin","content":"読める行","ts":"2026-08-27T10:00:00+09:00"}"#;
        std::fs::write(
            legacy_topic_path(scratch.path(), "alpha"),
            format!("{line}\n{{\"message_id\":\"torn\",\"spea\n"),
        )
        .expect("write");

        let (posts, skipped) = read_posts(scratch.path(), "alpha").expect("read");
        assert_eq!(posts.len(), 1);
        assert_eq!(skipped, 1);
        // Said on every read, as it was while the line was in the file.
        let (_, skipped) = read_posts(scratch.path(), "alpha").expect("read again");
        assert_eq!(skipped, 1);
    }

    /// The fields of a post go in as columns and come back as they went in:
    /// the optional ones absent when absent, the addressees as the list.
    #[test]
    fn a_post_reads_back_as_it_was_appended() {
        let scratch = Scratch::new();
        let full = LoggedPost {
            role: Some("admin".to_string()),
            message_id: "m1".to_string(),
            speaker: "Master".to_string(),
            full_name: Some("Original".to_string()),
            account: Some("master".to_string()),
            from_app: true,
            content: "一行目\n二行目".to_string(),
            to: vec!["Lin".to_string(), "Lay".to_string()],
            ts: "2026-12-08T10:00:00+09:00".to_string(),
        };
        let bare = LoggedPost {
            role: None,
            message_id: "m2".to_string(),
            speaker: "Lin".to_string(),
            full_name: None,
            account: None,
            from_app: false,
            content: "x".to_string(),
            to: Vec::new(),
            ts: "2026-12-08T10:00:01+09:00".to_string(),
        };

        assert!(append(scratch.path(), "t", &full).expect("append"), "the first post");
        assert!(!append(scratch.path(), "t", &bare).expect("append"), "not the first");

        let (posts, skipped) = read_posts(scratch.path(), "t").expect("read");
        assert_eq!(skipped, 0);
        let as_json = |post: &LoggedPost| serde_json::to_value(post).expect("serialize");
        assert_eq!(as_json(&posts[0]), as_json(&full));
        assert_eq!(as_json(&posts[1]), as_json(&bare));
        assert!(topic_path(scratch.path(), "t").is_file());
        assert!(!legacy_topic_path(scratch.path(), "t").exists(), "nothing is written as JSON lines");
    }

    /// A topic's old `.jsonl` is carried into its SQLite file on the first read
    /// of the index, and set aside unchanged rather than deleted (#687).
    #[test]
    fn an_old_jsonl_is_carried_in_and_set_aside_unchanged() {
        let scratch = Scratch::new();
        let one = r#"{"message_id":"a","speaker":"Lin","content":"最初の一言","ts":"2026-08-27T10:00:00+09:00"}"#;
        let two = r#"{"message_id":"b","speaker":"Lay","content":"二番目","to":"Claude Lin","ts":"2026-08-27T10:01:00+09:00"}"#;
        let original = format!("{one}\n{two}\n");
        std::fs::write(legacy_topic_path(scratch.path(), "alpha"), &original).expect("write");

        let (index, needs_write) = read(scratch.path(), NOW).expect("read");
        assert!(needs_write);
        let topic = index.find("alpha").expect("adopted");
        assert_eq!(topic.title, "最初の一言");
        assert_eq!(topic.created_at, "2026-08-27T10:00:00+09:00");

        assert!(!legacy_topic_path(scratch.path(), "alpha").exists());
        assert_eq!(
            std::fs::read_to_string(archived_legacy_path(scratch.path(), "alpha")).expect("archived"),
            original,
        );
        let (posts, skipped) = read_posts(scratch.path(), "alpha").expect("read");
        assert_eq!(skipped, 0);
        let ids: Vec<&str> = posts.iter().map(|post| post.message_id.as_str()).collect();
        assert_eq!(ids, ["a", "b"]);
        assert_eq!(posts[1].to, ["Claude Lin"]);

        // The set-aside file is not a topic, and is not carried in again.
        let (index, _) = read(scratch.path(), NOW).expect("read again");
        assert_eq!(index.topics.len(), 1);
        assert_eq!(read_posts(scratch.path(), "alpha").expect("read").0.len(), 2);
    }

    /// Whatever reaches a topic first carries its `.jsonl` in, so a post
    /// appended before the index was read still comes after the old posts.
    #[test]
    fn an_append_to_a_topic_with_an_old_jsonl_comes_after_its_posts() {
        let scratch = Scratch::new();
        let old = r#"{"message_id":"old","speaker":"Lin","content":"前","ts":"2026-08-27T10:00:00+09:00"}"#;
        std::fs::write(legacy_topic_path(scratch.path(), "alpha"), format!("{old}\n")).expect("write");
        assert!(has_posts(scratch.path(), "alpha"), "a jsonl not carried in yet has posts");

        put_topic(scratch.path(), "alpha", "後", NOW);

        let (posts, _) = read_posts(scratch.path(), "alpha").expect("read");
        let contents: Vec<&str> = posts.iter().map(|post| post.content.as_str()).collect();
        assert_eq!(contents, ["前", "後"]);
        assert!(has_posts(scratch.path(), "alpha"));
    }

    /// A run that ended after the rows were committed and before the `.jsonl`
    /// was moved leaves both; the next call moves the file and does not put
    /// the posts in twice.
    #[test]
    fn a_jsonl_left_after_its_rows_went_in_is_only_set_aside() {
        let scratch = Scratch::new();
        let line = r#"{"message_id":"a","speaker":"Lin","content":"一度だけ","ts":"2026-08-27T10:00:00+09:00"}"#;
        std::fs::write(legacy_topic_path(scratch.path(), "alpha"), format!("{line}\n")).expect("write");
        import_legacy(scratch.path(), "alpha").expect("import");
        std::fs::copy(
            archived_legacy_path(scratch.path(), "alpha"),
            legacy_topic_path(scratch.path(), "alpha"),
        )
        .expect("put it back");

        let (posts, _) = read_posts(scratch.path(), "alpha").expect("read");
        assert_eq!(posts.len(), 1, "the posts are in once");
        assert!(!legacy_topic_path(scratch.path(), "alpha").exists());
        assert!(scratch.path().join(LEGACY_ARCHIVE_DIR).join("alpha (2).jsonl").is_file());
    }

    /// Deleting a topic takes its SQLite file, a `.jsonl` not carried in yet,
    /// and the `.jsonl` set aside; none of them brings the topic back.
    #[test]
    fn deleting_takes_the_sqlite_file_and_every_old_jsonl() {
        let scratch = Scratch::new();
        let line = r#"{"message_id":"a","speaker":"Lin","content":"消す","ts":"2026-08-27T10:00:00+09:00"}"#;
        std::fs::write(legacy_topic_path(scratch.path(), "alpha"), format!("{line}\n")).expect("write");
        let mut index = read_now(scratch.path());
        assert!(archived_legacy_path(scratch.path(), "alpha").is_file());
        put_topic(scratch.path(), "alpha", "後から", NOW);
        // A second `.jsonl` for the same topic, as a crash would leave one.
        std::fs::write(legacy_topic_path(scratch.path(), "alpha"), format!("{line}\n")).expect("write");
        // And one for a topic nothing has read yet.
        std::fs::write(legacy_topic_path(scratch.path(), "beta"), format!("{line}\n")).expect("write");

        delete(scratch.path(), &mut index, "alpha").expect("delete");
        delete(scratch.path(), &mut index, "beta").expect("delete");
        write(scratch.path(), &index).expect("write");

        for id in ["alpha", "beta"] {
            assert!(!topic_path(scratch.path(), id).exists());
            assert!(!legacy_topic_path(scratch.path(), id).exists());
            assert!(!archived_legacy_path(scratch.path(), id).exists());
        }
        let left: Vec<_> = std::fs::read_dir(scratch.path())
            .expect("dir")
            .flatten()
            .map(|entry| entry.file_name())
            .filter(|name| name != INDEX_FILE && name != LEGACY_ARCHIVE_DIR)
            .collect();
        assert!(left.is_empty(), "{left:?}");
        assert!(read_now(scratch.path()).topics.is_empty());
    }

    /// A line written before `account` existed carries none, and reads as
    /// declaring none; a line carrying one hands it back. A line with none is
    /// written without the key, the way `to` is (#193).
    #[test]
    fn the_account_is_read_back_when_written_and_absent_when_not() {
        let scratch = Scratch::new();
        let path = legacy_topic_path(scratch.path(), "t");
        let before = r#"{"message_id":"a","speaker":"webhook","content":"x","ts":"2026-09-27T00:00:00Z"}"#;
        let after = r#"{"message_id":"b","speaker":"github-webhook-mcp","full_name":"Original Webhook", "account":"mcp-github-webhook-mcp","content":"y","ts":"2026-09-28T00:00:00Z"}"#;
        std::fs::write(&path, format!("{before}
{after}
")).expect("write");

        let (posts, skipped) = read_posts(scratch.path(), "t").expect("read");
        assert_eq!(skipped, 0);
        assert_eq!(posts[0].account, None);
        assert_eq!(posts[0].full_name, None);
        assert_eq!(posts[1].full_name.as_deref(), Some("Original Webhook"));
        assert!(serde_json::to_string(&posts[1]).unwrap().contains("Original Webhook"));
        assert_eq!(posts[1].account.as_deref(), Some("mcp-github-webhook-mcp"));

        let line = serde_json::to_string(&posts[0]).expect("serialize");
        assert!(!line.contains("account"), "{line}");
    }

    /// The app's own post is read back as the app's, so the screen draws the
    /// app's icon on it as it did live; every other line, and every line
    /// written before the field existed, reads as not. False is written
    /// without the key (#340).
    #[test]
    fn the_app_s_own_post_is_read_back_as_the_app_s() {
        let scratch = Scratch::new();
        let path = legacy_topic_path(scratch.path(), "t");
        let before = r#"{"message_id":"a","speaker":"Pullcept","content":"x","ts":"2026-10-07T00:00:00Z"}"#;
        let after = r#"{"message_id":"b","speaker":"Pullcept","from_app":true,"content":"y","ts":"2026-10-08T00:00:00Z"}"#;
        std::fs::write(&path, format!("{before}\n{after}\n")).expect("write");

        let (posts, skipped) = read_posts(scratch.path(), "t").expect("read");
        assert_eq!(skipped, 0);
        assert!(!posts[0].from_app, "a line without the key is not the app's");
        assert!(posts[1].from_app);

        let line = serde_json::to_string(&posts[0]).expect("serialize");
        assert!(!line.contains("from_app"), "{line}");
        let line = serde_json::to_string(&posts[1]).expect("serialize");
        assert!(line.contains(r#""from_app":true"#), "{line}");
    }

    /// A line written while a post had one addressee carries it as a string,
    /// and reads back as a list of that one name; nothing rewrites the file.
    /// A line written since carries a list, and a post to the room carries no
    /// key at all (#204).
    #[test]
    fn a_single_addressee_written_before_the_list_reads_as_a_list_of_one() {
        let scratch = Scratch::new();
        let path = legacy_topic_path(scratch.path(), "t");
        let one = r#"{"message_id":"a","speaker":"Master","content":"x","to":"Claude Lay","ts":"2026-09-27T00:00:00Z"}"#;
        let many = r#"{"message_id":"b","speaker":"Master","content":"y","to":["Claude Lay","Claude Lin"],"ts":"2026-09-28T00:00:00Z"}"#;
        let room = r#"{"message_id":"c","speaker":"Master","content":"z","ts":"2026-09-28T00:00:01Z"}"#;
        let null = r#"{"message_id":"d","speaker":"Master","content":"w","to":null,"ts":"2026-09-28T00:00:02Z"}"#;
        std::fs::write(&path, [one, many, room, null].join("
")).expect("write");

        let (posts, skipped) = read_posts(scratch.path(), "t").expect("read");
        assert_eq!(skipped, 0);
        assert_eq!(posts[0].to, ["Claude Lay"]);
        assert_eq!(posts[1].to, ["Claude Lay", "Claude Lin"]);
        assert!(posts[2].to.is_empty());
        assert!(posts[3].to.is_empty());

        let written: Vec<String> = posts
            .iter()
            .map(|post| serde_json::to_string(post).expect("serialize"))
            .collect();
        assert!(written[0].contains(r#""to":["Claude Lay"]"#), "{}", written[0]);
        assert!(written[1].contains(r#""to":["Claude Lay","Claude Lin"]"#), "{}", written[1]);
        assert!(!written[2].contains("\"to\""), "{}", written[2]);
    }

    /// What reaches the session as a path is the name the file was saved under,
    /// so a name is made into one the text carries unchanged (#223).
    #[test]
    fn an_attachment_name_keeps_what_reads_and_drops_what_would_break_the_path() {
        assert_eq!(attachment_name("image.png"), "image.png");
        assert_eq!(attachment_name("設計メモ 2026.pdf"), "設計メモ 2026.pdf");
        // A path is cut to its last part, either separator.
        assert_eq!(attachment_name(r"C:\Users\x\a.txt"), "a.txt");
        assert_eq!(attachment_name("dir/b.txt"), "b.txt");
        // What Windows refuses, control characters, and the room's `@`.
        assert_eq!(attachment_name("a<b>c:d\"e|f?g*.txt"), "a_b_c_d_e_f_g_.txt");
        assert_eq!(attachment_name("line\nbreak\r.txt"), "line_break_.txt");
        assert_eq!(attachment_name("memo @Lin.txt"), "memo _Lin.txt");
        assert_eq!(attachment_name("memo ＠Lin.txt"), "memo _Lin.txt");
        // Trailing dots and spaces are what Windows trims; nothing is "file".
        assert_eq!(attachment_name("note. . "), "note");
        assert_eq!(attachment_name(""), "file");
        assert_eq!(attachment_name(" .. "), "file");
        // Device names, with or without an extension, and only whole ones.
        assert_eq!(attachment_name("con"), "_con");
        assert_eq!(attachment_name("NUL.txt"), "_NUL.txt");
        assert_eq!(attachment_name("com1.log"), "_com1.log");
        assert_eq!(attachment_name("console.txt"), "console.txt");
        assert_eq!(attachment_name("com10.txt"), "com10.txt");
    }

    /// A long name is cut, and the extension survives the cut.
    #[test]
    fn a_long_attachment_name_is_cut_with_its_extension_kept() {
        let long = format!("{}.png", "あ".repeat(200));
        let cut = attachment_name(&long);
        assert_eq!(cut.chars().count(), ATTACHMENT_NAME_CHARS);
        assert!(cut.ends_with(".png"), "{cut}");

        // No extension worth the name: the whole is cut.
        let plain = "x".repeat(200);
        assert_eq!(attachment_name(&plain).chars().count(), ATTACHMENT_NAME_CHARS);
    }

    /// Saved under its own name, and a second file of that name in the topic
    /// is numbered rather than written over the first.
    #[test]
    fn a_second_attachment_of_one_name_is_numbered_and_the_first_is_kept() {
        let scratch = Scratch::new();
        let topic = Uuid::new_v4().to_string();

        let first = save_attachment(scratch.path(), &topic, "image.png", &mut &b"one"[..])
            .expect("first");
        let second = save_attachment(scratch.path(), &topic, "image.png", &mut &b"two"[..])
            .expect("second");
        let bare = save_attachment(scratch.path(), &topic, "README", &mut &b"r"[..]).expect("bare");
        let bare2 = save_attachment(scratch.path(), &topic, "README", &mut &b"r"[..]).expect("bare2");

        let folder = attachments_path(scratch.path(), &topic);
        assert_eq!(first, folder.join("image.png"));
        assert_eq!(second, folder.join("image (2).png"));
        assert_eq!(bare2, folder.join("README (2)"));
        assert_eq!(bare, folder.join("README"));
        assert_eq!(std::fs::read(&first).expect("read"), b"one");
        assert_eq!(std::fs::read(&second).expect("read"), b"two");
    }

    /// An id that is not one file name would put the attachment outside the
    /// topic's folder; nothing is written for it.
    #[test]
    fn an_attachment_to_a_topic_id_with_a_separator_is_refused() {
        let scratch = Scratch::new();
        let result = save_attachment(scratch.path(), "../elsewhere", "a.txt", &mut &b"x"[..]);
        assert!(result.is_err());
        assert!(!scratch.path().join(ATTACHMENTS_DIR).exists());
    }

    /// The attachments live one level down from the topic files, so the scan
    /// that adopts a topic from its file adopts nothing from them.
    #[test]
    fn attachments_are_not_adopted_as_topics() {
        let scratch = Scratch::new();
        let topic = Uuid::new_v4().to_string();
        put_topic(scratch.path(), &topic, "hello", NOW);
        save_attachment(scratch.path(), &topic, "a.jsonl", &mut &b"{}"[..]).expect("save");

        let (index, _) = read(scratch.path(), NOW).expect("read");
        assert_eq!(index.topics.len(), 1);
        assert_eq!(index.topics[0].topic_id, topic);
    }

    /// Deleting a topic takes its attachments, and leaves another topic's.
    #[test]
    fn deleting_a_topic_takes_its_attachments_and_only_its_own() {
        let scratch = Scratch::new();
        let gone = Uuid::new_v4().to_string();
        let kept = Uuid::new_v4().to_string();
        put_topic(scratch.path(), &gone, "hello", NOW);
        put_topic(scratch.path(), &kept, "hello", NOW);
        save_attachment(scratch.path(), &gone, "a.png", &mut &b"x"[..]).expect("save");
        let other = save_attachment(scratch.path(), &kept, "a.png", &mut &b"y"[..]).expect("save");

        let (mut index, _) = read(scratch.path(), NOW).expect("read");
        delete(scratch.path(), &mut index, &gone).expect("delete");

        assert!(!attachments_path(scratch.path(), &gone).exists());
        assert!(other.exists());
        assert!(index.find(&gone).is_none());
    }

    /// Deleting a topic takes its mailboxes, and leaves another topic's.
    #[test]
    fn deleting_a_topic_takes_its_mailboxes_and_only_its_own() {
        let scratch = Scratch::new();
        let gone = Uuid::new_v4().to_string();
        let kept = Uuid::new_v4().to_string();
        put_topic(scratch.path(), &gone, "hello", NOW);
        put_topic(scratch.path(), &kept, "hello", NOW);
        std::fs::create_dir_all(scratch.path().join(MAILBOXES_DIR)).expect("dir");
        std::fs::write(mailboxes_path(scratch.path(), &gone), r#"{"luna":[],"legacy":["a"]}"#).expect("write");
        let kept_marks = r#"{"luna":[],"legacy":["b"]}"#;
        std::fs::write(mailboxes_path(scratch.path(), &kept), kept_marks).expect("write");

        let (mut index, _) = read(scratch.path(), NOW).expect("read");
        assert_eq!(index.topics.len(), 2, "a mailbox is not adopted as a topic");
        delete(scratch.path(), &mut index, &gone).expect("delete");

        assert!(!mailboxes_path(scratch.path(), &gone).exists());
        assert_eq!(std::fs::read_to_string(mailboxes_path(scratch.path(), &kept)).unwrap(), kept_marks);
    }

    /// What was saved under a topic is read back for the screen, and through
    /// the path the post carries (#318).
    #[test]
    fn a_saved_attachment_reads_back() {
        let scratch = Scratch::new();
        let topic = Uuid::new_v4().to_string();
        let saved = save_attachment(scratch.path(), &topic, "image.png", &mut &b"png"[..])
            .expect("save");
        assert_eq!(read_attachment(scratch.path(), &saved).expect("read"), b"png");
    }

    /// A path a post names that is not under the attachments folder is not
    /// read, however it is spelled: outright elsewhere, climbing out with `..`,
    /// the folder itself, a topic's folder, or relative.
    #[test]
    fn a_path_outside_the_attachments_is_refused() {
        let scratch = Scratch::new();
        let topic = Uuid::new_v4().to_string();
        let saved = save_attachment(scratch.path(), &topic, "a.txt", &mut &b"a"[..]).expect("save");
        let secret = scratch.path().join("secret.txt");
        std::fs::write(&secret, b"secret").expect("write");
        let climbing = attachments_path(scratch.path(), &topic).join("..").join("..").join("secret.txt");
        let folder = attachments_path(scratch.path(), &topic);

        for path in [
            secret.clone(),
            climbing,
            scratch.path().join(ATTACHMENTS_DIR),
            folder,
            PathBuf::from("a.txt"),
        ] {
            assert!(read_attachment(scratch.path(), &path).is_err(), "{path:?} was read");
        }
        assert!(read_attachment(scratch.path(), &saved).is_ok());
    }

    /// A file one folder further down than a topic's is not one of its
    /// attachments; nothing the app saves sits there.
    #[test]
    fn a_file_deeper_than_a_topic_folder_is_refused() {
        let scratch = Scratch::new();
        let deeper = attachments_path(scratch.path(), "t").join("inner");
        std::fs::create_dir_all(&deeper).expect("dir");
        std::fs::write(deeper.join("a.txt"), b"a").expect("write");
        assert!(read_attachment(scratch.path(), &deeper.join("a.txt")).is_err());
    }

    /// A junction inside the attachments folder that leads out of it is not a
    /// way out: the path resolves to where the junction goes, and that is
    /// outside. Made with `mklink /J`, which needs no privilege; skipped where
    /// it cannot be made.
    #[cfg(windows)]
    #[test]
    fn a_junction_out_of_the_attachments_is_refused() {
        let scratch = Scratch::new();
        let outside = scratch.path().join("outside");
        std::fs::create_dir_all(&outside).expect("dir");
        std::fs::write(outside.join("secret.png"), b"secret").expect("write");
        std::fs::create_dir_all(scratch.path().join(ATTACHMENTS_DIR)).expect("dir");
        let junction = attachments_path(scratch.path(), "t");
        let made = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(&junction)
            .arg(&outside)
            .output()
            .map(|out| out.status.success())
            .unwrap_or(false);
        if !made {
            eprintln!("skipped: mklink /J was not available");
            return;
        }
        let result = read_attachment(scratch.path(), &junction.join("secret.png"));
        std::fs::remove_dir(&junction).ok();
        assert!(result.is_err());
    }

    /// A symlink inside a topic's folder that names a file outside resolves
    /// to that file, and is refused. Skipped where a symlink cannot be made
    /// (Windows without the privilege).
    #[test]
    fn a_symlink_out_of_the_attachments_is_refused() {
        let scratch = Scratch::new();
        let secret = scratch.path().join("secret.png");
        std::fs::write(&secret, b"secret").expect("write");
        let folder = attachments_path(scratch.path(), "t");
        std::fs::create_dir_all(&folder).expect("dir");
        let link = folder.join("link.png");
        #[cfg(windows)]
        let made = std::os::windows::fs::symlink_file(&secret, &link).is_ok();
        #[cfg(unix)]
        let made = std::os::unix::fs::symlink(&secret, &link).is_ok();
        if !made {
            eprintln!("skipped: a symlink could not be made");
            return;
        }
        assert!(read_attachment(scratch.path(), &link).is_err());
    }

    /// A topic nothing was attached to has no folder, and deleting it is not a
    /// failure for that.
    #[test]
    fn deleting_a_topic_with_no_attachments_succeeds() {
        let scratch = Scratch::new();
        let topic = Uuid::new_v4().to_string();
        put_topic(scratch.path(), &topic, "hello", NOW);
        let (mut index, _) = read(scratch.path(), NOW).expect("read");
        delete(scratch.path(), &mut index, &topic).expect("delete");
        assert!(index.find(&topic).is_none());
    }

    /// room-log R-8 (#673): a topic's log keeps everything said in it. No
    /// count rolls it over into a second file or drops its oldest rows.
    #[test]
    fn a_long_topic_keeps_every_post_in_one_file() {
        let scratch = Scratch::new();
        // More than the floor's 512-post window, which the log does not share.
        const POSTS: usize = 600;
        for n in 0..POSTS {
            let post = LoggedPost {
                role: None,
                message_id: format!("m-{n}"),
                speaker: "Lin".to_string(),
                full_name: None,
                account: None,
                from_app: false,
                content: format!("post {n}"),
                to: Vec::new(),
                ts: NOW.to_string(),
            };
            append(scratch.path(), "long", &post).expect("append");
        }
        let (posts, skipped) = read_posts(scratch.path(), "long").expect("read");
        assert_eq!(skipped, 0);
        assert_eq!(posts.len(), POSTS);
        assert_eq!(posts.first().unwrap().message_id, "m-0");
        assert_eq!(posts.last().unwrap().message_id, format!("m-{}", POSTS - 1));

        let files: Vec<String> = std::fs::read_dir(scratch.path())
            .expect("read dir")
            .map(|entry| entry.expect("entry").file_name().to_string_lossy().into_owned())
            .filter(|name| !name.ends_with("-wal") && !name.ends_with("-shm") && !name.ends_with("-journal"))
            .collect();
        assert_eq!(files, ["long.sqlite"], "one file per topic, never rotated");
    }

    /// room-attachments R-6 (#673): a file of 32 MiB is handed to the screen,
    /// and one byte more is refused so the screen draws the chip instead.
    #[test]
    fn an_attachment_over_32_mib_is_not_handed_to_the_screen() {
        let scratch = Scratch::new();
        let topic = Uuid::new_v4().to_string();
        let at_bound = save_attachment(scratch.path(), &topic, "at.png", &mut &b""[..]).expect("save");
        let over = save_attachment(scratch.path(), &topic, "over.png", &mut &b""[..]).expect("save");
        assert_eq!(ATTACHMENT_VIEW_MAX_BYTES, 32 * 1024 * 1024);
        std::fs::OpenOptions::new().write(true).open(&at_bound).unwrap().set_len(ATTACHMENT_VIEW_MAX_BYTES).unwrap();
        std::fs::OpenOptions::new().write(true).open(&over).unwrap().set_len(ATTACHMENT_VIEW_MAX_BYTES + 1).unwrap();
        assert_eq!(read_attachment(scratch.path(), &at_bound).expect("at the bound").len() as u64, ATTACHMENT_VIEW_MAX_BYTES);
        assert!(read_attachment(scratch.path(), &over).is_err());
    }

    fn said(content: &str) -> LoggedPost {
        LoggedPost {
            role: None,
            message_id: Uuid::new_v4().to_string(),
            speaker: "Lin".to_string(),
            full_name: None,
            account: None,
            from_app: false,
            content: content.to_string(),
            to: Vec::new(),
            ts: NOW.to_string(),
        }
    }

    /// topics R-16 (#783): Japanese inside a sentence, ASCII in either case,
    /// the newest first and the rest counted.
    #[test]
    fn a_search_finds_a_phrase_anywhere_newest_first_and_counts_the_rest() {
        let scratch = Scratch::new();
        let mut last = String::new();
        for content in ["過去の話を検索したい", "関係ない", "Webhook の検索", "検索、三つめ"] {
            let post = said(content);
            append(scratch.path(), "alpha", &post).expect("append");
            last = post.message_id;
        }
        let (count, found) = search(scratch.path(), "alpha", "検索", 2).expect("search");
        assert_eq!(count, 3);
        let texts: Vec<_> = found.iter().map(|one| format!("{}[{}]{}", one.before, one.hit, one.after)).collect();
        assert_eq!(texts, ["[検索]、三つめ", "Webhook の[検索]"]);
        assert_eq!((found[0].speaker.as_str(), found[0].ts.as_str()), ("Lin", NOW));
        assert_eq!(found[0].message_id, last, "topics R-17: the post is named by its id");

        let (count, found) = search(scratch.path(), "alpha", "wEBHOOK", 3).expect("search");
        assert_eq!((count, found[0].hit.as_str()), (1, "Webhook"), "as the post has it");
        assert_eq!(search(scratch.path(), "alpha", "無い語", 3), Ok((0, Vec::new())));
        assert_eq!(search(scratch.path(), "alpha", "", 3), Ok((0, Vec::new())));
        assert_eq!(search(scratch.path(), "nobody-spoke", "検索", 3), Ok((0, Vec::new())));
    }

    /// topics R-16 (#783): the characters `LIKE` gives a meaning to are
    /// characters.
    #[test]
    fn a_search_takes_wildcards_as_characters() {
        let scratch = Scratch::new();
        for content in ["100% です", "100 です", "a_b", "axb", r"C:\dir", "C:/dir"] {
            append(scratch.path(), "alpha", &said(content)).expect("append");
        }
        for (phrase, only) in [("0%", "100% です"), ("a_b", "a_b"), (r":\d", r"C:\dir"), ("%", "100% です")] {
            let (count, found) = search(scratch.path(), "alpha", phrase, 9).expect("search");
            assert_eq!(count, 1, "{phrase}");
            assert_eq!(format!("{}{}{}", found[0].before, found[0].hit, found[0].after), only);
        }
    }

    #[test]
    fn an_excerpt_is_cut_on_both_sides_of_the_phrase() {
        let long = format!("{}語{}", "前".repeat(40), "後".repeat(90));
        let (before, hit, after) = excerpt(&long, "語");
        assert_eq!(before, format!("…{}", "前".repeat(FOUND_BEFORE_CHARS)));
        assert_eq!(hit, "語");
        assert_eq!(after, format!("{}…", "後".repeat(FOUND_AFTER_CHARS)));
        let exact = format!("{}語{}", "前".repeat(FOUND_BEFORE_CHARS), "後".repeat(FOUND_AFTER_CHARS));
        let (before, _, after) = excerpt(&exact, "語");
        assert!(!before.contains('…') && !after.contains('…'), "nothing was cut");
    }

    /// topics R-16 (#783): a file that cannot be read is not a topic with
    /// nothing found, and a deleted topic has nothing to find.
    #[test]
    fn a_search_tells_an_unreadable_file_from_nothing_found() {
        let scratch = Scratch::new();
        std::fs::write(topic_path(scratch.path(), "broken"), "これは SQLite ではない".repeat(200)).expect("write");
        assert!(search(scratch.path(), "broken", "語", 3).is_err());

        put_topic(scratch.path(), "gone", "消す話", NOW);
        let mut index = read_now(scratch.path());
        delete(scratch.path(), &mut index, "gone").expect("delete");
        assert_eq!(search(scratch.path(), "gone", "消す", 3), Ok((0, Vec::new())));
    }

    /// A topic's first post goes in while the topic is being read (#762), and
    /// so do the ones after it, in order.
    #[test]
    fn the_first_posts_of_a_topic_go_in_while_it_is_read() {
        use std::sync::atomic::{AtomicBool, Ordering};
        let scratch = Scratch::new();
        let mut failures = Vec::new();
        for n in 0..60 {
            let topic = format!("topic-{n}");
            let done = AtomicBool::new(false);
            let start = std::sync::Barrier::new(4);
            std::thread::scope(|scope| {
                let readers: Vec<_> = (0..3)
                    .map(|_| {
                        scope.spawn(|| {
                            start.wait();
                            let mut failed = Vec::new();
                            while !done.load(Ordering::Relaxed) {
                                failed.extend(read_posts(scratch.path(), &topic).err());
                                failed.extend(summary(scratch.path(), &topic).err());
                                failed.extend(search(scratch.path(), &topic, "o", 3).err());
                            }
                            failed
                        })
                    })
                    .collect();
                start.wait();
                for (content, first) in [("one", true), ("two", false), ("three", false)] {
                    match append(scratch.path(), &topic, &said(content)) {
                        Ok(answer) if answer == first => {}
                        other => failures.push(format!("{topic} append {content}: {other:?}")),
                    }
                }
                done.store(true, Ordering::Relaxed);
                for reader in readers {
                    for e in reader.join().expect("reader") {
                        failures.push(format!("{topic} read: {e}"));
                    }
                }
            });
            let (posts, _) = read_posts(scratch.path(), &topic).expect("read");
            let contents: Vec<_> = posts.iter().map(|post| post.content.as_str()).collect();
            if contents != ["one", "two", "three"] {
                failures.push(format!("{topic} holds {contents:?}"));
            }
        }
        assert!(failures.is_empty(), "{} failures: {failures:#?}", failures.len());
    }

    /// A connection that has run `sql` on a topic's file before the file was
    /// switched to write-ahead logging, and is in the way of the switch.
    fn in_the_way(dir: &Path, topic_id: &str, sql: &str) -> rusqlite::Connection {
        let conn = rusqlite::Connection::open(topic_path(dir, topic_id)).expect("open");
        conn.execute_batch(SCHEMA).expect("schema");
        conn.execute_batch(sql).expect("get in the way");
        conn
    }

    /// The write is the case SQLite does not wait for by itself (#762).
    #[test]
    fn a_post_waits_for_what_is_in_the_way_of_the_switch() {
        for sql in ["BEGIN; SELECT COUNT(*) FROM posts;", "BEGIN IMMEDIATE;"] {
            let scratch = Scratch::new();
            let held = in_the_way(scratch.path(), "alpha", sql);
            std::thread::scope(|scope| {
                let write = scope.spawn(|| append(scratch.path(), "alpha", &said("one")));
                std::thread::sleep(std::time::Duration::from_millis(300));
                held.execute_batch("COMMIT").expect("let go");
                assert_eq!(write.join().expect("writer"), Ok(true), "{sql}");
            });
        }
    }

    #[test]
    fn a_post_that_cannot_be_written_in_time_is_answered_as_a_failure() {
        let scratch = Scratch::new();
        let held = in_the_way(scratch.path(), "alpha", "BEGIN IMMEDIATE;");
        let begun = std::time::Instant::now();
        let written = append(scratch.path(), "alpha", &said("one"));
        let waited = begun.elapsed();
        assert!(written.is_err_and(|e| e.contains("locked")));
        assert!(waited >= LOCK_WAIT && waited < LOCK_WAIT * 2, "waited {waited:?}");
        held.execute_batch("COMMIT").expect("let go");
        assert_eq!(append(scratch.path(), "alpha", &said("two")), Ok(true));
    }

    /// Reading is not a write: a file its first write has only begun to make is
    /// an empty topic, and is left as it was.
    #[test]
    fn reading_a_file_with_no_tables_yet_prepares_nothing() {
        let scratch = Scratch::new();
        let path = topic_path(scratch.path(), "alpha");
        std::fs::write(&path, b"").expect("empty file");
        let (posts, skipped) = read_posts(scratch.path(), "alpha").expect("read");
        assert!(posts.is_empty() && skipped == 0);
        assert_eq!(summary(scratch.path(), "alpha"), Ok((0, None)));
        assert!(!has_posts(scratch.path(), "alpha"));
        assert_eq!(std::fs::metadata(&path).expect("still there").len(), 0);
    }
}
