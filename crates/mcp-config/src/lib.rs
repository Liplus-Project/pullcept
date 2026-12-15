//! Registering the room sidecar in a project's `.mcp.json`, and the flag
//! guard that keeps a launched session reading its terminal as its input.
//!
//! Both are conditions the round trip does not survive without (see
//! `docs/0-requirements.md`):
//!
//!   - The sidecar must be registered **by name**, and approved by that name
//!     on the line (`settings_launch_args`), or the session has no
//!     `say_to_room` to answer through.
//!   - The launch must stay interactive. Every post reaches a session typed
//!     into its terminal (#195), so a flag that stops the CLI reading its
//!     terminal as the input box leaves the session deaf to the room.
//!   - The launch must name the room registrations it is **not**, in
//!     `--settings`. The CLI starts every enabled server in the file, and a
//!     shared working directory holds one per account (#103).
//!
//! No channel flag is put on the line. The room stopped pushing posts through
//! `notifications/claude/channel` (#195), so the sidecar declares no channel
//! and `--dangerously-load-development-channels` has nothing of the room's to
//! load. A person's own line may still name one for a server of theirs; it is
//! theirs and is left as they wrote it.
//!
//! What the app knows about the CLI itself is here too, and it is one type:
//! `Cli`, which answers how a session id is handed over, how a session is
//! resumed, whether the CLI reports itself through `--settings`, and where the
//! conversation under an id is kept. Every answer is a `match` on that enum, so
//! a second CLI is a second arm in each rather than a search through the app for
//! what assumed the first one (#131, decision 3; #156).
//!
//! This crate holds no tauri: it writes into the user's own project directory,
//! which is the part of Pullcept that most needs test coverage, and a test
//! binary linking the tauri tree does not load on the GNU target.

use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};
pub mod claude_limit;
pub mod claude_notice;
pub mod claude_resume;
pub mod codex;
pub mod heartbeat;
pub mod hook_activity;
pub mod mcp_observer;
pub mod permission_prompt;
pub mod prompt_hold;
pub mod room_status;
pub mod session_control;
pub mod status_projection;
pub mod usage;
pub mod work_status;

/// Prefix of the name the sidecar is registered under in `.mcp.json`.
///
/// The full name is per account and room (`server_name_for`), not one fixed key. Two
/// sessions pointed at the same working directory write into the same file, and
/// a single key means the second launch overwrites the first one's name, hue
/// and room address — the identity the first session was launched with is gone
/// while that session is still running (#40).
pub const SERVER_PREFIX: &str = "pullcept-room";

/// The `.mcp.json` key, and the `server:<name>` tag, for one account in one room.
///
/// A function of the account id and the room id, and of nothing else. The id is
/// what an account is; the name is an attribute of it, and a key derived from
/// the name moved every time the name was edited — the registration a running
/// session was launched against would be orphaned under the old key while the
/// CLI holding that session still names the old tag on its command line (#53).
/// Deriving from the id makes a rename cost nothing, which is what makes the
/// name editable at all.
///
/// **The room is in the key because one account may be in several rooms at
/// once (#141, decision 4).** A room is a topic, and a session started in one
/// topic keeps running while another topic is opened and the same account is
/// started there too (decisions 2 and 3). Both launches write into the account's
/// working directory, and under a key of the account alone the second would
/// overwrite the first one's entry — its room id among it — while that session
/// is still running, which is #40 again one axis over. Keeping the key per
/// room is also what leaves the dead-entry sweep unchanged: every room of one
/// run shares the one address (`survives_registration`), so the entries of the
/// other rooms carry the live address and stay, and nothing there has to learn
/// which rooms still exist.
///
/// Per account and room rather than per launch: relaunching one account into a
/// room it was in reuses its entry, rather than growing the user's file by one
/// key per launch.
///
/// The slug half is legibility and the hash half is what makes the key total.
/// The slug is the account's alone: a room id is a uuid, and spelling it out as
/// well would double the key for nothing a reader could use. Which account and
/// which room an entry belongs to is read from `PULLCEPT_AGENT_NAME` and
/// `PULLCEPT_ROOM_ID` in its own env instead. Legibility loses to identity here
/// — a key that reads oddly costs one lookup, and a key that moves is a
/// registration nobody can find.
pub fn server_name_for(account_id: &str, room_id: &str) -> String {
    let slug = slugify(account_id);
    // A separator no id contains, so `("ab", "c")` and `("a", "bc")` are hashed
    // as two different pairs rather than as one concatenation.
    let hash = fnv1a(&format!("{account_id}\n{room_id}"));
    if slug.is_empty() {
        format!("{SERVER_PREFIX}-{hash:08x}")
    } else {
        format!("{SERVER_PREFIX}-{slug}-{hash:08x}")
    }
}

/// Lowercase ASCII alphanumerics, everything else a single separator.
///
/// This rides in a command-line flag (`server:<name>`) as well as in JSON, so
/// it stays inside the character set every shell and console on the way leaves
/// alone. Legibility only — `server_name_for` carries the uniqueness.
fn slugify(text: &str) -> String {
    let mut out = String::new();
    for ch in text.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
        if out.len() >= 24 {
            break;
        }
    }
    out.trim_matches('-').to_string()
}

/// FNV-1a, 32-bit. The same stable-spread hash the frontend derives a hue with;
/// one hash idea in the codebase rather than two.
fn fnv1a(text: &str) -> u32 {
    let mut hash: u32 = 2_166_136_261;
    for byte in text.as_bytes() {
        hash ^= u32::from(*byte);
        hash = hash.wrapping_mul(16_777_619);
    }
    hash
}

/// Flags that stop the CLI reading its terminal as the input box.
///
/// Each one turns the session headless: it reads a prompt from its arguments
/// or a stream rather than from what is typed, and every post the room has
/// for it is typed (#195).
pub const INCOMPATIBLE_FLAGS: &[&str] = &["--print", "--input-format", "--output-format"];

/// What a session launch needs to know about the room it is joining.
#[derive(Debug, Clone)]
pub struct RoomRegistration<'a> {
    /// `ws://127.0.0.1:<port>` of the room socket.
    pub room_url: &'a str,
    /// Bearer token the sidecar must present.
    pub token: &'a str,
    /// Id of the account being launched. The registration key derives from
    /// this, so the entry stays put across a rename of the account.
    ///
    /// It is also handed to the sidecar in the env, so the session can name it
    /// in `hello` and the room can carry it on the seat. Carried, not consulted:
    /// the room decides identity, self-suppression and the `speaker` stamp on
    /// the connection, and an account id changes none of that (#39 / #40 /
    /// #47). What it buys is the screen being able to say which of its accounts
    /// a participant is, without matching on a name (#59).
    pub account_id: &'a str,
    /// Id of the room being joined, which is the topic the launch goes into
    /// (#141, decision 3).
    ///
    /// The other half of the registration key (`server_name_for`), and handed to
    /// the sidecar in the env so it can name the room in `hello`. One socket
    /// serves every room of a run, so the address cannot say which room a
    /// connection is for; the room id is what does.
    pub room_id: &'a str,
    /// Display name this session speaks under. Written into the env for the
    /// sidecar to declare in `hello`, and it is what says whose entry this is
    /// when the file is read by eye. Not the key: see `server_name_for`.
    pub agent_name: &'a str,
    /// Hue this session declared, in oklch degrees, or `None` when it declared
    /// none. Absent rather than a default: the room derives a hue from the name
    /// for an undeclared participant, and a value written here would be a
    /// declaration the person never made.
    pub agent_hue: Option<f64>,
    /// Whether this session is being seated in a topic that already holds posts
    /// it does not have.
    ///
    /// True when both hold: the topic has been spoken in, and this launch did
    /// not go in on the resume line. The boundary is the seat that did not
    /// resume, not the seat whose resume record was dropped — a fresh session
    /// entering a topic that has been talked in is as blind as one whose way
    /// back went, and a flag that caught only the second would cover half of
    /// one state (#133).
    ///
    /// Carried so the manners can say it. The room still pushes nothing: what
    /// crosses is the fact that there is something to pull, never the posts
    /// themselves, and whether to pull stays the session's call.
    pub unseen_history: bool,
    /// How the sidecar is run (`Sidecar`).
    pub sidecar: &'a Sidecar,
}

/// How the sidecar is run (#699): the Node.js program, the TypeScript runner
/// a development tree has, and the entry point.
///
/// Absolute paths, all three, except `node` in a development tree, which is
/// `node` by name the way it always was there. An installed app carries its
/// own Node.js and the sidecar bundled into plain JavaScript, so it has no
/// runner: `node <entry>` rather than `node <runner> <entry>`. Which layout
/// is found is the app's (`session::resolve_sidecar`); what is written from it
/// is here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sidecar {
    /// The Node.js executable.
    pub node: PathBuf,
    /// The TypeScript runner (tsx) in a development tree; `None` for the
    /// bundled sidecar.
    pub runner: Option<PathBuf>,
    /// The entry point: `sidecar/src/index.ts`, or the bundled `index.mjs`.
    pub entry: PathBuf,
}

impl Sidecar {
    /// The same sidecar with every path in its `plain_path` form: what the app
    /// resolves is handed to other processes as this.
    pub fn plain(self) -> Self {
        Sidecar {
            node: plain_path(&self.node),
            runner: self.runner.as_deref().map(plain_path),
            entry: plain_path(&self.entry),
        }
    }

    /// What follows `node` on the line that runs the sidecar.
    pub fn args(&self) -> Vec<String> {
        self.runner
            .iter()
            .chain(std::iter::once(&self.entry))
            .map(|path| plain_path(path).to_string_lossy().to_string())
            .collect()
    }

    /// A script the distribution ships beside the entry point
    /// (`status.mjs`, `codex-session.mjs`, …).
    pub fn beside(&self, name: &str) -> PathBuf {
        plain_path(&self.entry)
            .parent()
            .map_or_else(|| PathBuf::from(name), |dir| dir.join(name))
    }
}

/// `path` without the Windows verbatim prefix (#699): `\\?\C:\…` as
/// `C:\…`, `\\?\UNC\server\share\…` as `\\server\share\…`. Any other
/// path is returned as it is.
///
/// Tauri's resource directory comes through `canonicalize`, which on Windows
/// writes the prefix (tauri-utils 2.11.1, `platform::starting_binary`). Node.js
/// takes a verbatim entry point for a path relative to the drive and stops
/// (`EISDIR: illegal operation on a directory, lstat 'C:'`, measured with the
/// bundled 22.24.0), and the prefix's `?` is no word a shell line carries
/// (`line_word`). Every path the app writes for another process — `.mcp.json`,
/// the status line, Codex's config and hook, `mcp-servers.json`, a spawn — is
/// written in this form.
pub fn plain_path(path: &Path) -> PathBuf {
    let text = path.to_string_lossy();
    if let Some(rest) = text.strip_prefix(r"\\?\UNC\") {
        return PathBuf::from(format!(r"\\{rest}"));
    }
    match text.strip_prefix(r"\\?\") {
        Some(rest)
            if rest.as_bytes().get(1) == Some(&b':')
                && rest.as_bytes()[0].is_ascii_alphabetic() =>
        {
            PathBuf::from(rest)
        }
        _ => path.to_path_buf(),
    }
}

/// Reject a launch whose flags would leave the session unable to hear the room.
///
/// Rejected rather than stripped: a session that launches with the flag quietly
/// removed looks like it worked, and the failure then surfaces as silence.
/// Returns the offending flag.
pub fn reject_incompatible_flags(args: &[String]) -> Result<(), &'static str> {
    for arg in args {
        // `--flag=value` counts; matching the bare flag alone would miss it.
        let head = arg.split('=').next().unwrap_or(arg);
        if let Some(found) = INCOMPATIBLE_FLAGS.iter().find(|flag| **flag == head) {
            return Err(found);
        }
    }
    Ok(())
}

/// The flag that hands a launch its settings, as a path or as JSON.
pub const SETTINGS_FLAG: &str = "--settings";

/// Whether the launch options already declare settings of their own.
///
/// `--settings=<value>` counts, the same way `reject_incompatible_flags` counts
/// it: matching the bare flag alone would miss half the ways of writing it.
pub fn declares_settings(args: &[String]) -> bool {
    declares_flag(args, SETTINGS_FLAG)
}

/// Whether these arguments name `flag`, as `--flag value` or `--flag=value`.
///
/// Both spellings, for the reason `reject_incompatible_flags` reads both:
/// matching the bare word alone would miss half the ways of writing it.
fn declares_flag(args: &[String], flag: &str) -> bool {
    args.iter()
        .any(|arg| arg.split('=').next().unwrap_or(arg) == flag)
}

/// These arguments with `flag`, and the value it carries, taken out.
///
/// `--flag value` loses both words and `--flag=value` loses the one it is. A
/// trailing `--flag` with nothing behind it loses only itself, which is the
/// same rule reaching the end of the line rather than a case of its own.
fn without_flag(args: &[String], flag: &str) -> Vec<String> {
    let mut out = Vec::with_capacity(args.len());
    let mut drop_value = false;
    for arg in args {
        if drop_value {
            drop_value = false;
            continue;
        }
        if arg == flag {
            drop_value = true;
            continue;
        }
        if arg.split_once('=').is_some_and(|(head, _)| head == flag) {
            continue;
        }
        out.push(arg.clone());
    }
    out
}

/// What an account writes where the id of a CLI session goes.
///
/// The one thing every CLI shares here is that the id is decided by this app
/// rather than read back out of the CLI's output. Which flag carries it is the
/// CLI's business, and that business is `Cli`'s below — the placeholder is what
/// the two meet on, so a line carrying it is filled at spawn whether the
/// conventions put it there or a person did (#115, decision 4B; #156).
pub const SESSION_ID_PLACEHOLDER: &str = "{session_id}";

/// A CLI this app knows the conventions of.
///
/// **The conventions are the app's, not the person's** (#156). How a fresh
/// session is handed the id this app minted, how one is resumed, whether the
/// session reports itself through `--settings`, and where the conversation
/// under an id is kept — every one of them is a per-CLI answer, and every one
/// of them used to be either written by hand into an account's launch options
/// or assumed of every launched account alike. A session id that never reached
/// the CLI because nobody typed the flag is what ended that: handing the id
/// over is this app's own doing, so a declaration of it is not the person's to
/// remember.
///
/// What this app tells it about the room before its first turn is a per-CLI
/// answer too, and for the same reason the other four are: the flag that
/// carries it is the CLI's (#147).
///
/// One variant per CLI, and every answer below is a `match` on it: a second CLI
/// is a second arm in each, and the compiler names the ones left unanswered.
/// An account may also name no CLI at all, and that is not a variant here — it
/// is the absence of one (`config::AccountKind::Cli`), and what it means is
/// that this app has established nothing about the command under that account,
/// so it puts nothing of its own on that line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cli {
    /// Claude Code. The original CLI — see the historical 成立条件 in
    /// `docs/0-requirements.md`.
    ClaudeCode,
    CodexCli,
}

impl Cli {
    /// Which CLI a launch command names, or `None` when it names none this app
    /// knows.
    ///
    /// **The one place a kind is inferred, and it runs once**: on an account
    /// saved before the kinds were split, where the command is all that is left
    /// to say what was being launched (#156, 決定4). Everything saved after
    /// that carries a declared kind, for the reason the participant kind is
    /// declared rather than read off the connection — an answer re-derived on
    /// every read is an answer that can change under a session already running
    /// on it.
    ///
    /// The file name without its extension, case-folded: `claude`,
    /// `claude.exe` and an absolute path to either are one answer. Anything
    /// else is `None`, a command that merely contains the word included.
    pub fn of_command(command: &str) -> Option<Cli> {
        let file = command
            .trim()
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or_default();
        let stem = file.rsplit_once('.').map_or(file, |(stem, _)| stem);
        match stem.to_ascii_lowercase().as_str() {
            "claude" => Some(Cli::ClaudeCode),
            "codex" => Some(Cli::CodexCli),
            _ => None,
        }
    }

    /// What this CLI's conventions put on a fresh launch to hand it the session
    /// id this app minted, `{session_id}` and all.
    ///
    /// The placeholder rather than a slot filled in here: it is the same text a
    /// person used to write into their launch options, so one substitution over
    /// the whole line covers both (`substitute_session_id`), and the line drawn
    /// on screen before anything is launched reads the way it always did.
    ///
    /// Empty for a CLI that has no way of being handed one. Such a launch is
    /// given no id at all, which is the state a CLI with no resume of its own
    /// is permanently in.
    pub fn session_id_args(self) -> &'static [&'static str] {
        match self {
            Cli::ClaudeCode => &["--session-id", SESSION_ID_PLACEHOLDER],
            Cli::CodexCli => &[],
        }
    }

    /// The person's own launch options with what this CLI's conventions now put
    /// on the line taken back out (#156).
    ///
    /// The migration's half of the split: the id used to ride a flag written
    /// into the options by hand, and that field is the person's again. Taken
    /// out rather than left for the merge to notice, because the field is read
    /// as what its owner asked for — a convention sitting in it is one the
    /// conventions can no longer change.
    pub fn without_session_id_args(self, base: &[String]) -> Vec<String> {
        match self.session_id_args().first() {
            Some(flag) => without_flag(base, flag),
            None => base.to_vec(),
        }
    }

    /// The whole line that goes back into a session this CLI was already in,
    /// with `{session_id}` where the id goes — or `None` when this CLI has no
    /// way back.
    ///
    /// A whole line rather than options alone, for the reason the account field
    /// it replaces held one: resuming may not be the same invocation, and the
    /// first token is the command.
    ///
    /// `None` is a real state rather than a gap. A seat of that kind starts
    /// fresh into a reopened topic and reads back what it needs through the
    /// room's own pull, which is the second tier of the two-tier answer and not
    /// a failure (#115, decision 4C).
    pub fn resume_command(self) -> Option<&'static str> {
        match self {
            Cli::ClaudeCode => Some("claude --resume {session_id}"),
            Cli::CodexCli => Some("codex resume {session_id}"),
        }
    }

    /// Whether this CLI reports what it is doing through the `statusLine` this
    /// app writes into `--settings` (#155).
    ///
    /// What that key is spelled as is Claude Code's (`status_line_settings`).
    /// A CLI answering false is not one that spells it otherwise — it is one
    /// this app has established nothing about, and the safer side for an
    /// addition is not to add it: what is lost is five values reading `—` and
    /// a row that never says 制限中, since the limit is read off two of those
    /// five (#161), and what a settings key a CLI does not know can cost is the
    /// launch.
    ///
    /// Codex answers false and still reports: it has no status-line command,
    /// and the app reads the same five off its rollout instead (#283,
    /// `codex::status`). Nothing about that touches the launch line.
    pub fn reports_through_settings(self) -> bool {
        match self {
            Cli::ClaudeCode => true,
            Cli::CodexCli => false,
        }
    }

    /// What this CLI is told about the room before its first turn, or `None`
    /// when it cannot be written onto the launch line (#147).
    ///
    /// **The tool is named in full, because a name is what a session can act
    /// on before it has been handed a tool list.** A session woken only by a
    /// room post calls nothing, and the CLI's tool list and the sidecar's own
    /// `instructions` arrive after the first tool call — so a session that
    /// answers a post and stops never learns the room has a tool at all, and
    /// writes its answer to the terminal where nobody reads it (#147, measured
    /// across three sessions, 2026-09-17). The sidecar's text says the same
    /// thing and said it too late then; this says it on the launch line, where
    /// it is there before the first turn. On Claude Code 2.1.283 the
    /// `instructions` were measured arriving before the first post, with no
    /// tool called yet (#195, 2026-09-28), so the rule for reading a post's
    /// label is left to them and is not repeated here.
    ///
    /// **Path-independent, and short.** What it states is that the room is
    /// spoken to through this tool and that terminal output does not reach it —
    /// facts about the room rather than about the channel that delivered the
    /// post, so a room reached some other way does not make this text wrong
    /// (#147, 決定4). Nothing else about how to converse: that is the sidecar's
    /// `instructions`, which every session that calls the tool once has, and a
    /// second copy of it here would be paid for on every launch and would drift
    /// from the first. What this does carry is where those rules are (#301):
    /// the room server's `instructions`, named by its full name, to be
    /// followed once they arrive — they may come only after the server
    /// connects, possibly after the first post, which is why the tool's name
    /// above has to work without them.
    ///
    /// English, because the launch line refuses anything outside ASCII
    /// (`line_safe_text`); a Japanese text would be refused and the seat told
    /// nothing.
    ///
    /// `None` on a text this launch line cannot carry (`line_safe_text`). The
    /// safer side for an addition is not to add it, the way the status line
    /// already does it: the launch still runs, and what is lost is the state
    /// this exists to prevent rather than the session.
    pub fn room_system_prompt(self, server_name: &str) -> Option<String> {
        // One text for both kinds (#301): Codex seats are handed it as part of
        // their `developerInstructions` (`codex::app_server::developer_instructions`),
        // Claude seats on `--append-system-prompt`. Only the carrier differs.
        let text = format!(
            "You are a participant in a Pullcept room. Terminal output \
             does not reach the room. The only way to be heard there is \
             the tool mcp__{server_name}__say_to_room. Call it by that \
             full name even before any tool list has arrived. The \
             detailed rules of the room are in the instructions of the \
             room MCP server mcp__{server_name}. Follow them once they \
             arrive."
        );
        line_safe_text(&text).then_some(text)
    }

    /// Where this CLI keeps the transcript of one session, or `None` when this
    /// app cannot name the file.
    ///
    /// The layout itself is below (`transcript_path`), which is Claude Code's
    /// and is the only one this app has.
    pub fn transcript_path(self, home: &Path, cwd: &Path, session_id: &str) -> Option<PathBuf> {
        match self {
            Cli::ClaudeCode => transcript_path(home, cwd, session_id),
            Cli::CodexCli => codex::transcript(&home.join(".codex"), session_id),
        }
    }
}

/// Which CLI an account saved before the kinds were split should be read as
/// naming, given its launch command and the resume line it carries.
///
/// `None` is the kind that names none: a command this app knows nothing about,
/// or one it does know and an account with a way back of its own.
///
/// **A resume line that is not the CLI's own keeps the account off that CLI's
/// kind** (#156, 決定6). The kind holds the way back, so an account whose line
/// says the same thing has nothing of its own to keep; one that says something
/// else has, and the kind that leaves that line standing — stored, shown, and
/// the person's to edit — is the generic one. Reading it the other way would
/// put the line in a field nothing shows and nothing reads.
///
/// Blank is absent, the way it is everywhere a field on that form is read
/// (`declared_character`): a line cleared on screen arrives as an empty string.
fn migrated_cli(command: &str, resume: Option<&str>) -> Option<Cli> {
    let cli = Cli::of_command(command)?;
    match resume.map(str::trim).filter(|line| !line.is_empty()) {
        Some(line) if Some(line) != cli.resume_command() => None,
        _ => Some(cli),
    }
}

/// Give every account in a saved config that carries no declared kind the kind
/// its launch command names, and move the fields that go with it
/// (#156, 決定3 / 決定4 / 決定6).
///
/// **Here rather than beside the file it rewrites.** What this has to know is
/// what this crate knows — which CLI a command names, and what that CLI's
/// conventions carry now — and this crate is the one that can be tested (see
/// the テストの配置 in `docs/5-development.md`). A step that rewrites a
/// person's saved accounts is the kind of thing that has to be.
///
/// What it does not know is what the app calls a kind. `legacy_kind` is the
/// value every launched account carried while there was one of them, and
/// `kind_value` turns this crate's answer into the value the app stores. Both
/// come from the app's own enum, so no second spelling of it lives here to be
/// kept in step.
///
/// The two fields that move with the kind:
///
///   - the resume line is cleared where the kind holds one of its own (決定6).
///     An account whose line said something else never reaches here with a CLI
///     — that is what puts it on the kind with no conventions (`migrated_cli`),
///     and that kind keeps every field it arrived with.
///   - the CLI's own session-id argument comes back out of the launch options,
///     which are the person's to write again (決定3). Left in, the flag would
///     be on the line twice.
///
/// An account whose kind was declared is left alone. So is one that is not an
/// object, and one whose `args` holds something that is not a string: the typed
/// parse this runs ahead of is what refuses that file, and rewriting the list
/// would drop the element that says why.
pub fn migrate_account_kinds(
    root: &mut Value,
    legacy_kind: &str,
    kind_value: impl Fn(Option<Cli>) -> Value,
) {
    // Under either name the account list has had. `tabs` is what it was called
    // while an account was a launch recipe, and the app still reads that key —
    // a config that old would otherwise arrive with no kind on any account.
    let key = if root.get("accounts").is_some() {
        "accounts"
    } else {
        "tabs"
    };
    let Some(accounts) = root.get_mut(key).and_then(Value::as_array_mut) else {
        return;
    };
    for account in accounts.iter_mut() {
        let Some(account) = account.as_object_mut() else {
            continue;
        };
        // What is migrated is the one value the split replaced, and the absence
        // of any value at all. A kind that was declared stands.
        let declared = account.get("kind").and_then(Value::as_str);
        if declared.is_some_and(|kind| kind != legacy_kind) {
            continue;
        }
        migrate_one_account(account, &kind_value);
    }
}

fn migrate_one_account(
    account: &mut Map<String, Value>,
    kind_value: &impl Fn(Option<Cli>) -> Value,
) {
    let command = account
        .get("command")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let resume = account.get("resume_command").and_then(Value::as_str);
    let Some(cli) = migrated_cli(command, resume) else {
        account.insert("kind".to_string(), kind_value(None));
        return;
    };

    account.insert("kind".to_string(), kind_value(Some(cli)));
    account.insert("resume_command".to_string(), Value::Null);
    if let Some(args) = account.get("args").and_then(Value::as_array) {
        let own: Vec<String> = args
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_string)
            .collect();
        if own.len() == args.len() {
            let kept = cli.without_session_id_args(&own);
            account.insert("args".to_string(), Value::from(kept));
        }
    }
}

/// The launch arguments carrying the session id, given the account's own.
///
/// The CLI's convention is appended only when the line has nowhere to put an id
/// yet. A resume line names the id itself, and a person who wrote the
/// placeholder into their options has said where it goes — either way a second
/// copy of the flag would hand the CLI two, and which of two copies of one flag
/// a CLI reads is not something this app has established (the ground the
/// two-`--settings` refusal stands on).
///
/// A kind naming no CLI adds nothing here. That is the whole of what the
/// generic kind is: the line is the person's, and this app has nothing to put
/// on it (#156, 決定5).
pub fn session_id_launch_args(base: &[String], cli: Option<Cli>) -> Vec<String> {
    let mut args = base.to_vec();
    let Some(cli) = cli else {
        return args;
    };
    let convention = cli.session_id_args();
    let Some(flag) = convention.first() else {
        return args;
    };
    if declares_session_id(base) || declares_flag(base, flag) {
        return args;
    }
    args.extend(convention.iter().map(|word| (*word).to_string()));
    args
}

/// The arguments of the line that goes back into a session, with the person's
/// own launch options carried onto it (#167).
///
/// `resume` is what follows the command on this CLI's way back
/// (`Cli::resume_command`), and it comes first and whole: those words are how
/// the line goes back, and nothing added after them changes where it goes.
/// The options follow. Resuming is the same CLI in the same seat, so what the
/// person asked of every launch — `--dangerously-skip-permissions` above all —
/// is asked of this one too; a resume line without them is a session that
/// comes back in a different mode from the one it left.
///
/// The options enter as the launch line carries them (`carried_launch_options`)
/// and they enter here, before the resume words join them. Left to
/// `launch_args` they would be judged together with the resume words, and an
/// option the line cannot carry would then take the way back off with it —
/// the fresh session this app refuses to start in place of a resume. Here an
/// option that cannot be carried costs the options, as it does on a fresh
/// launch, and the resume words stand.
///
/// What the CLI's conventions put on a fresh launch to hand it an id is taken
/// out of the options (`Cli::without_session_id_args`). The resume words
/// already name the id, and a second flag naming one is the pair the fresh
/// launch never builds either (`session_id_launch_args`).
///
/// Only a kind naming a CLI comes through here. A kind naming none has a resume
/// field the person writes whole, options and all, and this app has
/// established nothing about whether that CLI's way back takes the options of
/// its launch (#156, 決定5).
pub fn resume_launch_args(resume: &[String], options: &[String], cli: Cli) -> Vec<String> {
    let mut args = resume.to_vec();
    let carried = if cli == Cli::CodexCli {
        options
    } else {
        carried_launch_options(options)
    };
    args.extend(cli.without_session_id_args(carried));
    args
}

/// Whether these arguments have somewhere to put a session id.
///
/// What decides whether one is minted at all. Minting unconditionally would
/// hand out an id no launch passes on, and the topic would then record a
/// session that never existed under that name.
pub fn declares_session_id(args: &[String]) -> bool {
    args.iter().any(|arg| arg.contains(SESSION_ID_PLACEHOLDER))
}

/// The flag that adds to what a launch tells its session about itself (#147).
pub const APPEND_SYSTEM_PROMPT_FLAG: &str = "--append-system-prompt";

/// The same thing written as a path to a file.
///
/// Named although this app never writes it, because the CLI refuses a launch
/// carrying both forms at once ("Cannot use both --append-system-prompt and
/// --append-system-prompt-file", read out of the CLI's own strings, v2.1.273).
/// A line that already names it is therefore a line this app leaves alone: the
/// cost of adding to it is not a text nobody reads, it is the launch.
const APPEND_SYSTEM_PROMPT_FILE_FLAG: &str = "--append-system-prompt-file";

/// The launch arguments carrying what this CLI's conventions tell a session
/// about the room it is joining, given the account's own (#147).
///
/// The approval of the room's own entry rides on every launched line whatever
/// its kind, because they are what a seat in the room needs. This does not: the
/// flag is the CLI's spelling, and a kind this app has established nothing
/// about is a kind whose launch an unknown flag ends (#156, 決定5). Same line
/// the status line is drawn on.
///
/// A line already naming either form of the flag is left as it is. The file
/// form would end the launch outright; a second copy of this one is the ground
/// the two-`--settings` refusal stands on — which of two copies of one flag a
/// CLI reads is not something this app has established. Left alone rather than
/// refused, because what the person wrote is about this session and this is an
/// addition to it.
pub fn system_prompt_launch_args(
    base: &[String],
    cli: Option<Cli>,
    server_name: &str,
) -> Vec<String> {
    let mut args = base.to_vec();
    let Some(cli) = cli else {
        return args;
    };
    if declares_flag(base, APPEND_SYSTEM_PROMPT_FLAG)
        || declares_flag(base, APPEND_SYSTEM_PROMPT_FILE_FLAG)
    {
        return args;
    }
    let Some(text) = cli.room_system_prompt(server_name) else {
        return args;
    };
    args.push(APPEND_SYSTEM_PROMPT_FLAG.to_string());
    args.push(text);
    args
}

/// Put the session id where the account said it goes.
///
/// Every occurrence in every argument, and inside a larger argument as well as
/// alone: `--session-id={session_id}` is one argument, and so is
/// `--resume={session_id}`. Arguments naming no placeholder come through
/// untouched.
pub fn substitute_session_id(args: &[String], session_id: &str) -> Vec<String> {
    args.iter()
        .map(|arg| arg.replace(SESSION_ID_PLACEHOLDER, session_id))
        .collect()
}

/// How long a directory slug may be before the CLI stops spelling it out.
///
/// Past this the CLI cuts the slug here and appends a hash of the path, and the
/// hash is a private detail of its own — reproducing it would be copying an
/// implementation rather than a layout. `transcript_path` answers `None` for
/// those instead of guessing (see there).
const SLUG_LIMIT: usize = 200;

/// Where the CLI keeps the transcript of one session.
///
/// **The one place Pullcept depends on where a CLI stores its conversations**
/// (#131, decision 3). The layout is Claude Code's:
/// `<home>/.claude/projects/<slug of the working directory>/<session id>.jsonl`.
/// Another CLI keeps them somewhere else entirely — `codex` writes
/// `~/.codex/sessions/YYYY/MM/DD/rollout-*.jsonl` — so a second CLI is a second
/// arm of `Cli::transcript_path`, which is what callers ask and the only way in
/// here (#156). The dependency is accepted rather than avoided (Master 判断):
/// asking the file system whether the conversation is there is steadier than
/// matching the CLI's refusal text, which is the thing #127 already refuses to
/// read.
///
/// The slug folds every character that is not an ASCII letter or digit into a
/// `-`, the drive's colon and the separators alike: `C:\Users\smile\Code`
/// becomes `C--Users-smile-Code`. Folded per UTF-16 code unit rather than per
/// character, because the rule being copied is a JavaScript regular expression
/// and that is the unit it steps in — a character outside the basic plane is
/// two dashes there and would be one here.
///
/// `None` when the slug would pass `SLUG_LIMIT`: the CLI shortens those and the
/// app cannot name the file. It is not "the transcript is missing" — the caller
/// keeps whatever it would have done without this answer, because a guess that
/// named the wrong file would read as a conversation that is gone.
fn transcript_path(home: &Path, cwd: &Path, session_id: &str) -> Option<PathBuf> {
    Some(
        home.join(".claude")
            .join("projects")
            .join(project_slug(&cwd.to_string_lossy())?)
            .join(format!("{session_id}.jsonl")),
    )
}

/// The working directory as it names a directory under `projects/`.
///
/// The result is ASCII by construction, so its byte length is the length the
/// CLI measures against the limit.
fn project_slug(cwd: &str) -> Option<String> {
    let mut slug = String::new();
    for ch in cwd.chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch);
        } else {
            for _ in 0..ch.len_utf16() {
                slug.push('-');
            }
        }
    }
    (slug.len() <= SLUG_LIMIT).then_some(slug)
}

/// The environment variable a launched CLI carries the room token in.
///
/// Set on the spawned process rather than written onto the line, because the
/// line is shown on screen (`preview_launch_args`) and the token is what makes
/// the room this room. The status-line script below reads the variable out of
/// the environment the launch set and presents it as the POST's header (#155).
pub const ROOM_TOKEN_ENV: &str = "PULLCEPT_ROOM_TOKEN";

/// The environment variable a launched CLI carries the id of the account it
/// was launched as in (#208).
///
/// **On the process, not in the registration.** The sidecar inherits it from
/// the CLI that started it and holds it against the `PULLCEPT_ACCOUNT_ID` of
/// its own entry: a sidecar some other account's CLI started — which a shared
/// directory produces when that CLI read `.mcp.json` after a later launch had
/// already added an entry its `disabledMcpjsonServers` could not name — stays
/// out of the room instead of taking a seat under the registered account's id.
/// The entry is a fact about the file, read by whichever CLI reads it; only
/// the launch knows whose CLI is reading.
pub const LAUNCHED_AS_ENV: &str = "PULLCEPT_LAUNCHED_AS";

/// The environment variable that names the room (topic) a session is in: in
/// the registration's `env` for the sidecar (#141), and on the launched CLI's
/// process too (#264).
///
/// **On the process as well, because only the launch knows which topic it
/// is.** The token is one per address and every room of the run shares it, so
/// it cannot tell one topic from another. Registrations are named per (account,
/// room) and outlive the session that wrote them, so one account can hold
/// several in `.mcp.json` at once; something holding nothing but the CLI's
/// environment picks its own out of those by the account and this id. The
/// value is the same one the registration carries under the same name.
pub const ROOM_ID_ENV: &str = "PULLCEPT_ROOM_ID";

/// Set on the app's own process at start (Windows), so every child inherits it:
/// `cmd.exe` then resolves a bare command name through `PATH` only, not the
/// working directory first. In `APP_LAUNCH_ENV`, and dropped from an account's
/// variables where they are opened (`config::open_account_env`), so no account
/// value replaces or blanks the inherited one.
pub const NO_CWD_EXE_ENV: &str = "NoDefaultCurrentDirectoryInExePath";

/// The variables the app sets on every launch itself.
///
/// An account's own environment may not name them: refused where the field
/// is saved (`account_env::settle`), and set after the account's variables
/// when the CLI is spawned, so the app's value holds even if that refusal
/// were bypassed.
pub const APP_LAUNCH_ENV: &[&str] = &[
    session_control::CAPABILITY_ENV,
    ROOM_TOKEN_ENV,
    LAUNCHED_AS_ENV,
    ROOM_ID_ENV,
    claude_limit::LAUNCH_ENV,
    claude_notice::OWNER_ENV,
    codex::LAUNCH_ID_ENV,
    codex::admission::REQUIRED_ENV,
    codex::LAUNCH_ROOM_ENV,
    codex::NATIVE_URL_ENV,
    codex::OUTPUT_STYLE_ENV,
    codex::app_server::REMOTE_TOKEN_ENV,
    "PULLCEPT_ROOM_URL",
    "PULLCEPT_AGENT_NAME",
    "PULLCEPT_ACCOUNT_NAME",
    "PULLCEPT_ACCOUNT_ID",
    "PULLCEPT_AGENT_HUE",
    "PULLCEPT_UNSEEN_HISTORY",
    "PULLCEPT_CHARACTER", // Legacy reserved app variable; never forwarded.
    NO_CWD_EXE_ENV,
];

#[allow(clippy::too_many_arguments)]
pub fn runtime_launch_args(
    base: &[String],
    cli: Option<Cli>,
    server: &str,
    character: Option<&str>,
    disabled: &[String],
    status: Option<&SeatReport>,
    sidecar: &Sidecar,
) -> Result<Vec<String>, String> {
    if cli == Some(Cli::CodexCli) {
        codex::runtime_args(base, server, disabled, sidecar)
    } else {
        Ok(launch_args(base, cli, server, character, disabled, status))
    }
}

/// The path the app answers a session's status-line report on (#155).
pub const STATUS_HOOK_PATH: &str = "/hooks/status";

/// Where one seat's status line posts to (#155).
///
/// **The seat is named in the address, and not read out of what the CLI sends.**
/// The JSON the CLI hands its status line names its own session id, which is
/// not what the app keys a seat on — a seat is a topic and an account, and a
/// launch with no `{session_id}` placeholder has no id the app knows at all.
/// The launch knows both halves, so the launch writes them here.
///
/// Loopback and the room's own port: one listener, which answers a WebSocket
/// upgrade as the room and a POST as this (`room.rs`).
///
/// **The two halves are path segments, and the address carries no query**
/// (#152). This URL is a JSON string value inside the `--settings` argument,
/// and on Windows that argument reaches the CLI through `cmd.exe /C`
/// (`pty::spawn_pty_with_env`). The argument holds `"` of its own, so the
/// quoting escapes each as `\"` and wraps the whole in `"` — and `cmd.exe`
/// does not read `\` as an escape, it only counts `"`. The wrapping quote
/// therefore inverts the parity: every JSON string's *contents* sit outside
/// `cmd.exe`'s quotes, where `&` is a command separator. A `?room=…&account=…`
/// ends the launch line at the `&` and runs the rest as a command, which is
/// what #151 shipped and what stopped every account from starting.
///
/// So nothing on this address may be a character `cmd.exe` acts on. Segments
/// keep it to `/`, and `percent_encode` covers the rest: an id carrying `&`,
/// `|`, `<`, `>`, `^`, `(`, `)` or `/` arrives here as `%XX`. Do not put the
/// halves back in a query — the same break returns.
///
/// `%` is the one character left standing, and it is the encoding's own.
/// `cmd.exe` expands `%NAME%`, so two adjacent escapes are a lookup of the
/// text between them — undefined names are left alone on a command line, and
/// the ids this is called with are uuids, which `percent_encode` does not
/// touch at all. Not closed, and measured on neither side.
///
/// One address rather than two. A second path stood here for the usage-limit
/// hook (#149) and was taken out with it (#161): the limit is read off the
/// percentages this report already carries, so the launch has one place to
/// post to and everything above is said once. The activity hooks' path
/// (`activity_hook_url`, #325 / #331) borrows this shape rather than restating it.
pub fn status_hook_url(port: u16, room_id: &str, account_id: &str) -> String {
    format!(
        "http://127.0.0.1:{port}{STATUS_HOOK_PATH}/{}/{}",
        percent_encode(room_id),
        percent_encode(account_id)
    )
}

/// The seat a status-line request names, as `(room id, account id)`, or `None`
/// when it is not under `STATUS_HOOK_PATH` or does not name both halves.
///
/// The inverse of `status_hook_url`, kept beside it so the two cannot drift:
/// the URL is written into a launch line in one place and read off a socket in
/// another.
///
/// A query is dropped before the path is read, because a request target may
/// carry one whatever this app writes. Nothing above it is: the path is the
/// hook's path and exactly two more segments, and a third segment names no
/// seat. `percent_encode` leaves no `/` inside a half, so the split cannot cut
/// an id in two.
pub fn parse_status_hook_target(target: &str) -> Option<(String, String)> {
    let target = target.split_once('?').map_or(target, |(path, _)| path);
    let rest = target.strip_prefix(STATUS_HOOK_PATH)?.strip_prefix('/')?;
    let (room, account) = rest.split_once('/')?;
    if account.contains('/') {
        return None;
    }
    let room = percent_decode(room).filter(|id| !id.is_empty())?;
    let account = percent_decode(account).filter(|id| !id.is_empty())?;
    Some((room, account))
}

/// The path a Claude Code seat's `SessionStart` names its conversation on (#725).
pub const SESSION_HOOK_PATH: &str = "/hooks/claude-session";

/// The script that hook runs, beside the status line's.
pub const SESSION_HOOK_SCRIPT: &str = "claude-session.mjs";

/// Where one seat's `SessionStart` is reported to: `status_hook_url`'s shape.
pub fn session_hook_url(port: u16, room_id: &str, account_id: &str) -> String {
    format!(
        "http://127.0.0.1:{port}{SESSION_HOOK_PATH}/{}/{}",
        percent_encode(room_id),
        percent_encode(account_id)
    )
}

/// The inverse of `session_hook_url`, as `parse_status_hook_target` is.
pub fn parse_session_hook_target(target: &str) -> Option<(String, String)> {
    let seat = target.strip_prefix(SESSION_HOOK_PATH)?;
    parse_status_hook_target(&format!("{STATUS_HOOK_PATH}{seat}"))
}

/// The path the app answers a Claude Code seat's activity hooks on (#325, #331).
pub const ACTIVITY_HOOK_PATH: &str = "/hooks/activity";

/// The hook events a Claude Code seat's line declares (#331), which say what
/// the seat is doing (`hook_activity`).
///
/// The probe of #325 put `PreToolUse` and `SubagentStart` on the line and saw
/// `PreToolUse` arrive on a real seat (2026-10-08); the rest ride the same
/// path. Tools start and end with the first three, a permission prompt with
/// `PermissionRequest`, a subagent with the next two, and the last two end the
/// main agent's turn — the backstop for the ends an interrupt never sends.
pub const ACTIVITY_HOOK_EVENTS: &[&str] = &[
    "PreToolUse",
    "PostToolUse",
    "PostToolUseFailure",
    "PermissionRequest",
    "SubagentStart",
    "SubagentStop",
    "Stop",
    "UserPromptSubmit",
];

/// The `timeout` of every activity hook but `PermissionRequest`, in seconds.
pub const ACTIVITY_HOOK_TIMEOUT_SECS: u64 = 5;

/// The `timeout` one activity hook is declared with (#336): the permission
/// hook's is long enough for the room's answer, every other is short.
pub fn activity_hook_timeout(event: &str) -> u64 {
    if event == permission_prompt::EVENT {
        permission_prompt::HOOK_TIMEOUT_SECS
    } else {
        ACTIVITY_HOOK_TIMEOUT_SECS
    }
}

/// Where one seat's hook for one event posts to (#325).
///
/// `status_hook_url`'s shape with the event as one more segment ahead of the
/// seat: the event is told apart by the address rather than by the body, and
/// the seat is named by the launch for the reason given there. Everything
/// `status_hook_url` says about `cmd.exe` holds here unchanged — the event
/// names are ASCII letters, and the two ids go through `percent_encode`.
pub fn activity_hook_url(port: u16, event: &str, room_id: &str, account_id: &str) -> String {
    format!(
        "http://127.0.0.1:{port}{ACTIVITY_HOOK_PATH}/{}/{}/{}",
        percent_encode(event),
        percent_encode(room_id),
        percent_encode(account_id)
    )
}

/// The event and seat an activity request names, as `(event, room id, account
/// id)`, or `None` when it is not under `ACTIVITY_HOOK_PATH`, names an event
/// outside `ACTIVITY_HOOK_EVENTS`, or does not name both halves of a seat.
///
/// The inverse of `activity_hook_url`, kept beside it for the reason
/// `parse_status_hook_target` gives.
pub fn parse_activity_hook_target(target: &str) -> Option<(&'static str, String, String)> {
    let target = target.split_once('?').map_or(target, |(path, _)| path);
    let rest = target.strip_prefix(ACTIVITY_HOOK_PATH)?.strip_prefix('/')?;
    let (event, seat) = rest.split_once('/')?;
    let event = ACTIVITY_HOOK_EVENTS
        .iter()
        .copied()
        .find(|known| *known == event)?;
    let (room, account) = parse_status_hook_target(&format!("{STATUS_HOOK_PATH}/{seat}"))?;
    Some((event, room, account))
}

/// The `hooks` value that has the CLI post each activity event to this seat's
/// address (#325, #331).
///
/// An HTTP hook, Bearer `ROOM_TOKEN_ENV` resolved by the CLI through
/// `allowedEnvVars` — the shape #151 used, so the line carries the variable's
/// name and not its value. No matcher: every tool and every agent type.
///
/// **The CLI waits for the answer.** An HTTP hook cannot run in the background
/// (Claude Code docs, `hooks`, read 2026-10-07: `async` is for command hooks
/// only), so every tool call on the seat waits on this app; the timeout is
/// held to `ACTIVITY_HOOK_TIMEOUT_SECS`, and the app answers `{}` — which
/// decides nothing — as soon as the request is read.
///
/// **`PermissionRequest` is the one exception (#336).** The app holds it open
/// for the room's answer (`permission_prompt::HOLD_SECS`), so its timeout is
/// `permission_prompt::HOOK_TIMEOUT_SECS`, just above the hold. The prompt is
/// shown in the terminal while the hook is held (real device, 2026-10-08), and
/// a hold nobody answers ends in `{}`, which leaves the prompt to the person
/// as it would be without the hook.
///
/// Added to the person's own hooks rather than in place of them: `hooks`
/// merge across settings levels (same docs), unlike `statusLine`.
pub fn activity_hook_settings(port: u16, room_id: &str, account_id: &str) -> Value {
    let mut hooks = Map::new();
    for event in ACTIVITY_HOOK_EVENTS {
        hooks.insert(
            (*event).to_string(),
            json!([{
                "hooks": [{
                    "type": "http",
                    "url": activity_hook_url(port, event, room_id, account_id),
                    "headers": { "Authorization": format!("Bearer ${{{ROOM_TOKEN_ENV}}}"),
                        "X-Pullcept-Claude-Launch": format!("${{{}}}", claude_limit::LAUNCH_ENV) },
                    "allowedEnvVars": [ROOM_TOKEN_ENV, claude_limit::LAUNCH_ENV],
                    "timeout": activity_hook_timeout(event),
                }],
            }]),
        );
    }
    hooks.insert(
        "StopFailure".into(),
        json!([{
            "matcher": "rate_limit",
            "hooks": [{"type": "http", "url": claude_notice::url(port, room_id, account_id),
                "headers": {"Authorization": format!("Bearer ${{{ROOM_TOKEN_ENV}}}"),
                    "X-Pullcept-Claude-Launch": format!("${{{}}}", claude_limit::LAUNCH_ENV)},
                "allowedEnvVars": [ROOM_TOKEN_ENV, claude_limit::LAUNCH_ENV], "timeout": 5}]
        }]),
    );
    Value::Object(hooks)
}

/// What a Claude Code seat reports about itself through its launch settings:
/// the status line (#155) and the activity hooks (#325, #331).
///
/// One value rather than two, so the hooks ride on exactly the lines the status
/// line rides on and on no other: the same kind gate (`reports_through_settings`),
/// the same exception for a line carrying its own `--settings`, and the same
/// `None` when there is no port or the script cannot be written onto the line.
#[derive(Debug, Clone, PartialEq)]
pub struct SeatReport {
    /// The status-line command (`status_line_command`).
    pub status_command: String,
    /// The `hooks` value (`activity_hook_settings`).
    pub hooks: Value,
}

impl SeatReport {
    /// This seat's report, or `None` when its status-line command cannot be
    /// written (`status_line_command`).
    pub fn for_seat(
        node: &Path,
        script: &Path,
        port: u16,
        room_id: &str,
        account_id: &str,
    ) -> Option<Self> {
        let status_command =
            status_line_command(node, script, &status_hook_url(port, room_id, account_id))?;
        let mut hooks = activity_hook_settings(port, room_id, account_id);
        // `SessionStart` takes command hooks only (Claude Code docs, `hooks`,
        // read 2026-12-14), so a script posts it (#725). Written as the status
        // line is: its words pass the same checks.
        let started = status_line_command(
            node,
            &script.with_file_name(SESSION_HOOK_SCRIPT),
            &session_hook_url(port, room_id, account_id),
        )?;
        hooks["SessionStart"] = json!([{"hooks": [
            {"type": "command", "command": started, "timeout": ACTIVITY_HOOK_TIMEOUT_SECS}
        ]}]);
        Some(Self {
            status_command,
            hooks,
        })
    }
}

/// A window's reset time as Unix seconds, or `None` when the value is not one
/// (#306): what the panel counts down to beside the 5-hour and weekly rows.
///
/// Both CLIs say it in the same unit. Claude Code's status line carries it as
/// `rate_limits.five_hour.resets_at` / `seven_day.resets_at` (Claude Code docs,
/// `statusline`, read 2026-10-07: "Unix epoch seconds"), and Codex's rollout as
/// each window's `resets_at` (`codex::status`, observed 0.160.0). The docs'
/// example is a whole number; a fraction is taken down to the second rather
/// than refused. Zero, a negative, a string or a non-finite number is no time.
pub fn epoch_seconds(value: &Value) -> Option<i64> {
    let seconds = match value.as_i64() {
        Some(whole) => whole,
        None => {
            let fraction = value.as_f64().filter(|n| n.is_finite())?;
            if fraction < 1.0 || fraction >= i64::MAX as f64 {
                return None;
            }
            fraction.floor() as i64
        }
    };
    (seconds > 0).then_some(seconds)
}

/// Every byte outside the unreserved set as `%XX`.
fn percent_encode(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// `%XX` back to bytes, or `None` for a malformed escape or a result that is not
/// UTF-8. Nothing else is interpreted: `+` is a plus.
fn percent_decode(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = std::str::from_utf8(bytes.get(i + 1..i + 3)?).ok()?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// Whether one word may be put on a launch line as it is written (#155).
///
/// ASCII letters and digits, and `/ : . _ -`. Everything else is refused,
/// including the space: this word rides inside the `--settings` JSON, and the
/// contents of a JSON string sit outside `cmd.exe`'s quotes
/// (`status_hook_url`), where `& | < > ^ ( )` are characters it acts on. A directory such as
/// `C:/Program Files (x86)/…` ends the launch line at the `(` — the break #151
/// shipped, one axis over.
///
/// Three shells rather than one, which is why the set is this narrow. The
/// `--settings` argument passes through `cmd.exe`; the status-line command is
/// then run by the CLI through Git Bash where it is installed and PowerShell
/// where it is not (Claude Code docs, `statusline`, read 2026-09-17; not
/// measured on a live CLI). Git Bash reads an unquoted `\` as an escape, so a
/// path arrives with its separators gone — hence a caller folds `\` to `/`
/// before asking. Quoting the word instead would take the parity of the
/// `cmd.exe` scan back the other way, which is a thing to reason about at every
/// later edit; refusing the word costs one row reading `—`.
///
/// Non-ASCII is refused with the rest. A path under a name written in kana
/// reaches `cmd.exe` through a code page this app does not choose, and that is
/// the same unmeasured ground the `%` note in `status_hook_url` stands on —
/// except that here nothing is lost by declining it.
pub fn line_safe_word(text: &str) -> bool {
    !text.is_empty() && text.chars().all(line_safe_char)
}

/// A path as a word that may be put on a launch line unquoted, or `None` (#699).
///
/// `line_safe_word`'s set with `~` added inside the word, never first, and the
/// separators folded to `/`. The `~` is for Windows' 8.3 short names
/// (`C:/PROGRA~1/pullcept/node.exe`), which is how the app writes a path
/// holding a space, or a name outside ASCII, onto the line
/// (`session::line_path`): the two shells the status line goes through share
/// no quoting — Git Bash runs `'C:/a b/node.exe' …`, PowerShell refuses that
/// without `&`, and Git Bash refuses the `&` (Claude Code docs, `statusline`:
/// "through Git Bash when Git Bash is installed, or through PowerShell when Git
/// Bash is absent", read 2026-12-09). An unquoted word with no space is read
/// alike by both, and by `cmd.exe` on the way. Neither acts on a `~` inside a
/// word: Bash expands it at the start of a word only, `cmd.exe` not at all.
pub fn line_word(path: &Path) -> Option<String> {
    let word = plain_path(path).to_string_lossy().replace('\\', "/");
    let safe = !word.is_empty()
        && !word.starts_with('~')
        && word.chars().all(|ch| ch == '~' || line_safe_char(ch));
    safe.then_some(word)
}

/// One character of the set the two checks around it are built from.
///
/// One predicate rather than two spellings of one set: the pair differ by
/// whether the space is in, and a set written twice is a set that drifts once.
fn line_safe_char(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || matches!(ch, '/' | ':' | '.' | '_' | '-')
}

/// Whether a whole argument may be put on a launch line as it is written
/// (#147).
///
/// `line_safe_word`'s set with the space added, and that difference is the
/// scope difference between the two. A word rides *inside* the `--settings`
/// JSON, whose contents sit outside `cmd.exe`'s quotes (`status_hook_url`);
/// and a word carrying no space is written onto the line bare, because the
/// Windows quoting only wraps an argument holding a space, a tab or a `"`
/// (`portable-pty-patch/src/cmdbuilder.rs`, `append_quoted`). Either way there
/// is nothing around it, so `& | < > ^ ( )` are characters `cmd.exe` acts on.
///
/// This is a whole argument of its own, and one holding a space is wrapped in
/// `"` by that same quoting — so its contents would sit *inside* `cmd.exe`'s
/// quotes as long as the quote parity reaching it is even. The set is refused
/// anyway rather than rested on that parity: the parity is a property of every
/// argument written before this one, and what sits before this one is a JSON
/// value whose quote count is even only while it stays JSON. Refusing the set
/// costs nothing here and does not have to be re-reasoned at each later edit,
/// which is the same trade `line_safe_word` takes against quoting the word.
///
/// Non-ASCII is refused with the rest, for the reason it is refused there: a
/// launch line reaches `cmd.exe` through a code page this app does not choose,
/// and this app has not measured what survives it. Nothing is lost by declining
/// it — the reader of this argument is the model, and what it is told is a tool
/// name and one fact about where output goes.
pub fn line_safe_text(text: &str) -> bool {
    !text.is_empty() && text.chars().all(|ch| ch == ' ' || line_safe_char(ch))
}

/// Whether `cmd.exe` would take this text as written, rather than act on part
/// of it (#154).
///
/// A different question from the two above, and asked of different values: the
/// account's own command and the launch options its person wrote. Those are a
/// command line, and the set above is not one a command line can be held to —
/// a Windows path carries `\`, a flag carries `=`, and `{session_id}`, this
/// app's own placeholder, carries braces. `cmd.exe` acts on none of them, so
/// holding the person's line to that set would refuse what they meant and what
/// runs today. The set above governs what this app composes and can do
/// without; this one governs what it only carries.
///
/// Not a fourth spelling of that set (#154, 決定5). It is the other set — the
/// characters `cmd.exe` acts on where they stand outside its quotes — and it
/// is spelled once here: `status_hook_url` names them in prose and keeps its
/// address clear of them through `percent_encode`.
///
/// `"` is in although `split_launch_options` leaves none inside an argument:
/// the quoting escapes it as `\"` and `cmd.exe` counts it all the same, which
/// inverts the parity for everything written after it (`status_hook_url`) —
/// and the file these values are read from is the person's to edit by hand. Control
/// characters are in because a line break ends the command line itself.
///
/// `%` is left standing, as it is on the address: `cmd.exe` expands `%NAME%`,
/// an undefined name passes a command line untouched, and a person who wrote
/// one wrote it to be expanded. Not closed, and measured on neither side.
pub fn console_safe(text: &str) -> bool {
    !text
        .chars()
        .any(|ch| matches!(ch, '&' | '|' | '<' | '>' | '^' | '(' | ')' | '"') || ch.is_control())
}

/// The person's launch options as the launch will carry them: all of them, or
/// none at all (#154, 決定3 / 決定6).
///
/// The whole set rather than the one argument that fails. An option is a flag
/// and the value after it, and dropping only the value leaves the flag to take
/// the next argument on the line as its own — which by then is one this app
/// put there. The person writes these as one field, so one field is what is
/// not carried.
///
/// Nothing is repaired and nothing is partly carried. The value is the
/// person's, and an app that drops a character out of the middle of it hands
/// the CLI a line nobody wrote. What being left off costs is readable before
/// it happens: the form says so while the field is being written
/// (`session::launch_field_report`), and the line that would run is drawn
/// beside it (`session::preview_launch_args`).
///
/// The launch is not stopped for it, the way the status line and the room's
/// own name are not stopped for (#155 / #147). The one value with no way of
/// being left off is the command, and that one does stop the launch
/// (`session::start_session`).
pub fn carried_launch_options(options: &[String]) -> &[String] {
    if options.iter().all(|option| console_safe(option)) {
        options
    } else {
        &[]
    }
}

/// The status-line command for one seat, or `None` when it cannot be written
/// onto the launch line as it stands (#155).
///
/// `<node> <script> <url>`, and nothing else on the line: the token is not here,
/// because the line is drawn on screen (`session::preview_launch_args`) and the
/// script reads `ROOM_TOKEN_ENV` out of the environment the launch set.
///
/// `node` is the Node.js the sidecar runs on (`Sidecar::node`): the one the
/// installer ships, so a PC without Node.js still has its status line (#699).
///
/// `None` rather than a quoted form when a path fails `line_word` or the
/// address fails `line_safe_word`. The caller hands in the 8.3 form of a path
/// whose long form fails (`session::line_path`).
/// The seat's own address passes by construction — `percent_encode` leaves
/// `%XX`, and `%` is refused here although `status_hook_url` leaves it
/// standing. The two answers are not in conflict: the address is composed
/// unconditionally and has no caller that could decline it, while this line is
/// an addition, and the safer side for an addition is not to add it.
pub fn status_line_command(node: &Path, script: &Path, url: &str) -> Option<String> {
    let node = line_word(node)?;
    let script = line_word(script)?;
    line_safe_word(url).then(|| format!("{node} {script} {url}"))
}

/// The `statusLine` value that has the CLI report what it knows about itself.
///
/// **Selected, not merged.** `statusLine` is one value and not a list, so the
/// `--settings` level takes it whole over the user's, the project's and the
/// local file's (Claude Code docs, `settings`, read 2026-09-17; not measured on
/// a live CLI). A session launched from here therefore does not show the status
/// line its person wrote. That is the shape `outputStyle` already has
/// (`settings_launch_args`), and composing the two would mean reading the
/// person's settings files — a second thing to keep in step with the CLI, for a
/// line this app is the only reader of.
pub fn status_line_settings(command: &str) -> Value {
    json!({ "type": "command", "command": command })
}

/// The character an account speaks as, or `None` when it declares none — or
/// when the launch line cannot carry the name (#154).
///
/// Blank is the same state as absent. The field is a text input on the screen,
/// so an account that had a character and lost it arrives here as an empty
/// string rather than as nothing, and the two have to mean one thing or a
/// cleared field would launch `{"outputStyle":""}`.
///
/// **A name the line cannot carry is the same state again**, and it is folded
/// in here so that there is one answer rather than a check at each site. The
/// name rides inside the `--settings` JSON, whose contents stand outside
/// `cmd.exe`'s quotes (`status_hook_url`), and what may stand there is
/// `line_safe_text`'s set — the app's own two values in that position are held
/// to it already (#155 / #147). What is lost is the character: the session
/// speaks as the working directory's own default, the way an account
/// declaring none does. The launch is not lost (#154, 決定3), and the form
/// says which of the two will happen before 決定
/// (`session::launch_field_report`).
pub fn declared_character(character: Option<&str>) -> Option<&str> {
    character
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .filter(|name| line_safe_text(name))
}

/// The launch arguments carrying what this session declares about itself,
/// given its own: the character it speaks as, the room registration it is,
/// and the room registrations it must not start.
///
/// The character is the `name:` of an output style in the working directory's
/// `.claude/output-styles/`, and it is selected at launch rather than written
/// anywhere: `--settings` takes JSON inline, so two accounts sharing one
/// working directory each get their own character out of the styles already
/// sitting there, and the shared directory gains no per-account file. Gaining
/// one would be the opposite of what sharing the directory is for.
///
/// Selected rather than merged: `--settings` on the command line wins over
/// the `settings.json` in the directory, so the directory's own default stays
/// as it is and is simply not what this launch reads.
///
/// `own_server` is named in `enabledMcpjsonServers`, which is the approval key
/// (#143). The registration key is per room (`server_name_for`), so every topic
/// is a server name the CLI has never been asked about, and the CLI holds an
/// unapproved `.mcp.json` server at a "New MCP server found" prompt before the
/// session starts. A launch line carrying `--dangerously-skip-permissions`
/// passes that prompt only because the CLI approves pending project servers in
/// that mode when the user settings skip its warning, and a resume line the
/// person wrote without the flag does not — which is why a topic's first launch
/// went straight in and its resume stopped. Approving on the line rather than
/// relying on the mode is what makes both lines one state. It approves for this
/// launch only and writes nothing: the CLI persists an approval into the
/// directory's `settings.local.json`, and one key per topic there is the
/// growth the shared directory is kept free of. It does not override a
/// rejection: a "Continue without" answered earlier is persisted into
/// `disabledMcpjsonServers` and wins over any approval (the CLI checks the
/// rejection first), and it is the person's file to clear, not this app's.
///
/// `disabled` names the sibling accounts' entries (`other_room_servers`). A
/// shared `.mcp.json` holds one entry per account by design (#40), and the CLI
/// starts every enabled server it finds there — so a session in a shared
/// directory spawns the other accounts' sidecars too, and each of those joins
/// the room under the identity it is registered with rather than the one that
/// started it (#103). `disabledMcpjsonServers` is what stops them:
/// `enabledMcpjsonServers` is the approval key, not the start key, and naming
/// only this account's own server there leaves the siblings starting anyway
/// (measured, 2026-08-26).
///
/// Every launch now carries `--settings`, since there is always an own server to
/// approve — with one exception. Options that pass a `--settings` of their own,
/// with no character and nothing to stop, are left untouched: the launch
/// refuses two `--settings` only when a character or a sibling needs the flag,
/// and the approval is not allowed to widen that refusal onto a line that ran
/// before it. Such a line approves through its own settings, or answers the
/// prompt.
///
/// `report` is this seat's status-line command and activity hooks (`SeatReport`),
/// or `None` when there is no port to address, or when the script's own path
/// cannot be written onto the line (`line_safe_word`). It rides the same way
/// the approval does, and under the same exception: a line left untouched above
/// carries no status line and no hooks, and its row's five values read `—`
/// while its note never says 制限中 — the limit is read off those same
/// percentages (#161). Widening the refusal for it would stop a line that ran
/// before.
pub fn settings_launch_args(
    base: &[String],
    character: Option<&str>,
    own_server: &str,
    disabled: &[String],
    report: Option<&SeatReport>,
) -> Vec<String> {
    let mut args = base.to_vec();
    let character = declared_character(character);
    if character.is_none() && disabled.is_empty() && declares_settings(base) {
        return args;
    }
    let mut settings = Map::new();
    if let Some(name) = character {
        settings.insert("outputStyle".into(), json!(name));
    }
    settings.insert("enabledMcpjsonServers".into(), json!([own_server]));
    if !disabled.is_empty() {
        settings.insert("disabledMcpjsonServers".into(), json!(disabled));
    }
    if let Some(report) = report {
        settings.insert(
            "statusLine".into(),
            status_line_settings(&report.status_command),
        );
        settings.insert("hooks".into(), report.hooks.clone());
    }
    args.push(SETTINGS_FLAG.to_string());
    args.push(Value::Object(settings).to_string());
    args
}

/// The whole line one launch runs: the account's options, what the CLI's own
/// conventions put on every line of its kind, and the settings this session
/// declares about itself.
///
/// One function rather than two calls at each site, because the line shown on
/// screen and the line spawned have to be the same line. They are produced in
/// different places — a preview command and the launch — and every step either
/// one composes for itself is a step the other can be missing. The conventions
/// go through here for that same reason: they are on the line that runs, so
/// they are on the line the form shows (#156).
///
/// What the kind's conventions put onto the line itself is two things by now:
/// where the session id goes, and what the session is told about the room
/// before its first turn (#147). Both sit between the person's own options and
/// the settings. The kind's third contribution here is a gate rather than
/// an argument — whether the status line rides in the settings at all
/// (`reports_through_settings`).
///
/// `cli` is the CLI this account's kind names, or `None` when its kind names
/// none. A kind naming none is left with the line it would have had before the
/// kinds were split: the settings the room needs, and nothing this app knows
/// about a CLI. The status line is the visible half of
/// that — it is Claude Code's spelling, and a kind this app has established
/// nothing about does not get it written onto its line on the chance that it
/// fits (#156, 決定5).
///
/// `base` is the person's own options, and it enters as the line can carry it
/// (`carried_launch_options`). Here rather than at each caller, for the reason
/// the composition is here at all: the line shown on screen and the line
/// spawned have to be the same line, and a step either one takes for itself is
/// a step the other can be missing (#154).
pub fn launch_args(
    base: &[String],
    cli: Option<Cli>,
    server_name: &str,
    character: Option<&str>,
    disabled: &[String],
    report: Option<&SeatReport>,
) -> Vec<String> {
    if cli == Some(Cli::CodexCli) {
        return codex::launch_args(carried_launch_options(base), server_name, disabled);
    }
    let reports = cli.is_some_and(Cli::reports_through_settings);
    let base = carried_launch_options(base);
    settings_launch_args(
        &system_prompt_launch_args(&session_id_launch_args(base, cli), cli, server_name),
        character,
        server_name,
        disabled,
        report.filter(|_| reports),
    )
}

/// Split a launch-options string the way a shell would, minus the parts a
/// shell does that have no place here.
///
/// Double quotes group, because Windows paths have spaces in them and a bare
/// whitespace split turns one such argument into two without saying so.
/// Nothing else is interpreted: no variable expansion, no globbing, no escape
/// characters — a backslash in a Windows path is a backslash.
pub fn split_launch_options(text: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut quoted = false;
    let mut has_token = false;

    for ch in text.chars() {
        match ch {
            '"' => {
                quoted = !quoted;
                has_token = true;
            }
            c if c.is_whitespace() && !quoted => {
                if has_token {
                    args.push(std::mem::take(&mut current));
                    has_token = false;
                }
            }
            c => {
                current.push(c);
                has_token = true;
            }
        }
    }
    if has_token {
        args.push(current);
    }
    args
}

/// How the CLI should spawn the sidecar, as a `.mcp.json` command and args.
///
/// Absolute paths and nothing to resolve. The CLI spawns this from the user's
/// own project directory, so anything looked up by name is looked up there:
/// `npx tsx` searched for a package that lives in Pullcept and asked to
/// install it, from a process with no way to answer (#22). `node` is an
/// executable rather than a shell script, so no shell wrapper is needed either.
///
/// `node` is the Node.js the app resolved (#699): the one the installer ships,
/// or `node` by name in a development tree. `.mcp.json` is read by the CLI and
/// spawned without a shell, so a path holding a space is carried as it is.
fn spawn_form(sidecar: &Sidecar) -> (String, Vec<String>) {
    (
        plain_path(&sidecar.node).to_string_lossy().to_string(),
        sidecar.args(),
    )
}

/// The `.mcp.json` at `dir`, parsed, or an empty object when there is none.
///
/// Shared by the writer and the reader below so the refusal on a file that is
/// not JSON is one sentence rather than two: the launch reads the file before
/// it writes it, and hearing two different complaints about one file would not
/// tell the person anything the first one did not.
fn read_config(path: &Path) -> Result<Value, String> {
    if !path.exists() {
        return Ok(Value::Object(Map::new()));
    }
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("Failed to read {}: {e}", path.display()))?;
    // Truncating a file that failed to parse would destroy whatever it held.
    let root: Value = serde_json::from_str(&text).map_err(|e| {
        format!(
            "{} exists but is not valid JSON ({e}). Fix or move it before starting a session.",
            path.display()
        )
    })?;
    if !root.is_object() {
        return Err(format!("{} is not a JSON object.", path.display()));
    }
    Ok(root)
}

/// Whether one `.mcp.json` entry survives a registration into `room_url`.
///
/// Entries this app wrote in an earlier run can never connect: the room binds a
/// fresh port every run, so their address is dead. Entries carrying the current
/// address are live siblings — the other sessions of this run. Entries with no
/// `PULLCEPT_ROOM_URL` at all are not ours to judge, whatever they are named.
///
/// One predicate rather than two, because `other_room_servers` answers for the
/// file as the registration will leave it and runs before the write. A second
/// copy of this rule would let the list name an entry the write then removed.
fn survives_registration(name: &str, entry: &Value, room_url: &str) -> bool {
    if !name.starts_with(SERVER_PREFIX) {
        return true;
    }
    match entry
        .get("env")
        .and_then(|env| env.get("PULLCEPT_ROOM_URL"))
    {
        Some(Value::String(url)) => url == room_url,
        _ => true,
    }
}

/// The room registrations in `dir` that a launch of `own_server_name` must not
/// start, as the registration into `room_url` will leave the file.
///
/// Every `SERVER_PREFIX` key except this account's own, including one carrying
/// no room address of ours: the CLI starts what the file enables, and it does
/// not consult us about whose entry it is. Enumerated from the file rather than
/// derived from the account list, because an account deleted from the app, or a
/// registration written by some other route, is in the file and not in the list
/// — and it is the file the CLI reads.
///
/// Answers for the post-registration file while running before it: the write
/// only removes entries `survives_registration` rejects and inserts
/// `own_server_name`, which is excluded here either way. Running before means
/// the launch can refuse without having written anything (`--settings` already
/// in the launch options), and a refusal that had already registered would
/// leave behind exactly the entry this issue is about.
pub fn other_room_servers(
    dir: &Path,
    room_url: &str,
    own_server_name: &str,
) -> Result<Vec<String>, String> {
    let root = read_config(&dir.join(".mcp.json"))?;
    let Some(servers) = root.get("mcpServers").and_then(Value::as_object) else {
        return Ok(Vec::new());
    };
    Ok(servers
        .iter()
        .filter(|(name, entry)| {
            name.starts_with(SERVER_PREFIX)
                && name.as_str() != own_server_name
                && survives_registration(name, entry, room_url)
        })
        .map(|(name, _)| name.clone())
        .collect())
}

/// Merge the room server into the `.mcp.json` at `dir`, preserving whatever
/// else is there. Returns the path written.
///
/// This writes into the user's own project directory, because project scope is
/// where a Claude Code MCP server is normally registered. Only this one key is
/// touched; existing servers and unrelated top-level keys survive verbatim.
pub fn register_sidecar(dir: &Path, room: &RoomRegistration<'_>) -> Result<PathBuf, String> {
    let (command, args) = spawn_form(room.sidecar);
    let server_name = server_name_for(room.account_id, room.room_id);

    let path = dir.join(".mcp.json");
    let mut root = read_config(&path)?;
    let obj = root.as_object_mut().expect("read_config checked this");
    let servers = obj
        .entry("mcpServers")
        .or_insert_with(|| Value::Object(Map::new()));
    if !servers.is_object() {
        return Err(format!("{} has a non-object mcpServers.", path.display()));
    }

    let servers = servers.as_object_mut().expect("checked above");

    // Left in place, a dead entry would have every CLI started in this
    // directory spawn a sidecar that retries nothing forever, and the file
    // would grow by one key per account ever launched here. What survives is
    // `survives_registration`, which `other_room_servers` reads the file
    // through as well.
    servers.retain(|name, entry| survives_registration(name, entry, room.room_url));

    let mut env = Map::new();
    env.insert("PULLCEPT_ROOM_URL".into(), json!(room.room_url));
    env.insert("PULLCEPT_ROOM_TOKEN".into(), json!(room.token));
    env.insert("PULLCEPT_AGENT_NAME".into(), json!(room.agent_name));
    // Unconditional, unlike the hue: a launch always knows which account it is
    // launching, so an absent key here would mean the launch lost it rather
    // than that nobody declared one. Absent on the wire stays a real state —
    // it is what a connection with no account behind it sends (#59).
    env.insert("PULLCEPT_ACCOUNT_ID".into(), json!(room.account_id));
    // Which room this session is in. The address is shared by every room of
    // the run, so without this a connection could not say where it is (#141).
    env.insert(ROOM_ID_ENV.into(), json!(room.room_id));
    // Only when declared. An undeclared participant is a participant the room
    // derives a hue for, which is not the same state as one who chose that hue.
    if let Some(hue) = room.agent_hue {
        env.insert("PULLCEPT_AGENT_HUE".into(), json!(format!("{hue:.1}")));
    }
    // Only when true, and absence is the other half rather than a launch that
    // lost it: every launch rewrites this entry whole, so a key left over from
    // a run where it did hold cannot survive into one where it does not.
    if room.unseen_history {
        env.insert("PULLCEPT_UNSEEN_HISTORY".into(), json!("1"));
    }

    servers.insert(
        server_name,
        json!({
            "command": command,
            "args": args,
            "env": Value::Object(env),
        }),
    );

    let text = serde_json::to_string_pretty(&root)
        .map_err(|e| format!("Failed to serialize {}: {e}", path.display()))?;
    std::fs::write(&path, text).map_err(|e| format!("Failed to write {}: {e}", path.display()))?;

    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    struct Scratch(PathBuf);

    impl Scratch {
        fn new() -> Self {
            let dir = std::env::temp_dir().join(format!("pullcept-test-{}", Uuid::new_v4()));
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

    const ENTRY: &str = "C:/pullcept/sidecar/src/index.ts";
    const RUNNER: &str = "C:/pullcept/node_modules/tsx/dist/cli.mjs";
    /// The account `Lin` is launched from. Opaque here as it is in the app: a
    /// test that read a name out of it would be testing the wrong key.
    const LIN: &str = "8f14e45f-ceea-467a-b160-6f14e45fceea";
    const LAY: &str = "2b1c9a70-3d4e-4f80-91a2-b3c4d5e6f708";
    /// The room — the topic — a launch goes into. Opaque, like the accounts.
    const ROOM: &str = "5d41402a-bc4b-4a76-b971-9d911017c592";
    /// A second topic, open at the same time as the first (#141).
    const OTHER_ROOM: &str = "7e2b0a9c-1f3d-4c5e-8a6b-0c1d2e3f4a5b";

    /// The development tree's sidecar: `node` by name, through tsx.
    fn dev_sidecar() -> Sidecar {
        Sidecar {
            node: PathBuf::from("node"),
            runner: Some(PathBuf::from(RUNNER)),
            entry: PathBuf::from(ENTRY),
        }
    }

    fn registration(sidecar: &Sidecar) -> RoomRegistration<'_> {
        RoomRegistration {
            room_url: "ws://127.0.0.1:1234",
            token: "tok",
            account_id: LIN,
            room_id: ROOM,
            agent_name: "Lin",
            agent_hue: None,
            unseen_history: false,
            sidecar,
        }
    }

    fn read(path: &Path) -> Value {
        serde_json::from_str(&std::fs::read_to_string(path).expect("read")).expect("parse")
    }

    #[test]
    fn registers_the_room_server_when_no_config_exists() {
        let scratch = Scratch::new();
        let sidecar = dev_sidecar();
        let path = register_sidecar(scratch.path(), &registration(&sidecar)).expect("register");

        let json = read(&path);
        let server = &json["mcpServers"][server_name_for(LIN, ROOM)];
        assert_eq!(server["env"]["PULLCEPT_ROOM_URL"], "ws://127.0.0.1:1234");
        assert_eq!(server["env"]["PULLCEPT_ROOM_TOKEN"], "tok");
        assert_eq!(server["env"]["PULLCEPT_AGENT_NAME"], "Lin");
        // The id the sidecar declares in `hello`, so the room can carry it on
        // the seat and the screen can match a participant to one of its
        // accounts without matching on a name (#59). The id, not the key
        // derived from it: the key is a `.mcp.json` concern, and the room has
        // no way back from it to the account.
        assert_eq!(server["env"]["PULLCEPT_ACCOUNT_ID"], LIN);
        // The room this session is in, which the sidecar names in `hello`: one
        // address serves every room of the run, so the address cannot (#141).
        assert_eq!(server["env"]["PULLCEPT_ROOM_ID"], ROOM);
        // The launch puts the same name on the CLI's process, and an account
        // may not override it there (#264): one name for both halves.
        assert_eq!(ROOM_ID_ENV, "PULLCEPT_ROOM_ID");
        assert!(APP_LAUNCH_ENV.contains(&ROOM_ID_ENV));
        // Undeclared is the key absent, not a default value: a hue written here
        // would be a declaration this participant never made.
        assert!(
            !server["env"]
                .as_object()
                .expect("env")
                .contains_key("PULLCEPT_AGENT_HUE"),
            "an undeclared hue must leave no key behind"
        );

        // Absolute paths and nothing looked up by name: the CLI runs this from
        // the user's own directory, where `npx tsx` found no tsx and asked to
        // install one (#22).
        assert_eq!(server["command"], "node");
        assert_eq!(
            server["args"].as_array().expect("args"),
            &vec![
                Value::String(RUNNER.to_string()),
                Value::String(ENTRY.to_string()),
            ]
        );
    }

    #[test]
    fn an_installed_app_registers_its_own_node_and_the_bundled_entry() {
        // The installed app has no tsx and maybe no `node` on PATH: the
        // Node.js it ships runs the bundled entry, and nothing else (#699).
        // A path holding a space is carried as it is: `.mcp.json` is spawned
        // without a shell.
        let scratch = Scratch::new();
        let sidecar = Sidecar {
            node: PathBuf::from(r"C:\Program Files\pullcept\node.exe"),
            runner: None,
            entry: PathBuf::from(r"C:\Program Files\pullcept\sidecar\index.mjs"),
        };
        let path = register_sidecar(scratch.path(), &registration(&sidecar)).expect("register");
        let server = &read(&path)["mcpServers"][server_name_for(LIN, ROOM)];
        assert_eq!(server["command"], r"C:\Program Files\pullcept\node.exe");
        assert_eq!(
            server["args"],
            json!([r"C:\Program Files\pullcept\sidecar\index.mjs"])
        );
        assert_eq!(
            sidecar.beside("status.mjs"),
            PathBuf::from(r"C:\Program Files\pullcept\sidecar\status.mjs")
        );
    }

    /// The installed layout as Tauri hands it over: its resource directory
    /// comes through `canonicalize` and carries the verbatim prefix (#699).
    fn verbatim_sidecar() -> Sidecar {
        Sidecar {
            node: PathBuf::from(r"\\?\C:\Users\smile\AppData\Local\pullcept\node.exe"),
            runner: None,
            entry: PathBuf::from(r"\\?\C:\Users\smile\AppData\Local\pullcept\sidecar\index.mjs"),
        }
    }

    #[test]
    fn a_verbatim_path_is_written_without_its_prefix() {
        // Node.js reads a verbatim entry as relative to the drive and stops
        // (`EISDIR … lstat 'C:'`, measured on the installed app, #699).
        for (given, plain) in [
            (r"\\?\C:\a\index.mjs", r"C:\a\index.mjs"),
            (r"\\?\d:\x", r"d:\x"),
            (r"\\?\UNC\host\share\index.mjs", r"\\host\share\index.mjs"),
            (r"C:\a\index.mjs", r"C:\a\index.mjs"),
            ("node", "node"),
            // Not a drive and not UNC: there is no plain form to write.
            (r"\\?\Volume{0}\a", r"\\?\Volume{0}\a"),
        ] {
            assert_eq!(
                plain_path(Path::new(given)),
                PathBuf::from(plain),
                "{given}"
            );
        }
        assert_eq!(
            verbatim_sidecar().plain(),
            Sidecar {
                node: PathBuf::from(r"C:\Users\smile\AppData\Local\pullcept\node.exe"),
                runner: None,
                entry: PathBuf::from(r"C:\Users\smile\AppData\Local\pullcept\sidecar\index.mjs"),
            }
        );
    }

    #[test]
    fn no_generated_launch_carries_a_verbatim_prefix() {
        // `.mcp.json`, the status line and a script beside the entry, each fed
        // the verbatim layout (#699).
        let scratch = Scratch::new();
        let sidecar = verbatim_sidecar();
        let path = register_sidecar(scratch.path(), &registration(&sidecar)).expect("register");
        let written = std::fs::read_to_string(&path).expect("read");
        assert!(!written.contains(r"\\\\?"), "{written}");
        let server = &read(&path)["mcpServers"][server_name_for(LIN, ROOM)];
        assert_eq!(
            server["command"],
            r"C:\Users\smile\AppData\Local\pullcept\node.exe"
        );
        assert_eq!(
            server["args"],
            json!([r"C:\Users\smile\AppData\Local\pullcept\sidecar\index.mjs"])
        );
        let status = sidecar.beside("status.mjs");
        assert_eq!(
            status,
            PathBuf::from(r"C:\Users\smile\AppData\Local\pullcept\sidecar\status.mjs")
        );
        let url = status_hook_url(1234, ROOM, LIN);
        assert_eq!(
            status_line_command(&sidecar.node, &status, &url),
            Some(format!(
                "C:/Users/smile/AppData/Local/pullcept/node.exe \
                 C:/Users/smile/AppData/Local/pullcept/sidecar/status.mjs {url}"
            ))
        );
        assert_eq!(
            line_word(Path::new(r"\\?\C:\a\node.exe")).as_deref(),
            Some("C:/a/node.exe")
        );
    }

    #[test]
    fn the_unseen_history_flag_is_written_only_for_a_seat_that_has_one() {
        // Both directions, because the sidecar reads presence: a key that stayed
        // behind from a launch where it did hold would tell the next session it
        // is missing something in a topic nobody has spoken in (#133).
        let scratch = Scratch::new();
        let sidecar = dev_sidecar();

        let path = register_sidecar(scratch.path(), &registration(&sidecar)).expect("no history");
        let json = read(&path);
        assert!(
            !json["mcpServers"][server_name_for(LIN, ROOM)]["env"]
                .as_object()
                .expect("env")
                .contains_key("PULLCEPT_UNSEEN_HISTORY"),
            "a seat with nothing behind it must leave no key"
        );

        let seated_late = RoomRegistration {
            unseen_history: true,
            ..registration(&sidecar)
        };
        let path = register_sidecar(scratch.path(), &seated_late).expect("history");
        let json = read(&path);
        assert_eq!(
            json["mcpServers"][server_name_for(LIN, ROOM)]["env"]["PULLCEPT_UNSEEN_HISTORY"],
            "1"
        );

        // And back again, on the same file: the entry is rewritten whole, so
        // the key goes when the state does.
        let path = register_sidecar(scratch.path(), &registration(&sidecar)).expect("no history");
        let json = read(&path);
        assert!(
            !json["mcpServers"][server_name_for(LIN, ROOM)]["env"]
                .as_object()
                .expect("env")
                .contains_key("PULLCEPT_UNSEEN_HISTORY"),
            "the key must not survive into a launch the state does not hold for"
        );
    }

    #[test]
    fn leaves_everything_else_in_the_config_alone() {
        // This writes into the user's own project directory. Clobbering a
        // server they configured themselves is the failure that matters here.
        let scratch = Scratch::new();
        std::fs::write(
            scratch.path().join(".mcp.json"),
            r#"{"mcpServers":{"theirs":{"command":"their-server"}},"unrelated":42}"#,
        )
        .expect("seed");

        let sidecar = dev_sidecar();
        let path = register_sidecar(scratch.path(), &registration(&sidecar)).expect("register");

        let json = read(&path);
        assert_eq!(json["mcpServers"]["theirs"]["command"], "their-server");
        assert_eq!(json["unrelated"], 42);
        assert!(json["mcpServers"][server_name_for(LIN, ROOM)].is_object());
    }

    #[test]
    fn re_registering_the_same_account_replaces_its_own_entry() {
        let scratch = Scratch::new();
        let sidecar = dev_sidecar();

        register_sidecar(scratch.path(), &registration(&sidecar)).expect("first");
        let second = RoomRegistration {
            room_url: "ws://127.0.0.1:1234",
            token: "tok2",
            account_id: LIN,
            room_id: ROOM,
            agent_name: "Lin",
            agent_hue: Some(145.0),
            unseen_history: false,
            sidecar: &sidecar,
        };
        let path = register_sidecar(scratch.path(), &second).expect("second");

        let json = read(&path);
        let server = &json["mcpServers"][server_name_for(LIN, ROOM)];
        assert_eq!(server["env"]["PULLCEPT_ROOM_TOKEN"], "tok2");
        assert_eq!(server["env"]["PULLCEPT_AGENT_HUE"], "145.0");
        assert_eq!(
            json["mcpServers"].as_object().expect("servers").len(),
            1,
            "relaunching one account must not accumulate entries"
        );
    }

    #[test]
    fn renaming_an_account_leaves_its_registration_where_it_was() {
        // The reason the key moved off the name (#53). An account's name is
        // editable, and a key derived from it moved on every edit: the entry
        // the running session was launched against would be orphaned under the
        // old key, while the CLI holding that session still names the old
        // `server:` tag on a command line nothing can go back and change.
        let scratch = Scratch::new();
        let sidecar = dev_sidecar();

        register_sidecar(scratch.path(), &registration(&sidecar)).expect("as Lin");
        let renamed = RoomRegistration {
            room_url: "ws://127.0.0.1:1234",
            token: "tok",
            account_id: LIN,
            room_id: ROOM,
            agent_name: "リン",
            agent_hue: None,
            unseen_history: false,
            sidecar: &sidecar,
        };
        let path = register_sidecar(scratch.path(), &renamed).expect("as リン");

        let json = read(&path);
        let servers = json["mcpServers"].as_object().expect("servers");
        assert_eq!(servers.len(), 1, "a rename must not open a second entry");
        assert_eq!(
            json["mcpServers"][server_name_for(LIN, ROOM)]["env"]["PULLCEPT_AGENT_NAME"],
            "リン",
            "the new name belongs in the entry the id already had"
        );
    }

    #[test]
    fn two_accounts_in_one_directory_keep_separate_entries() {
        // The failure this key scheme exists for: two sessions pointed at the
        // same working directory. Under one fixed key the second launch
        // overwrote the first one's name while that session was still running,
        // so the room heard one identity twice (#40).
        let scratch = Scratch::new();
        let sidecar = dev_sidecar();

        register_sidecar(scratch.path(), &registration(&sidecar)).expect("Lin");
        let lay = RoomRegistration {
            room_url: "ws://127.0.0.1:1234",
            token: "tok",
            account_id: LAY,
            room_id: ROOM,
            agent_name: "Lay",
            agent_hue: Some(25.0),
            unseen_history: false,
            sidecar: &sidecar,
        };
        let path = register_sidecar(scratch.path(), &lay).expect("Lay");

        let json = read(&path);
        assert_eq!(
            json["mcpServers"][server_name_for(LIN, ROOM)]["env"]["PULLCEPT_AGENT_NAME"],
            "Lin",
            "the first session's identity must survive the second launch"
        );
        assert_eq!(
            json["mcpServers"][server_name_for(LAY, ROOM)]["env"]["PULLCEPT_AGENT_NAME"],
            "Lay"
        );
        assert_eq!(json["mcpServers"].as_object().expect("servers").len(), 2);
    }

    #[test]
    fn entries_from_a_previous_run_go_and_foreign_ones_stay() {
        // The room binds a fresh port every run, so an entry carrying another
        // address is one no sidecar can reach. Left behind, every CLI started
        // in this directory would spawn one more sidecar retrying a dead port,
        // and the file would grow by one key per name ever used here.
        let scratch = Scratch::new();
        std::fs::write(
            scratch.path().join(".mcp.json"),
            r#"{"mcpServers":{
                 "pullcept-room": {"env":{"PULLCEPT_ROOM_URL":"ws://127.0.0.1:1"}},
                 "pullcept-room-lay-00000000": {"env":{"PULLCEPT_ROOM_URL":"ws://127.0.0.1:1234"}},
                 "pullcept-room-theirs": {"command":"not-ours"},
                 "theirs": {"command":"their-server"}
               }}"#,
        )
        .expect("seed");

        let sidecar = dev_sidecar();
        let path = register_sidecar(scratch.path(), &registration(&sidecar)).expect("register");

        let json = read(&path);
        let servers = json["mcpServers"].as_object().expect("servers");
        assert!(
            !servers.contains_key("pullcept-room"),
            "an entry from a previous run must go"
        );
        assert!(
            servers.contains_key("pullcept-room-lay-00000000"),
            "a live sibling of this run must stay"
        );
        assert!(
            servers.contains_key("pullcept-room-theirs"),
            "an entry with no room address of ours is not ours to remove"
        );
        assert!(servers.contains_key("theirs"));
        assert!(servers.contains_key(&server_name_for(LIN, ROOM)));
    }

    #[test]
    fn a_server_name_is_a_function_of_the_account_and_the_room() {
        assert_eq!(server_name_for(LIN, ROOM), server_name_for(LIN, ROOM));
        assert_ne!(server_name_for(LIN, ROOM), server_name_for(LAY, ROOM));
        // One account in two topics is two entries (#141, decision 4).
        assert_ne!(server_name_for(LIN, ROOM), server_name_for(LIN, OTHER_ROOM));
        assert!(server_name_for(LIN, ROOM).starts_with(SERVER_PREFIX));
        // The pair is hashed as a pair: moving characters across the boundary
        // between the two ids is a different pair, not the same concatenation.
        assert_ne!(server_name_for("ab", "c"), server_name_for("a", "bc"));
        // Total over whatever an id turns out to be, as it was over a name: an
        // input that slugs to nothing still gets a key of its own, and two that
        // slug alike still get two. The uniqueness lives in the hash, and the
        // ids the app mints do not lean on the slug for it.
        assert!(server_name_for("マスター", ROOM).starts_with("pullcept-room-"));
        assert_ne!(
            server_name_for("マスター", ROOM),
            server_name_for("ますたー", ROOM)
        );
        assert_ne!(server_name_for("Lin", ROOM), server_name_for("lin!", ROOM));
        // Nothing outside the set a console and a JSON key both leave alone.
        assert!(server_name_for("Lin さん / 2", "部屋 1")
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-'));
    }

    #[test]
    fn one_account_in_two_rooms_keeps_both_entries() {
        // The case #141 opens: a session left running in one topic while the
        // same account is started in another. Both write into the account's own
        // directory, and the second must not take the first one's room away
        // from under it — nor sweep it as dead, since both carry this run's
        // address.
        let scratch = Scratch::new();
        let sidecar = dev_sidecar();

        register_sidecar(scratch.path(), &registration(&sidecar)).expect("first room");
        let elsewhere = RoomRegistration {
            room_id: OTHER_ROOM,
            ..registration(&sidecar)
        };
        let path = register_sidecar(scratch.path(), &elsewhere).expect("second room");

        let json = read(&path);
        assert_eq!(json["mcpServers"].as_object().expect("servers").len(), 2);
        assert_eq!(
            json["mcpServers"][server_name_for(LIN, ROOM)]["env"]["PULLCEPT_ROOM_ID"],
            ROOM,
            "the first room's entry must survive the launch into the second"
        );
        assert_eq!(
            json["mcpServers"][server_name_for(LIN, OTHER_ROOM)]["env"]["PULLCEPT_ROOM_ID"],
            OTHER_ROOM
        );

        // And the session in the second room does not start the first room's
        // sidecar: it is a registration this launch is not, whoever's it is.
        assert_eq!(
            other_room_servers(
                scratch.path(),
                "ws://127.0.0.1:1234",
                &server_name_for(LIN, OTHER_ROOM)
            )
            .expect("read"),
            vec![server_name_for(LIN, ROOM)]
        );
    }

    #[test]
    fn refuses_to_overwrite_a_config_it_cannot_parse() {
        let scratch = Scratch::new();
        let seeded = "{ not json";
        std::fs::write(scratch.path().join(".mcp.json"), seeded).expect("seed");

        let sidecar = dev_sidecar();
        let err = register_sidecar(scratch.path(), &registration(&sidecar)).unwrap_err();
        assert!(err.contains("not valid JSON"), "unexpected error: {err}");
        assert_eq!(
            std::fs::read_to_string(scratch.path().join(".mcp.json")).expect("read"),
            seeded,
            "the unparseable file must be left as it was"
        );
    }

    #[test]
    fn rejects_flags_that_stop_the_terminal_being_read() {
        for arg in ["--print", "--input-format", "--output-format"] {
            let args = vec!["--verbose".to_string(), arg.to_string()];
            assert_eq!(reject_incompatible_flags(&args), Err(arg));
        }
    }

    #[test]
    fn rejects_an_incompatible_flag_written_with_an_equals_sign() {
        let args = vec!["--output-format=stream-json".to_string()];
        assert_eq!(reject_incompatible_flags(&args), Err("--output-format"));
    }

    #[test]
    fn accepts_arguments_that_do_not_touch_that_axis() {
        let args = vec!["--verbose".to_string(), "--model=opus".to_string()];
        assert_eq!(reject_incompatible_flags(&args), Ok(()));
    }

    #[test]
    fn a_channel_flag_is_the_persons_own_and_is_neither_refused_nor_added() {
        // The room loads no channel of its own any more (#195). A line naming
        // one for another server — Master's own does — runs as it was written,
        // and a line naming none gets none.
        let theirs: Vec<String> = [
            "--dangerously-skip-permissions",
            "--dangerously-load-development-channels",
            "server:github-webhook-mcp",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        assert_eq!(reject_incompatible_flags(&theirs), Ok(()));
        assert_eq!(
            reject_incompatible_flags(&["--channels".to_string()]),
            Ok(())
        );
        let line = launch_args(&theirs, None, &server_name_for(LIN, ROOM), None, &[], None);
        assert_eq!(&line[..3], theirs.as_slice());
        assert_eq!(
            line.iter()
                .filter(|arg| *arg == "--dangerously-load-development-channels")
                .count(),
            1
        );
        let bare = launch_args(&[], None, &server_name_for(LIN, ROOM), None, &[], None);
        assert!(
            !bare
                .iter()
                .any(|arg| arg.starts_with("server:") || arg.contains("channels")),
            "{bare:?}"
        );
    }

    /// This launch's own registration, as the settings tests name it.
    /// A Claude Code seat's report with a script path that passes the line.
    fn report() -> SeatReport {
        SeatReport::for_seat(
            Path::new("node"),
            &PathBuf::from("C:/pullcept/sidecar/src/status.mjs"),
            1234,
            ROOM,
            LIN,
        )
        .expect("safe path")
    }

    fn own() -> String {
        server_name_for(LIN, ROOM)
    }

    #[test]
    fn a_declared_character_rides_in_settings_json() {
        let args = settings_launch_args(
            &["--verbose".to_string()],
            Some("character_Lay"),
            &own(),
            &[],
            None,
        );
        assert_eq!(args.len(), 3);
        assert_eq!(args[0], "--verbose");
        assert_eq!(args[1], SETTINGS_FLAG);
        // The value has to parse as JSON on the other side: it is handed to the
        // CLI inline rather than written to a file anyone could look at.
        let settled: Value = serde_json::from_str(&args[2]).expect("valid JSON");
        assert_eq!(settled["outputStyle"], json!("character_Lay"));
    }

    #[test]
    fn a_character_the_line_cannot_carry_is_not_carried_and_the_launch_stands() {
        // A name holding a `"` stayed one JSON string — the value is built
        // rather than formatted — and the JSON was still the argument whose
        // contents stand outside `cmd.exe`'s quotes, where that `"` inverts the
        // parity for everything after it (#152 / #154). Refused before it gets
        // there, on the set the app's own two values in that position are held
        // to (#155 / #147).
        for name in [r#"quote"style"#, "style(1)", "a&b", "キャラクター"] {
            assert_eq!(declared_character(Some(name)), None, "{name}");
            let args = settings_launch_args(&[], Some(name), &own(), &[], None);
            let at = args
                .iter()
                .position(|arg| arg == SETTINGS_FLAG)
                .expect("the launch still stands, and still approves its own server");
            let settled: Value = serde_json::from_str(&args[at + 1]).expect("valid JSON");
            assert!(settled.get("outputStyle").is_none(), "{name}");
            assert_eq!(settled["enabledMcpjsonServers"], json!([own()]));
        }
        // The set is `line_safe_text`'s, so a name holding a space is carried.
        assert_eq!(
            declared_character(Some("character Lay")),
            Some("character Lay")
        );
    }

    #[test]
    fn the_launch_approves_its_own_room_server() {
        // The server name is per topic, so every topic is a name the CLI has
        // never been asked about, and an unapproved one holds the session at a
        // prompt before it starts. The first launch passed only because its
        // line carried the bypass flag; a resume line without it stopped
        // (#143). Approved on every line, so the two lines are one state.
        let resume = split_launch_options("--resume {session_id}");
        let line = launch_args(&resume, Some(Cli::ClaudeCode), &own(), None, &[], None);
        // And the CLI's own way of handing over an id is not added on top of
        // it: the line already names where the id goes, and a second flag would
        // hand the CLI two (#156).
        assert!(!line.iter().any(|arg| arg == "--session-id"), "{line:?}");
        let at = line
            .iter()
            .position(|arg| arg == SETTINGS_FLAG)
            .expect("a line with nothing else to declare still carries settings");
        let settled: Value = serde_json::from_str(&line[at + 1]).expect("valid JSON");
        assert_eq!(settled["enabledMcpjsonServers"], json!([own()]));
        // Only the approval: an undeclared character is not an empty style,
        // and nothing to stop is not an empty list.
        assert_eq!(settled.as_object().expect("object").len(), 1);
    }

    #[test]
    fn a_blank_character_is_not_an_empty_style() {
        // Absent and blank are one state: a cleared field must not launch
        // `{"outputStyle":""}`, which names no style at all.
        for character in [None, Some(""), Some("   ")] {
            let args =
                settings_launch_args(&["--verbose".to_string()], character, &own(), &[], None);
            let settled: Value = serde_json::from_str(&args[2]).expect("valid JSON");
            assert!(settled.get("outputStyle").is_none(), "{character:?}");
        }
        assert_eq!(declared_character(Some("  x  ")), Some("x"));
    }

    #[test]
    fn a_line_with_its_own_settings_and_nothing_else_to_declare_is_left_alone() {
        // The approval does not widen the two-`--settings` refusal: that stays
        // where a character or a sibling needs the flag, so a line that ran
        // before the approval was added runs the same after it.
        let base = vec![SETTINGS_FLAG.to_string(), r#"{"model":"x"}"#.to_string()];
        assert_eq!(settings_launch_args(&base, None, &own(), &[], None), base);
        assert_eq!(
            settings_launch_args(&base, Some("  "), &own(), &[], None),
            base
        );
        let written = vec!["--settings=C:/x/settings.json".to_string()];
        assert_eq!(
            settings_launch_args(&written, None, &own(), &[], None),
            written
        );
    }

    #[test]
    fn a_sibling_registration_is_named_as_one_this_launch_does_not_start() {
        // The launch's own entry is not on the list: a session that disabled
        // its own room server would be a session with no room (#103).
        let lay = server_name_for(LAY, ROOM);
        let args = settings_launch_args(
            &[],
            Some("character_Lin"),
            &own(),
            std::slice::from_ref(&lay),
            None,
        );
        let settled: Value = serde_json::from_str(&args[1]).expect("valid JSON");
        assert_eq!(settled["outputStyle"], json!("character_Lin"));
        assert_eq!(settled["enabledMcpjsonServers"], json!([own()]));
        assert_eq!(settled["disabledMcpjsonServers"], json!([lay]));
    }

    #[test]
    fn a_sibling_registration_puts_settings_on_a_line_with_no_character() {
        // An account with no character in a shared directory still has to stop
        // the other account's sidecar (#103).
        let lay = server_name_for(LAY, ROOM);
        let args = settings_launch_args(
            &["--verbose".to_string()],
            None,
            &own(),
            std::slice::from_ref(&lay),
            None,
        );
        assert_eq!(args[0], "--verbose");
        assert_eq!(args[1], SETTINGS_FLAG);
        let settled: Value = serde_json::from_str(&args[2]).expect("valid JSON");
        assert_eq!(settled["disabledMcpjsonServers"], json!([lay]));
        assert!(
            settled.get("outputStyle").is_none(),
            "an undeclared character must not become an empty style"
        );
    }

    #[test]
    fn the_siblings_are_read_from_the_file_as_the_registration_leaves_it() {
        // Enumerated from the file rather than from the account list: an entry
        // the app no longer has an account for is still one the CLI starts.
        let scratch = Scratch::new();
        std::fs::write(
            scratch.path().join(".mcp.json"),
            r#"{"mcpServers":{
                 "pullcept-room": {"env":{"PULLCEPT_ROOM_URL":"ws://127.0.0.1:1"}},
                 "pullcept-room-lay-00000000": {"env":{"PULLCEPT_ROOM_URL":"ws://127.0.0.1:1234"}},
                 "pullcept-room-theirs": {"command":"not-ours"},
                 "theirs": {"command":"their-server"}
               }}"#,
        )
        .expect("seed");

        let others = other_room_servers(
            scratch.path(),
            "ws://127.0.0.1:1234",
            &server_name_for(LIN, ROOM),
        )
        .expect("read");
        assert_eq!(
            others,
            vec![
                "pullcept-room-lay-00000000".to_string(),
                "pullcept-room-theirs".to_string(),
            ],
            "a live sibling and a prefixed entry of unknown origin are both started by the CLI; \
             a dead entry the registration removes is not"
        );

        // Read before the write, answering for the file after it. Registering
        // must not change what the list said.
        let sidecar = dev_sidecar();
        register_sidecar(scratch.path(), &registration(&sidecar)).expect("register");
        assert_eq!(
            other_room_servers(
                scratch.path(),
                "ws://127.0.0.1:1234",
                &server_name_for(LIN, ROOM)
            )
            .expect("read"),
            others
        );
    }

    #[test]
    fn a_directory_with_no_registrations_names_nothing() {
        let scratch = Scratch::new();
        assert!(
            other_room_servers(
                scratch.path(),
                "ws://127.0.0.1:1234",
                &server_name_for(LIN, ROOM)
            )
            .expect("read")
            .is_empty(),
            "no file is not a failure: it is a directory nothing has been registered in yet"
        );

        let sidecar = dev_sidecar();
        register_sidecar(scratch.path(), &registration(&sidecar)).expect("register");
        assert!(
            other_room_servers(
                scratch.path(),
                "ws://127.0.0.1:1234",
                &server_name_for(LIN, ROOM)
            )
            .expect("read")
            .is_empty(),
            "the only entry is this account's own, and disabling it would leave it roomless"
        );
    }

    #[test]
    fn a_config_that_is_not_json_is_refused_before_anything_is_written() {
        let scratch = Scratch::new();
        std::fs::write(scratch.path().join(".mcp.json"), "{ not json").expect("seed");
        let err = other_room_servers(
            scratch.path(),
            "ws://127.0.0.1:1234",
            &server_name_for(LIN, ROOM),
        )
        .expect_err("must refuse");
        assert!(err.contains("not valid JSON"), "{err}");
    }

    #[test]
    fn settings_written_by_hand_is_visible_to_the_caller() {
        // `=` form included: the launch refuses the pair rather than spawning a
        // line whose two `--settings` are read in an order nobody declared.
        assert!(declares_settings(&[SETTINGS_FLAG.to_string()]));
        assert!(declares_settings(&[
            "--settings=C:/x/settings.json".to_string()
        ]));
        assert!(!declares_settings(&["--verbose".to_string()]));
    }

    #[test]
    fn one_line_carries_the_room_and_the_character_together() {
        // The preview and the spawn both come through here. A site composing
        // the two halves for itself is a site the other one can drift from.
        let room = server_name_for(LIN, ROOM);
        let line = launch_args(
            &["--verbose".to_string()],
            Some(Cli::ClaudeCode),
            &room,
            Some("character_Lin"),
            &[],
            None,
        );
        // The person's own options, then what the kind's conventions carry
        // (#156 / #147), then the room's settings.
        let told = Cli::ClaudeCode
            .room_system_prompt(&room)
            .expect("a safe text");
        assert_eq!(
            line[..6],
            [
                "--verbose".to_string(),
                "--session-id".to_string(),
                SESSION_ID_PLACEHOLDER.to_string(),
                APPEND_SYSTEM_PROMPT_FLAG.to_string(),
                told,
                SETTINGS_FLAG.to_string(),
            ]
        );
        assert_eq!(line.len(), 7);
        let settled: Value = serde_json::from_str(&line[6]).expect("valid JSON");
        assert_eq!(settled["outputStyle"], json!("character_Lin"));
        // The approval rides with it, naming this account's own server (#143):
        // one fact in the `.mcp.json` key and the approval.
        assert_eq!(settled["enabledMcpjsonServers"], json!([room]));
    }

    #[test]
    fn one_line_starts_this_account_and_stops_the_others() {
        // The settings approve this session's own server and name the ones it
        // must leave alone: the same file, read twice, must not disagree about
        // which entry is whose (#103).
        let room = server_name_for(LIN, ROOM);
        let lay = server_name_for(LAY, ROOM);
        // On the kind that carries no conventions of its own, so the line is
        // the room's settings and nothing else — which is what this reads.
        let line = launch_args(
            &[],
            None,
            &room,
            Some("character_Lin"),
            std::slice::from_ref(&lay),
            None,
        );
        assert_eq!(line.len(), 2);
        assert_eq!(line[0], SETTINGS_FLAG);
        let settled: Value = serde_json::from_str(&line[1]).expect("valid JSON");
        assert_eq!(settled["enabledMcpjsonServers"], json!([room]));
        assert_eq!(settled["disabledMcpjsonServers"], json!([lay]));
        assert_ne!(
            settled["disabledMcpjsonServers"][0],
            json!(room),
            "the server this line approves must not be disabled"
        );
    }

    #[test]
    fn a_live_sibling_is_still_named_though_its_sidecar_would_refuse_the_launch() {
        // sibling-registrations R-10: the sidecar's own check of who launched
        // it (R-7) does not replace the naming. A sibling registered in this
        // run, at this room's address, is still named on both kinds that read
        // `.mcp.json`, so the CLI does not start its sidecar at all.
        let scratch = Scratch::new();
        let sidecar = dev_sidecar();
        let lay = RoomRegistration {
            account_id: LAY,
            agent_name: "Lay",
            ..registration(&sidecar)
        };
        register_sidecar(scratch.path(), &lay).expect("register Lay");
        register_sidecar(scratch.path(), &registration(&sidecar)).expect("register Lin");
        let siblings =
            other_room_servers(scratch.path(), "ws://127.0.0.1:1234", &own()).expect("siblings");
        assert_eq!(siblings, vec![server_name_for(LAY, ROOM)]);
        for cli in [None, Some(Cli::ClaudeCode)] {
            let line = launch_args(&[], cli, &own(), None, &siblings, None);
            let at = line
                .iter()
                .position(|arg| arg == SETTINGS_FLAG)
                .expect("settings");
            let settled: Value = serde_json::from_str(&line[at + 1]).expect("valid JSON");
            assert_eq!(
                settled["disabledMcpjsonServers"],
                json!(siblings),
                "{cli:?}"
            );
        }
    }

    #[test]
    fn a_reset_time_is_read_as_unix_seconds() {
        // The status line's own example (Claude Code docs, `statusline`, 2026-10-07).
        let line = json!({
            "rate_limits": {
                "five_hour": {"used_percentage": 23.5, "resets_at": 1738425600},
                "seven_day": {"used_percentage": 41.2, "resets_at": 1738857600}
            }
        });
        let limits = &line["rate_limits"];
        assert_eq!(
            epoch_seconds(&limits["five_hour"]["resets_at"]),
            Some(1738425600)
        );
        assert_eq!(
            epoch_seconds(&limits["seven_day"]["resets_at"]),
            Some(1738857600)
        );
        // A window the CLI did not send, or dropped once its reset passed.
        assert_eq!(epoch_seconds(&limits["spend_limit"]["resets_at"]), None);
        assert_eq!(
            epoch_seconds(&json!({})["rate_limits"]["five_hour"]["resets_at"]),
            None
        );
        // A fraction is taken down to its second.
        assert_eq!(epoch_seconds(&json!(1738425600.9)), Some(1738425600));
        // Nothing that is not a time.
        for value in [
            json!(null),
            json!("1738425600"),
            json!(0),
            json!(-5),
            json!(0.5),
            json!(true),
            json!(1e300),
        ] {
            assert_eq!(epoch_seconds(&value), None, "{value}");
        }
    }

    #[test]
    fn a_target_that_is_not_the_status_hook_names_no_seat() {
        assert_eq!(parse_status_hook_target("/hooks/status"), None);
        assert_eq!(parse_status_hook_target("/hooks/status/"), None);
        assert_eq!(parse_status_hook_target("/other/a/b"), None);
        assert_eq!(parse_status_hook_target("/hooks/status-x/a/b"), None);
        // The path the usage-limit hook stood on went out with it, and nothing
        // answers for it (#161).
        assert_eq!(parse_status_hook_target("/hooks/limited/a/b"), None);
        // One half is not a seat, and neither is an empty one.
        assert_eq!(parse_status_hook_target("/hooks/status/a"), None);
        assert_eq!(parse_status_hook_target("/hooks/status//b"), None);
        assert_eq!(parse_status_hook_target("/hooks/status/a/"), None);
        // A third segment names no seat: `percent_encode` writes no `/` inside
        // a half, so this is not one.
        assert_eq!(parse_status_hook_target("/hooks/status/a/b/c"), None);
        assert_eq!(parse_status_hook_target("/hooks/status/%zz/b"), None);
        // The query form #151 shipped is not read back as a seat (#152).
        assert_eq!(
            parse_status_hook_target("/hooks/status?room=a&account=b"),
            None
        );
    }

    #[test]
    fn the_status_hook_address_carries_nothing_a_windows_shell_acts_on() {
        // The address rides in the `--settings` JSON, which reaches the CLI
        // through `cmd.exe /C` on Windows, and the quoting puts every JSON
        // string's contents outside `cmd.exe`'s quotes (see `status_hook_url`).
        // A `&` there ended the launch line and no account could start (#152).
        let odd = "a&b|c<d>e^f(g)h i/j";
        let url = status_hook_url(62361, "部屋 1", odd);
        for ch in ['&', '|', '<', '>', '^', '(', ')', '"', ' '] {
            assert!(
                !url.contains(ch),
                "{ch:?} is acted on by cmd.exe and must not reach the launch line: {url}"
            );
        }
        // Encoded rather than dropped: the halves still name the seat.
        let target = url.strip_prefix("http://127.0.0.1:62361").expect("prefix");
        assert_eq!(
            parse_status_hook_target(target),
            Some(("部屋 1".to_string(), odd.to_string()))
        );
    }

    #[test]
    fn a_claude_code_line_declares_the_activity_http_hooks_and_the_session_start() {
        // The `StopFailure` entry #149 put on the line stays gone (#161). What
        // rides now are the activity hooks of #331, each HTTP, to this seat's
        // own activity address, 5 seconds — `PermissionRequest` alone longer,
        // for the room's answer (#336) — the token resolved by the CLI from
        // the environment.
        let line = launch_args(
            &[],
            Some(Cli::ClaudeCode),
            &own(),
            Some("character_Lin"),
            &[],
            Some(&report()),
        );
        let at = line
            .iter()
            .position(|arg| arg == SETTINGS_FLAG)
            .expect("settings");
        let settled: Value = serde_json::from_str(&line[at + 1]).expect("valid JSON");
        let hooks = settled["hooks"].as_object().expect("hooks");
        assert_eq!(
            hooks.keys().map(String::as_str).collect::<Vec<_>>(),
            vec![
                "PermissionRequest",
                "PostToolUse",
                "PostToolUseFailure",
                "PreToolUse",
                "SessionStart",
                "Stop",
                "StopFailure",
                "SubagentStart",
                "SubagentStop",
                "UserPromptSubmit",
            ]
        );
        assert_eq!(hooks.len(), ACTIVITY_HOOK_EVENTS.len() + 2);
        for event in ACTIVITY_HOOK_EVENTS {
            let groups = hooks[*event].as_array().expect("matcher groups");
            assert_eq!(groups.len(), 1, "{event}");
            // No matcher: every tool, every agent type.
            assert!(groups[0].get("matcher").is_none(), "{event}");
            assert_eq!(
                groups[0]["hooks"],
                json!([{
                    "type": "http",
                    "url": activity_hook_url(1234, event, ROOM, LIN),
                    "headers": { "Authorization": "Bearer ${PULLCEPT_ROOM_TOKEN}", "X-Pullcept-Claude-Launch": "${PULLCEPT_CLAUDE_LAUNCH}" },
                    "allowedEnvVars": ["PULLCEPT_ROOM_TOKEN", "PULLCEPT_CLAUDE_LAUNCH"],
                    "timeout": if *event == "PermissionRequest" { 190 } else { 5 },
                }]),
                "{event}"
            );
        }
        assert_eq!(hooks["StopFailure"][0]["matcher"], "rate_limit");
        assert_eq!(
            hooks["StopFailure"][0]["hooks"][0]["url"],
            claude_notice::url(1234, ROOM, LIN)
        );
        assert!(!hooks.contains_key("Notification"));
        // A command, for `SessionStart` takes no HTTP hook (#725). No matcher:
        // whatever started it, the conversation it names is the question.
        assert_eq!(
            hooks["SessionStart"],
            json!([{"hooks": [{
                "type": "command",
                "command": format!(
                    "node C:/pullcept/sidecar/src/claude-session.mjs {}",
                    session_hook_url(1234, ROOM, LIN)
                ),
                "timeout": 5,
            }]}])
        );
    }

    #[test]
    fn the_session_address_names_the_seat_and_no_other_path_does() {
        let url = session_hook_url(1234, ROOM, LIN);
        let target = url
            .strip_prefix("http://127.0.0.1:1234")
            .expect("the room's own port");
        let seat = Some((ROOM.to_string(), LIN.to_string()));
        assert_eq!(parse_session_hook_target(target), seat);
        assert_eq!(parse_status_hook_target(target), None);
        assert_eq!(parse_activity_hook_target(target), None);
        for other in [
            status_hook_url(1234, ROOM, LIN).replace("http://127.0.0.1:1234", ""),
            format!("{SESSION_HOOK_PATH}X/{ROOM}/{LIN}"),
            format!("{SESSION_HOOK_PATH}/{ROOM}"),
            format!("{target}/more"),
        ] {
            assert_eq!(parse_session_hook_target(&other), None, "{other}");
        }
        assert!(line_safe_word(&url));
    }

    #[test]
    fn the_activity_address_names_the_event_and_the_seat() {
        let url = activity_hook_url(1234, "PreToolUse", ROOM, LIN);
        let target = url
            .strip_prefix("http://127.0.0.1:1234")
            .expect("the address is the room's own port on loopback");
        assert_eq!(
            target,
            format!("{ACTIVITY_HOOK_PATH}/PreToolUse/{ROOM}/{LIN}")
        );
        assert_eq!(
            parse_activity_hook_target(target),
            Some(("PreToolUse", ROOM.to_string(), LIN.to_string()))
        );
        let odd = "a&b|c<d>e^f(g)h/i";
        let url = activity_hook_url(1, "SubagentStart", "部屋 1", odd);
        for ch in ['&', '|', '<', '>', '^', '(', ')', '?'] {
            assert!(!url.contains(ch), "{ch:?} in {url}");
        }
        let target = url.strip_prefix("http://127.0.0.1:1").expect("prefix");
        assert_eq!(
            parse_activity_hook_target(target),
            Some(("SubagentStart", "部屋 1".to_string(), odd.to_string()))
        );
    }

    #[test]
    fn a_target_that_is_not_a_declared_event_names_nothing() {
        let seat = format!("{ROOM}/{LIN}");
        // An event the line does not declare is not taken off the path.
        assert_eq!(
            parse_activity_hook_target(&format!("/hooks/activity/StopFailure/{seat}")),
            None
        );
        assert_eq!(
            parse_activity_hook_target(&format!("/hooks/activity/Notification/{seat}")),
            None
        );
        for event in ACTIVITY_HOOK_EVENTS {
            assert_eq!(
                parse_activity_hook_target(&format!("/hooks/activity/{event}/{seat}")),
                Some((*event, ROOM.to_string(), LIN.to_string()))
            );
        }
        assert_eq!(
            parse_activity_hook_target(&format!("/hooks/activity/pretooluse/{seat}")),
            None
        );
        assert_eq!(
            parse_activity_hook_target("/hooks/activity/PreToolUse"),
            None
        );
        assert_eq!(
            parse_activity_hook_target("/hooks/activity/PreToolUse/a"),
            None
        );
        assert_eq!(
            parse_activity_hook_target("/hooks/activity/PreToolUse/a/b/c"),
            None
        );
        assert_eq!(
            parse_activity_hook_target(&format!("/hooks/status/{seat}")),
            None
        );
        assert_eq!(
            parse_activity_hook_target(&format!("/hooks/activityX/PreToolUse/{seat}")),
            None
        );
        // And the status path does not read an activity address as a seat.
        assert_eq!(
            parse_status_hook_target(&format!("/hooks/activity/PreToolUse/{seat}")),
            None
        );
        // A query is dropped, as on the status path.
        assert_eq!(
            parse_activity_hook_target(&format!("/hooks/activity/SubagentStart/{seat}?x=1")),
            Some(("SubagentStart", ROOM.to_string(), LIN.to_string()))
        );
    }

    #[test]
    fn the_status_line_names_the_seat_it_was_launched_for() {
        // The same shape as the limit hook's address, and read back onto the
        // same pair — the status line's own JSON names the CLI's session id,
        // which is not what a seat is keyed on (#155, decision 2).
        let url = status_hook_url(1234, ROOM, LIN);
        let target = url
            .strip_prefix("http://127.0.0.1:1234")
            .expect("the address is the room's own port on loopback");
        assert_eq!(target, format!("{STATUS_HOOK_PATH}/{ROOM}/{LIN}"));
        assert_eq!(
            parse_status_hook_target(target),
            Some((ROOM.to_string(), LIN.to_string()))
        );
    }

    #[test]
    fn a_status_line_command_carries_nothing_a_shell_on_the_way_acts_on() {
        // The word set, both directions. Every character here is one `cmd.exe`
        // acts on where it stands outside the quotes — which is where the
        // contents of a JSON string stand (#152) — or one Git Bash reads as an
        // escape.
        assert!(line_safe_word("C:/pullcept/sidecar/src/status.mjs"));
        for hazard in [
            "C:/Program Files (x86)/p/status.mjs",
            "C:/a&b/status.mjs",
            "C:/a|b/status.mjs",
            "C:/a^b/status.mjs",
            "C:/a<b/status.mjs",
            "C:/a>b/status.mjs",
            // A space is refused with them: quoting the word back would take
            // the parity of the `cmd.exe` scan the other way again.
            "C:/my files/status.mjs",
            // A backslash never reaches the line — the caller folds it — and a
            // word still holding one is refused rather than repaired here.
            "C:\\pullcept\\status.mjs",
            "C:/ゆーざ/status.mjs",
            "",
        ] {
            assert!(!line_safe_word(hazard), "{hazard}");
        }
    }

    #[test]
    fn the_status_line_runs_on_the_node_the_app_ships_written_as_a_line_word() {
        // The installed app's Node.js (#699). Its long path is written as it
        // is when it passes; the app hands in the 8.3 form when it does not
        // (`session::line_path`), and that form passes with its `~`.
        let url = status_hook_url(1234, ROOM, LIN);
        let script = PathBuf::from(r"C:\Users\hal\AppData\Local\pullcept\sidecar\status.mjs");
        let node = PathBuf::from(r"C:\Users\hal\AppData\Local\pullcept\node.exe");
        assert_eq!(
            status_line_command(&node, &script, &url).as_deref(),
            Some(format!(
                "C:/Users/hal/AppData/Local/pullcept/node.exe \
                 C:/Users/hal/AppData/Local/pullcept/sidecar/status.mjs {url}"
            ))
            .as_deref()
        );
        let short = PathBuf::from(r"C:\PROGRA~1\pullcept\node.exe");
        let short_script = PathBuf::from(r"C:\PROGRA~1\pullcept\sidecar\status.mjs");
        assert_eq!(
            status_line_command(&short, &short_script, &url),
            Some(format!(
                "C:/PROGRA~1/pullcept/node.exe C:/PROGRA~1/pullcept/sidecar/status.mjs {url}"
            ))
        );
        // The long form of either is still refused, not quoted: Git Bash and
        // PowerShell share no quoting for a program path.
        let spaced = PathBuf::from(r"C:\Program Files\pullcept\node.exe");
        assert_eq!(status_line_command(&spaced, &short_script, &url), None);
        assert_eq!(
            status_line_command(&short, &PathBuf::from("C:/ゆーざ/status.mjs"), &url),
            None
        );
    }

    #[test]
    fn a_line_word_takes_a_tilde_inside_a_path_and_nothing_else_more() {
        assert_eq!(line_word(Path::new("node")).as_deref(), Some("node"));
        assert_eq!(
            line_word(Path::new(r"C:\Users\AB12~1\x.mjs")).as_deref(),
            Some("C:/Users/AB12~1/x.mjs")
        );
        // At the start Bash would expand it to a home directory.
        assert_eq!(line_word(Path::new("~/x.mjs")), None);
        for hazard in [
            "C:/a b/x",
            "C:/a(b)/x",
            "C:/a&b/x",
            "C:/a%b/x",
            "C:/ゆ/x",
            "C:/a\"b/x",
            "",
        ] {
            assert_eq!(line_word(Path::new(hazard)), None, "{hazard}");
        }
    }

    #[test]
    fn the_status_line_rides_in_settings_and_names_the_script_and_the_seat() {
        let url = status_hook_url(1234, ROOM, LIN);
        let script = PathBuf::from(r"C:\pullcept\sidecar\src\status.mjs");
        let command = status_line_command(Path::new("node"), &script, &url)
            .expect("a path with nothing to escape");
        // Forward slashes: Git Bash eats an unquoted `\` before the script is
        // ever run (Claude Code docs, `statusline`, read 2026-09-17).
        assert_eq!(
            command,
            format!("node C:/pullcept/sidecar/src/status.mjs {url}")
        );
        let report =
            SeatReport::for_seat(Path::new("node"), &script, 1234, ROOM, LIN).expect("safe path");
        assert_eq!(report.status_command, command);
        let line = launch_args(&[], Some(Cli::ClaudeCode), &own(), None, &[], Some(&report));
        let at = line
            .iter()
            .position(|arg| arg == SETTINGS_FLAG)
            .expect("settings");
        let settled: Value = serde_json::from_str(&line[at + 1]).expect("valid JSON");
        assert_eq!(settled["statusLine"]["type"], json!("command"));
        assert_eq!(settled["statusLine"]["command"], json!(command));
        // The token is not on the line, and neither is the variable that would
        // resolve to it: the script reads it out of the environment the launch
        // set, rather than being handed it the way the hook's header is.
        assert!(!command.contains(ROOM_TOKEN_ENV), "{command}");
        assert!(!command.contains("Bearer"), "{command}");
    }

    #[test]
    fn the_whole_settings_argument_carries_nothing_cmd_exe_acts_on() {
        // What the two word-level checks above are for, asserted on the thing
        // that actually reaches `cmd.exe`: the composed `--settings` value,
        // with everything this launch declares on it at once.
        //
        // `"` is not in the set. `cmd.exe` counts quotes rather than acting on
        // them, and the JSON cannot be written without them — the parity that
        // counting produces is what puts these contents outside the quotes in
        // the first place (`status_hook_url`), which is why the rest of the set
        // is checked here at all (#152).
        let lay = server_name_for(LAY, ROOM);
        let report = SeatReport::for_seat(
            Path::new("node"),
            &PathBuf::from("C:/pullcept/sidecar/src/status.mjs"),
            62361,
            ROOM,
            LIN,
        )
        .expect("safe path");
        let command = report.status_command.clone();
        let line = launch_args(
            &[],
            Some(Cli::ClaudeCode),
            &own(),
            Some("character_Lin"),
            std::slice::from_ref(&lay),
            Some(&report),
        );
        let at = line
            .iter()
            .position(|arg| arg == SETTINGS_FLAG)
            .expect("settings");
        let settings = &line[at + 1];
        for ch in ['&', '|', '<', '>', '^', '(', ')'] {
            assert!(
                !settings.contains(ch),
                "{ch:?} is acted on by cmd.exe and must not reach the launch line: {settings}"
            );
        }
        // And it is still JSON on the other side.
        let settled: Value = serde_json::from_str(settings).expect("valid JSON");
        assert_eq!(settled["statusLine"]["command"], json!(command));
        assert_eq!(settled["enabledMcpjsonServers"], json!([own()]));
    }

    #[test]
    fn a_script_path_that_cannot_be_written_onto_the_line_carries_no_status_line() {
        // The launch still runs; the panel's five values read `—` for that
        // seat. Refusing the line instead would be #151 again.
        let url = status_hook_url(1234, ROOM, LIN);
        let script = PathBuf::from(r"C:\Program Files (x86)\pullcept\status.mjs");
        assert_eq!(status_line_command(Path::new("node"), &script, &url), None);
        let line = launch_args(&[], Some(Cli::ClaudeCode), &own(), None, &[], None);
        let at = line
            .iter()
            .position(|arg| arg == SETTINGS_FLAG)
            .expect("settings");
        let settled: Value = serde_json::from_str(&line[at + 1]).expect("valid JSON");
        assert!(settled.get("statusLine").is_none());
    }

    #[test]
    fn a_line_left_alone_for_its_own_settings_carries_no_status_line_either() {
        // Same exception as the approval and the hook: a line that ran before
        // this was added runs the same after it (#143 / #149 / #155).
        // The activity hooks ride with the status line, so they are left off
        // with it (#325).
        let base = vec![SETTINGS_FLAG.to_string(), r#"{"model":"x"}"#.to_string()];
        assert_eq!(
            settings_launch_args(&base, None, &own(), &[], Some(&report())),
            base
        );
    }

    #[test]
    fn splits_launch_options_keeping_quoted_arguments_whole() {
        assert_eq!(
            split_launch_options("  --a   --b=1  "),
            vec!["--a".to_string(), "--b=1".to_string()]
        );
        // A Windows path with spaces is one argument, and its backslashes are
        // literal rather than escapes.
        assert_eq!(
            split_launch_options(r#"--add-dir "C:\Program Files\x" --flag"#),
            vec![
                "--add-dir".to_string(),
                r"C:\Program Files\x".to_string(),
                "--flag".to_string(),
            ]
        );
        assert!(split_launch_options("   ").is_empty());
        // An empty quoted argument is an argument, not nothing.
        assert_eq!(
            split_launch_options("--x \"\""),
            vec!["--x".to_string(), String::new()]
        );
    }

    #[test]
    fn the_launch_approves_the_server_the_config_registers() {
        // The approval and the `.mcp.json` key are one fact in two places; a
        // drift between them is a session held at the CLI's "New MCP server
        // found" prompt, with no `say_to_room` to answer through.
        let scratch = Scratch::new();
        let sidecar = dev_sidecar();
        let path = register_sidecar(scratch.path(), &registration(&sidecar)).expect("register");
        let registered = read(&path)["mcpServers"]
            .as_object()
            .expect("servers")
            .keys()
            .next()
            .expect("one entry")
            .clone();

        let args = launch_args(
            &["--verbose".to_string()],
            None,
            &server_name_for(LIN, ROOM),
            None,
            &[],
            None,
        );
        assert_eq!(
            args[..2],
            ["--verbose".to_string(), SETTINGS_FLAG.to_string()]
        );
        let settled: Value = serde_json::from_str(&args[2]).expect("valid JSON");
        assert_eq!(settled["enabledMcpjsonServers"], json!([registered]));
    }

    #[test]
    fn the_approval_rides_the_line_and_no_settings_file_is_written() {
        // room-registration R-7: the approval is an inline value for this one
        // launch, and the working directory's `settings.local.json` is not
        // written — neither by the registration nor by composing the line.
        let scratch = Scratch::new();
        let sidecar = dev_sidecar();
        register_sidecar(scratch.path(), &registration(&sidecar)).expect("register");
        for cli in [None, Some(Cli::ClaudeCode)] {
            let line = launch_args(&[], cli, &own(), None, &[], None);
            let at = line
                .iter()
                .position(|arg| arg == SETTINGS_FLAG)
                .expect("the line carries settings");
            // The value is the settings themselves, not a path to a file.
            let settled: Value = serde_json::from_str(&line[at + 1]).expect("inline JSON");
            assert_eq!(settled["enabledMcpjsonServers"], json!([own()]));
        }
        assert!(!scratch.path().join(".claude").exists());
        let entries: Vec<_> = std::fs::read_dir(scratch.path())
            .expect("dir")
            .map(|entry| entry.expect("entry").file_name())
            .collect();
        assert_eq!(entries, vec![std::ffi::OsString::from(".mcp.json")]);
    }

    #[test]
    fn a_rejection_the_person_wrote_is_left_in_their_file() {
        // room-registration R-8: a name the person refused sits in
        // `disabledMcpjsonServers` of `settings.local.json`. Registering and
        // composing the line leave that file as it was; that the CLI then lets
        // the refusal win over the inline approval is the CLI's behavior.
        let scratch = Scratch::new();
        let claude = scratch.path().join(".claude");
        std::fs::create_dir_all(&claude).expect("dir");
        let local = claude.join("settings.local.json");
        let written = format!(
            "{{\n  \"disabledMcpjsonServers\": [\"{}\"],\n  \"x\": 1\n}}\n",
            own()
        );
        std::fs::write(&local, &written).expect("write");
        let sidecar = dev_sidecar();
        register_sidecar(scratch.path(), &registration(&sidecar)).expect("register");
        let disabled =
            other_room_servers(scratch.path(), "ws://127.0.0.1:1234", &own()).expect("siblings");
        let line = launch_args(&[], Some(Cli::ClaudeCode), &own(), None, &disabled, None);
        assert!(line.iter().any(|arg| arg == SETTINGS_FLAG));
        assert_eq!(std::fs::read_to_string(&local).expect("read"), written);
        let names: Vec<_> = std::fs::read_dir(&claude)
            .expect("dir")
            .map(|entry| entry.expect("entry").file_name())
            .collect();
        assert_eq!(names, vec![std::ffi::OsString::from("settings.local.json")]);
    }

    #[test]
    fn a_session_id_is_substituted_wherever_the_account_wrote_it() {
        let args = split_launch_options("--resume {session_id} --verbose");
        let filled = substitute_session_id(&args, "0f5a-uuid");
        assert_eq!(filled, vec!["--resume", "0f5a-uuid", "--verbose"]);
    }

    #[test]
    fn a_session_id_is_substituted_inside_one_argument_too() {
        let args = split_launch_options("--session-id={session_id}");
        let filled = substitute_session_id(&args, "0f5a-uuid");
        assert_eq!(filled, vec!["--session-id=0f5a-uuid"]);
    }

    #[test]
    fn options_with_no_placeholder_declare_no_session_id() {
        let args = split_launch_options("--dangerously-skip-permissions");
        assert!(!declares_session_id(&args));
        assert_eq!(substitute_session_id(&args, "0f5a-uuid"), args);
    }

    #[test]
    fn options_naming_the_placeholder_declare_a_session_id() {
        assert!(declares_session_id(&split_launch_options(
            "--session-id {session_id}"
        )));
    }

    /// Both directories were read off a running install (2026-08-29), and they
    /// are what fixes the rule: the drive's colon and each separator are one
    /// dash apiece, so the leading `C:` leaves two.
    #[test]
    fn the_transcript_of_a_session_sits_under_the_slug_of_its_directory() {
        let home = PathBuf::from(r"C:\Users\smile");
        assert_eq!(
            transcript_path(&home, Path::new(r"C:\Users\smile\Code"), "0f5a-uuid"),
            Some(
                home.join(".claude")
                    .join("projects")
                    .join("C--Users-smile-Code")
                    .join("0f5a-uuid.jsonl")
            )
        );
        assert_eq!(
            transcript_path(&home, Path::new(r"C:\Users\smile\Claude"), "0f5a-uuid"),
            Some(
                home.join(".claude")
                    .join("projects")
                    .join("C--Users-smile-Claude")
                    .join("0f5a-uuid.jsonl")
            )
        );
    }

    /// The fold is not of separators. A dot, a space and a character with no
    /// ASCII spelling all go the same way, which is why the rule is written as
    /// what survives rather than as what is replaced. The last of them takes
    /// two dashes and not one: it is one character here and two units in the
    /// language the rule is written in.
    #[test]
    fn every_character_that_is_not_a_letter_or_a_digit_folds_into_a_dash() {
        let home = PathBuf::from(r"C:\Users\smile");
        assert_eq!(
            transcript_path(&home, Path::new(r"C:\Users\smile\my code.v2\部屋\😀"), "id"),
            Some(
                home.join(".claude")
                    .join("projects")
                    .join("C--Users-smile-my-code-v2------")
                    .join("id.jsonl")
            )
        );
    }

    /// A path the CLI would shorten names no file this app can predict, and the
    /// answer says so rather than pointing at one that is not there.
    #[test]
    fn a_directory_too_long_to_spell_out_names_no_transcript() {
        let long = format!("C:\\{}", "d".repeat(SLUG_LIMIT));
        assert_eq!(
            transcript_path(Path::new("C:\\home"), Path::new(&long), "id"),
            None
        );
        let edge = format!("C:\\{}", "d".repeat(SLUG_LIMIT - 3));
        assert!(transcript_path(Path::new("C:\\home"), Path::new(&edge), "id").is_some());
    }

    /// The layout above is one CLI's, and the way in is that CLI (#156). The
    /// two answers are the same answer, which is what keeps the kind from
    /// having a layout of its own to drift from.
    #[test]
    fn the_transcript_a_kind_names_is_the_layout_of_the_cli_it_names() {
        let home = PathBuf::from(r"C:\Users\smile");
        let cwd = Path::new(r"C:\Users\smile\Code");
        assert_eq!(
            Cli::ClaudeCode.transcript_path(&home, cwd, "0f5a-uuid"),
            transcript_path(&home, cwd, "0f5a-uuid")
        );
    }

    /// The one inference, and what it reads (#156, 決定4). An account saved
    /// before the kinds were split says nothing about which CLI it launches
    /// except by the command it launches.
    #[test]
    fn a_launch_command_names_the_cli_it_is() {
        assert_eq!(Cli::of_command("claude"), Some(Cli::ClaudeCode));
        assert_eq!(Cli::of_command("claude.exe"), Some(Cli::ClaudeCode));
        assert_eq!(Cli::of_command("Claude.CMD"), Some(Cli::ClaudeCode));
        assert_eq!(
            Cli::of_command(r"C:\Users\smile\AppData\claude.exe"),
            Some(Cli::ClaudeCode)
        );
        assert_eq!(
            Cli::of_command("/usr/local/bin/claude"),
            Some(Cli::ClaudeCode)
        );
        assert_eq!(Cli::of_command("  claude  "), Some(Cli::ClaudeCode));
        // Not the word wherever it appears: a different program is a different
        // program, and the kind it gets is the one that assumes nothing.
        assert_eq!(Cli::of_command("claude-wrapper"), None);
        assert_eq!(Cli::of_command("codex"), Some(Cli::CodexCli));
        assert_eq!(Cli::of_command(""), None);
    }

    /// The failure this split is for: the id reached no CLI because nobody had
    /// typed the flag. The kind types it now (#156).
    #[test]
    fn the_claude_code_kind_hands_over_the_session_id_itself() {
        let base = split_launch_options("--dangerously-skip-permissions");
        let line = session_id_launch_args(&base, Some(Cli::ClaudeCode));
        assert_eq!(
            line,
            vec![
                "--dangerously-skip-permissions",
                "--session-id",
                "{session_id}"
            ]
        );
        // And it is the placeholder that lands there, so the one substitution
        // over the composed line fills it.
        assert!(declares_session_id(&line));
        assert_eq!(
            substitute_session_id(&line, "0f5a-uuid")
                .last()
                .map(String::as_str),
            Some("0f5a-uuid")
        );
    }

    /// 決定5: the kind that names no CLI keeps the line it had before the split
    /// — the room's own halves, and nothing this app knows about a CLI.
    #[test]
    fn a_kind_naming_no_cli_is_handed_nothing_of_the_apps() {
        let base = split_launch_options("--dangerously-skip-permissions");
        assert_eq!(session_id_launch_args(&base, None), base);

        let line = launch_args(&base, None, &own(), None, &[], Some(&report()));
        let at = line
            .iter()
            .position(|arg| arg == SETTINGS_FLAG)
            .expect("settings");
        let settled: Value = serde_json::from_str(&line[at + 1]).expect("valid JSON");
        // The room's own approval still rides: that is what every session in
        // the room needs, whatever CLI it is (#143).
        assert_eq!(settled["enabledMcpjsonServers"], json!([own()]));
        assert!(settled.get("hooks").is_none(), "{settled}");
        assert!(settled.get("statusLine").is_none(), "{settled}");
        // And neither is it told what the room's tool is called: the flag that
        // would carry it is Claude Code's, and an unknown flag ends a launch
        // (#147).
        assert!(
            !line.iter().any(|arg| arg == APPEND_SYSTEM_PROMPT_FLAG),
            "{line:?}"
        );
    }

    /// The failure #167 observed: a resumed session came back without
    /// `--dangerously-skip-permissions`, because the resume line was the CLI's
    /// way back and nothing else.
    #[test]
    fn a_resume_line_carries_the_accounts_launch_options() {
        let resume = split_launch_options("--resume {session_id}");
        let options = split_launch_options(
            "--dangerously-skip-permissions --dangerously-load-development-channels server:github-webhook-mcp --rc",
        );
        let line = resume_launch_args(&resume, &options, Cli::ClaudeCode);
        assert_eq!(
            line,
            vec![
                "--resume",
                "{session_id}",
                "--dangerously-skip-permissions",
                "--dangerously-load-development-channels",
                "server:github-webhook-mcp",
                "--rc",
            ]
        );
        // Still the one place for an id, so the composition hands the CLI no
        // `--session-id` beside `--resume`.
        let composed = launch_args(&line, Some(Cli::ClaudeCode), &own(), None, &[], None);
        assert!(
            !composed.iter().any(|arg| arg == "--session-id"),
            "{composed:?}"
        );
        assert_eq!(
            &composed[..3],
            &["--resume", "{session_id}", "--dangerously-skip-permissions"]
        );
    }

    /// 制約: the convention's own flag names an id, and the resume words
    /// already name one.
    #[test]
    fn a_resume_line_does_not_carry_the_session_id_flag() {
        let resume = split_launch_options("--resume {session_id}");
        for written in [
            "--verbose --session-id {session_id}",
            "--verbose --session-id={session_id}",
        ] {
            let line = resume_launch_args(&resume, &split_launch_options(written), Cli::ClaudeCode);
            assert_eq!(
                line,
                vec!["--resume", "{session_id}", "--verbose"],
                "{written}"
            );
        }
    }

    /// 制約: options the line cannot carry are left off whole, as on a fresh
    /// launch — and the way back stays on the line (#154).
    #[test]
    fn options_the_line_cannot_carry_cost_the_options_not_the_resume() {
        let resume = split_launch_options("--resume {session_id}");
        let options = split_launch_options(r#"--dangerously-skip-permissions --add-dir "C:\a&b""#);
        let line = resume_launch_args(&resume, &options, Cli::ClaudeCode);
        assert_eq!(line, vec!["--resume", "{session_id}"]);
        let composed = launch_args(&line, Some(Cli::ClaudeCode), &own(), None, &[], None);
        assert_eq!(&composed[..2], &["--resume", "{session_id}"]);
    }

    /// Either spelling of the flag is somewhere to put an id, so neither is
    /// given a second one. Both are what the migration takes back out.
    #[test]
    fn a_line_that_already_names_the_flag_is_not_given_a_second_one() {
        for written in [
            "--session-id {session_id}",
            "--session-id=abc",
            "--session-id abc",
        ] {
            let base = split_launch_options(written);
            assert_eq!(
                session_id_launch_args(&base, Some(Cli::ClaudeCode)),
                base,
                "{written}"
            );
        }
    }

    /// The field is the person's again, so what the conventions now carry comes
    /// back out of it (#156, 決定3).
    #[test]
    fn the_conventions_take_their_own_argument_back_out_of_the_options() {
        let written = split_launch_options(
            "--dangerously-skip-permissions --session-id {session_id} --verbose",
        );
        assert_eq!(
            Cli::ClaudeCode.without_session_id_args(&written),
            vec!["--dangerously-skip-permissions", "--verbose"]
        );
        let joined = split_launch_options("--session-id={session_id} --verbose");
        assert_eq!(
            Cli::ClaudeCode.without_session_id_args(&joined),
            vec!["--verbose"]
        );
        // Nothing of the person's own goes with it.
        let theirs = split_launch_options("--verbose");
        assert_eq!(Cli::ClaudeCode.without_session_id_args(&theirs), theirs);
    }

    /// What an account saved before the split is read as, across the four
    /// states it can be in (#156, 決定4 / 決定6).
    #[test]
    fn an_account_with_a_way_back_of_its_own_keeps_it_and_the_generic_kind() {
        let theirs = "claude --resume {session_id} --dangerously-skip-permissions";
        assert_eq!(migrated_cli("claude", Some(theirs)), None);
        // The line the kind itself would use says nothing the kind does not,
        // so it is not a line of their own.
        assert_eq!(
            migrated_cli("claude", Cli::ClaudeCode.resume_command()),
            Some(Cli::ClaudeCode)
        );
        assert_eq!(migrated_cli("claude", None), Some(Cli::ClaudeCode));
        // Cleared on screen arrives as an empty string, and that is the same
        // state as never having written one.
        assert_eq!(migrated_cli("claude", Some("  ")), Some(Cli::ClaudeCode));
        // A command this app knows nothing about, whatever it carries.
        assert_eq!(migrated_cli("codex", None), Some(Cli::CodexCli));
        assert_eq!(migrated_cli("codex", Some(theirs)), None);
    }

    /// What the app calls its kinds, as the test's stand-in for the enum the
    /// app hands in. The migration is told these rather than spelling them.
    fn kind_of_cli(cli: Option<Cli>) -> Value {
        match cli {
            Some(Cli::ClaudeCode) => json!("claude_code"),
            Some(Cli::CodexCli) => json!("codex_cli"),
            None => json!("cli"),
        }
    }

    fn migrated(raw: &str) -> Value {
        let mut root: Value = serde_json::from_str(raw).expect("valid JSON");
        migrate_account_kinds(&mut root, "ai", kind_of_cli);
        root
    }

    /// The shape read off a running install (2026-09-17): the session id was
    /// written into the launch options by hand and the resume line said what
    /// the kind now says. Both come back out, and nothing else moves (#156).
    #[test]
    fn an_account_saved_before_the_split_moves_onto_the_kind_of_its_command() {
        let root = migrated(
            r#"{"accounts":[{
                "id":"a","name":"Claude Lay","command":"claude",
                "args":["--dangerously-skip-permissions","--session-id","{session_id}"],
                "cwd":"C:\\Users\\smile\\Claude","hue":250.0,"kind":"ai",
                "character":"character_Lay","resume_command":"claude --resume {session_id}"
            }]}"#,
        );
        let account = &root["accounts"][0];
        assert_eq!(account["kind"], json!("claude_code"));
        assert_eq!(account["resume_command"], Value::Null);
        assert_eq!(account["args"], json!(["--dangerously-skip-permissions"]));
        // Everything that was not about the split is where it was.
        assert_eq!(account["character"], json!("character_Lay"));
        assert_eq!(account["hue"], json!(250.0));
        assert_eq!(account["cwd"], json!(r"C:\Users\smile\Claude"));
    }

    /// 決定6, from the other side: a line of the person's own is a thing to
    /// keep, and the kind that keeps it is the one whose form shows it. Nothing
    /// of that account is rewritten.
    #[test]
    fn an_account_with_its_own_way_back_keeps_every_field_it_arrived_with() {
        let root = migrated(
            r#"{"accounts":[{
                "id":"b","command":"claude","args":["--session-id","{session_id}"],
                "kind":"ai","resume_command":"claude --resume {session_id} --verbose"
            }]}"#,
        );
        let account = &root["accounts"][0];
        assert_eq!(account["kind"], json!("cli"));
        assert_eq!(
            account["resume_command"],
            json!("claude --resume {session_id} --verbose")
        );
        assert_eq!(account["args"], json!(["--session-id", "{session_id}"]));
    }

    /// A kind that was declared is not a kind to decide, and the one value the
    /// split replaced is (#156, 決定4). An account saved before the field
    /// existed says nothing, which is the same question as the legacy value.
    #[test]
    fn only_the_accounts_that_declared_no_kind_of_their_own_are_moved() {
        let root = migrated(
            r#"{"accounts":[
                {"id":"person","command":"claude","args":[],"kind":"admin","resume_command":null},
                {"id":"declared","command":"claude","args":[],"kind":"cli","resume_command":"mine"},
                {"id":"absent","command":"claude","args":["--session-id={session_id}"]},
                {"id":"unknown","command":"other-cli","args":["--session-id","{session_id}"],"kind":"ai"}
            ]}"#,
        );
        let accounts = root["accounts"].as_array().expect("accounts");
        // A person stays a person, and their fields are not touched either.
        assert_eq!(accounts[0]["kind"], json!("admin"));
        // A declared kind stands, resume line and all.
        assert_eq!(accounts[1]["kind"], json!("cli"));
        assert_eq!(accounts[1]["resume_command"], json!("mine"));
        // No kind at all is the same question the legacy value asks.
        assert_eq!(accounts[2]["kind"], json!("claude_code"));
        assert_eq!(accounts[2]["args"], json!([]));
        // A command this app knows nothing about keeps its own line, the id it
        // passes by hand included — nothing here knows where else it would go.
        assert_eq!(accounts[3]["kind"], json!("cli"));
        assert_eq!(accounts[3]["args"], json!(["--session-id", "{session_id}"]));
    }

    /// The list under the name it had while an account was a launch recipe. A
    /// config that old would otherwise arrive with no kind on any account.
    #[test]
    fn the_account_list_is_found_under_the_name_it_was_saved_with() {
        let root = migrated(r#"{"tabs":[{"id":"a","command":"claude","args":[]}]}"#);
        assert_eq!(root["tabs"][0]["kind"], json!("claude_code"));
    }

    /// A file the typed parse is going to refuse is left for it to refuse.
    /// Rewriting the list would drop the element that says why.
    #[test]
    fn an_argument_that_is_not_a_string_is_left_where_it_is() {
        let root =
            migrated(r#"{"accounts":[{"id":"a","command":"claude","args":["--session-id",7]}]}"#);
        assert_eq!(root["accounts"][0]["kind"], json!("claude_code"));
        assert_eq!(root["accounts"][0]["args"], json!(["--session-id", 7]));
    }

    /// The way back is the kind's, and it names where the id goes — the same
    /// placeholder every other line of this app is filled through (#156, 決定6).
    #[test]
    fn a_seat_is_told_the_full_name_of_the_tool_the_room_is_spoken_to_through() {
        // The whole point is the name: a session woken only by a room post
        // calls nothing, so the tool list and the sidecar's `instructions`
        // never arrive, and it answers into its terminal (#147). A name it can
        // call before either has arrived is what this puts on the line.
        let room = server_name_for(LIN, ROOM);
        let told = Cli::ClaudeCode
            .room_system_prompt(&room)
            .expect("a safe text");
        assert!(
            told.contains(&format!("mcp__{room}__say_to_room")),
            "{told}"
        );
        // The room's tool, not the channel that delivered the post: a room
        // reached some other way does not make the text wrong (#147, 決定4).
        assert!(!told.contains("channel"), "{told}");
        // And the fact the terminal is not a way of being heard, which is the
        // half that says why the tool has to be called at all.
        assert!(
            told.contains("Terminal output does not reach the room"),
            "{told}"
        );
        // The rules themselves stay in one place, the room server's
        // `instructions`; this only points there (#301), on both kinds.
        assert!(told.contains(&format!("The detailed rules of the room are in the instructions of the room MCP server mcp__{room}. Follow them once they arrive.")), "{told}");
        assert!(!told.contains("claim"), "{told}");
        assert_eq!(Cli::CodexCli.room_system_prompt(&room), Some(told.clone()));
        // Short against the 8191-character Windows command line it rides on:
        // the longest server name this app composes still leaves the rest of
        // the line to the person's own options.
        let longest = server_name_for(&"a".repeat(64), &"b".repeat(64));
        let long = Cli::ClaudeCode
            .room_system_prompt(&longest)
            .expect("a safe text");
        assert!(long.len() < 512, "{} characters", long.len());
    }

    #[test]
    fn what_a_seat_is_told_carries_nothing_a_shell_on_the_way_acts_on() {
        // The text set, both directions. Same characters as the word set, plus
        // the space: this is a whole argument rather than a word inside the
        // `--settings` JSON, and one holding a space is what the Windows
        // quoting wraps (`line_safe_text`).
        assert!(line_safe_text("You are a participant in a Pullcept room."));
        for hazard in [
            "a & b",
            "a | b",
            "a ^ b",
            "a < b",
            "a > b",
            "(a) b",
            // A quote would invert the parity of the `cmd.exe` scan, which is
            // the break #152 shipped.
            "say \"hello\"",
            "100% done",
            "部屋へ発言する",
            "",
        ] {
            assert!(!line_safe_text(hazard), "{hazard}");
        }
        // And on the thing that actually reaches `cmd.exe`.
        let told = Cli::ClaudeCode
            .room_system_prompt(&server_name_for(LIN, ROOM))
            .expect("a safe text");
        for ch in ['&', '|', '<', '>', '^', '(', ')', '"', '%'] {
            assert!(
                !told.contains(ch),
                "{ch:?} must not reach the launch line: {told}"
            );
        }
    }

    #[test]
    fn what_the_console_acts_on_is_refused_and_what_it_reads_as_written_is_not() {
        // The set this app carries the person's own line by (#154). Every
        // character here is one `cmd.exe` acts on where it stands outside the
        // quotes, and an argument holding no space is written onto the line
        // bare (`append_quoted`).
        for hazard in [
            "C:/Program Files (x86)/cli/claude.cmd",
            "a&b",
            "a|b",
            "a^b",
            "a<b",
            "a>b",
            // Escaped as `\"` by the quoting, and counted all the same.
            r#"say"hi"#,
            "two\nlines",
        ] {
            assert!(!console_safe(hazard), "{hazard}");
        }
        // And the other direction, which is why this set is not the one above:
        // each of these is a value the person meant, and `cmd.exe` acts on none
        // of them. Holding their line to `line_safe_text` would drop all four.
        for written in [
            r"C:\Users\smile\AppData\Local\claude.cmd",
            "--model=opus",
            SESSION_ID_PLACEHOLDER,
            "--add-dir C:/ゆーざ/proj",
            // Left standing, as it is on the seat address: an undefined name
            // passes a command line untouched, and a written one was written to
            // be expanded.
            "%USERPROFILE%/proj",
            "",
        ] {
            assert!(console_safe(written), "{written}");
            assert!(!line_safe_text(written) || written.is_empty());
        }
    }

    #[test]
    fn launch_options_the_line_cannot_carry_are_left_off_whole_and_the_launch_stands() {
        // One argument fails and the field goes with it (#154, 決定3 / 決定6).
        // Not the one argument: `--add-dir` alone would take the next argument
        // on the line as its own, and the next one is this app's.
        let base = split_launch_options("--add-dir C:/Program(1) --dangerously-skip-permissions");
        assert_eq!(carried_launch_options(&base), &[] as &[String]);
        let line = launch_args(&base, Some(Cli::ClaudeCode), &own(), None, &[], None);
        assert!(
            !line.iter().any(|arg| arg.contains("Program(1)")),
            "{line:?}"
        );
        assert!(
            !line
                .iter()
                .any(|arg| arg == "--dangerously-skip-permissions"),
            "{line:?}"
        );
        // What the room itself needs is still on it: the launch is not what is
        // lost here, and the app's own additions were never the person's to
        // break.
        assert!(line.iter().any(|arg| arg == SETTINGS_FLAG), "{line:?}");
        assert!(line.iter().any(|arg| arg == "--session-id"), "{line:?}");

        // Nothing is dropped from a field the line can carry, whatever it holds.
        let base = split_launch_options(r"--add-dir C:\proj --session-id {session_id}");
        assert_eq!(carried_launch_options(&base), base.as_slice());
        let line = launch_args(&base, Some(Cli::ClaudeCode), &own(), None, &[], None);
        assert_eq!(&line[..base.len()], base.as_slice());
    }

    #[test]
    fn a_line_that_already_appends_a_system_prompt_is_not_given_a_second_one() {
        // Which of two copies of one flag a CLI reads is not something this app
        // has established — the ground the two-`--settings` refusal stands on.
        let room = server_name_for(LIN, ROOM);
        let base = split_launch_options("--append-system-prompt \"be brief\"");
        assert_eq!(
            system_prompt_launch_args(&base, Some(Cli::ClaudeCode), &room),
            base
        );
        // The file form for a harder reason: the CLI refuses a launch carrying
        // both at once, so adding to it would cost the launch rather than a
        // text nobody reads.
        let base = split_launch_options("--append-system-prompt-file=C:/p/prompt.txt");
        assert_eq!(
            system_prompt_launch_args(&base, Some(Cli::ClaudeCode), &room),
            base
        );
    }

    #[test]
    fn the_resume_line_of_a_kind_names_where_the_id_goes() {
        let line = Cli::ClaudeCode
            .resume_command()
            .expect("Claude Code resumes");
        assert!(line.contains(SESSION_ID_PLACEHOLDER), "{line}");
        let mut parts = split_launch_options(line);
        assert_eq!(parts.remove(0), "claude");
        assert!(declares_session_id(&parts), "{parts:?}");
    }
}

/// Account addressing is the optional nickname, falling back for legacy/blank settings.
pub fn address_name<'a>(name: &'a str, nickname: Option<&'a str>) -> &'a str {
    nickname
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| name.trim())
}

#[cfg(test)]
mod nickname_tests {
    #[test]
    fn optional_nickname_has_no_original_name_alias() {
        assert!(super::APP_LAUNCH_ENV.contains(&"PULLCEPT_ACCOUNT_NAME"));
        assert!(super::APP_LAUNCH_ENV.contains(&super::NO_CWD_EXE_ENV));
        assert_eq!(super::address_name("Codex Luna", Some(" Luna ")), "Luna");
        for nickname in [None, Some(""), Some("  ")] {
            assert_eq!(super::address_name(" Codex Luna ", nickname), "Codex Luna");
        }
    }
}
