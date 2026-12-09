//! The MCP servers the app runs itself, as its own client (#172).
//!
//! They are listed in one file, `mcp-servers.json` in the app's data
//! directory, in the shape Claude Desktop's `claude_desktop_config.json` gives
//! its `mcpServers`: a name, and under it `command`, `args` and `env`. The
//! window of the server's account reads the file and writes one entry back
//! (#193; the settings panel did until then, #172); the file itself is also the
//! person's to edit, which is why a write here touches the three fields it was
//! handed and nothing else in the file.
//!
//! What the window edits is text — one argument per line, one `NAME=value` per
//! line — and the reading of that text is here rather than in the screen, so
//! there is one reading of it and it is tested.
//!
//! **Each server is an account of kind `mcp`** (#193). The file stays where the
//! server is described — what is run, with what, in what environment — and
//! `config.json` holds the account: its id, its name and its colour, with the
//! entry's name as `server`. One account answers to one entry, and an entry
//! with no account is given one as the config is read (`migrate_accounts`),
//! so a server added to the file by hand is an account the next time the app
//! reads its accounts, the same as the one written by default.
//!
//! The account form makes one as well (#200): it writes a new entry under a
//! name taken from the account's (`new_entry_name`) and the account with it,
//! and deleting that account takes the entry out again (`remove_server`). The
//! file stays the person's to edit by hand either way.

pub mod room_control;

use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, VecDeque};

/// The file the servers are listed in, in the app's data directory.
///
/// Its own file rather than a key in `config.json`: this one is opened and
/// edited by hand from the window's link, and `config.json` is rewritten whole
/// every time an account is saved.
pub const FILE_NAME: &str = "mcp-servers.json";

/// The key the servers sit under, as Claude Desktop names it.
pub const SERVERS_KEY: &str = "mcpServers";

/// The name the bundled webhook bridge (#169) is listed under when the file is
/// first written.
pub const BRIDGE_SERVER: &str = "github-webhook-mcp";

/// How many lines of one server's log the app keeps.
pub const LOG_LINES: usize = 1000;

/// One server: what is run, with what, in what environment.
///
/// `env` is added to the app's own environment, not put in place of it — the
/// same as Claude Desktop, and what lets `node` be found by name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct Server {
    pub command: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub env: BTreeMap<String, String>,
}

/// The file as it is written when there is none: the bundled bridge, run the
/// way the app ran it before there was a file (`<node> <webhook-bridge.mjs>`),
/// with nothing added to its environment.
///
/// `node` is the Node.js the sidecar runs on: the one the installer ships, or
/// `node` by name in a development tree (#699).
///
/// Nothing added means the bridge's own defaults stand — the worker it reaches
/// included — so an app that writes this file behaves as the one before it did.
pub fn default_file(node: &str, bridge_script: &str) -> Value {
    json!({
        SERVERS_KEY: {
            BRIDGE_SERVER: {
                "command": plain(node),
                "args": [plain(bridge_script)],
                "env": {},
            }
        }
    })
}

/// The Windows verbatim prefix, which Node.js cannot start from (#699).
const VERBATIM: &str = r"\\?\";

/// `path` without the Windows verbatim prefix (#699): `\\?\C:\…` as
/// `C:\…`, `\\?\UNC\server\share\…` as `\\server\share\…`, anything
/// else as it is. The same reading as `mcp_config::plain_path`, on the text
/// this file holds. Node.js reads a verbatim entry point as relative to the
/// drive and stops (`EISDIR: illegal operation on a directory, lstat 'C:'`,
/// measured on the installed app with its bundled 22.24.0).
pub fn plain(path: &str) -> String {
    if let Some(rest) = path.strip_prefix(r"\\?\UNC\") {
        return format!(r"\\{rest}");
    }
    match path.strip_prefix(VERBATIM) {
        Some(rest) if rest.as_bytes().get(1) == Some(&b':') && rest.as_bytes()[0].is_ascii_alphabetic() => {
            rest.to_string()
        }
        _ => path.to_string(),
    }
}

/// The last component of a path written with either separator.
fn file_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

/// Whether an entry is the app's own webhook bridge as some build of the app
/// wrote it (#699): Node.js — by name or by path — running one
/// `webhook-bridge.mjs` that sits in a sidecar directory (`sidecar/src` in a
/// development tree, `sidecar` in an install).
pub fn is_own_bridge(server: &Server) -> bool {
    let node = file_name(&server.command).to_ascii_lowercase();
    let [script] = server.args.as_slice() else {
        return false;
    };
    let script = script.replace('\\', "/");
    (node == "node" || node == "node.exe")
        && (script.ends_with("/sidecar/src/webhook-bridge.mjs")
            || script.ends_with("/sidecar/webhook-bridge.mjs"))
}

/// Point the app's own bridge entries at this run's Node.js and bridge script
/// (#699). Returns whether anything changed.
///
/// An entry is moved when it is the app's own bridge (`is_own_bridge`) and
/// either it names Node.js by name while this run has its own — every file a
/// development tree wrote, read by an installed app on a PC that may have no
/// `node` on PATH — or a file it names is gone (`exists`), as after the
/// install it pointed at was removed — or a path it holds carries the Windows
/// verbatim prefix, which the first installed build wrote and on which Node.js
/// cannot start. An entry that runs, and runs on a Node.js it names, is left as
/// the person or another build has it. `env` and every other field stay as
/// they are. What is written is `node` and `bridge_script` in their `plain`
/// form.
pub fn migrate_bridge(
    root: &mut Value,
    node: &str,
    bridge_script: &str,
    exists: impl Fn(&str) -> bool,
) -> bool {
    let Some(listed) = root.get_mut(SERVERS_KEY).and_then(Value::as_object_mut) else {
        return false;
    };
    let (node, bridge_script) = (plain(node), plain(bridge_script));
    let (node, bridge_script) = (node.as_str(), bridge_script.as_str());
    let own_node = node != "node";
    let mut changed = false;
    for entry in listed.values_mut() {
        let Ok(server) = serde_json::from_value::<Server>(entry.clone()) else {
            continue;
        };
        if !is_own_bridge(&server) || (server.command == node && server.args == [bridge_script]) {
            continue;
        }
        let by_name = file_name(&server.command) == server.command;
        let gone = !exists(&server.args[0]) || (!by_name && !exists(&server.command));
        let verbatim = server.command.starts_with(VERBATIM) || server.args[0].starts_with(VERBATIM);
        if (by_name && own_node) || gone || verbatim {
            entry["command"] = json!(node);
            entry["args"] = json!([bridge_script]);
            changed = true;
        }
    }
    changed
}

/// Read the servers out of the file's contents.
///
/// A file with no `mcpServers` lists none. An entry that is not a server is an
/// error that names it: starting the rest would leave the one the person was
/// editing silently not running.
pub fn servers(root: &Value) -> Result<BTreeMap<String, Server>, String> {
    let Some(listed) = root.get(SERVERS_KEY) else {
        return Ok(BTreeMap::new());
    };
    let listed = listed
        .as_object()
        .ok_or_else(|| format!("{SERVERS_KEY} is not an object"))?;
    let mut servers = BTreeMap::new();
    for (name, entry) in listed {
        let server: Server = serde_json::from_value(entry.clone())
            .map_err(|e| format!("{SERVERS_KEY}.{name}: {e}"))?;
        servers.insert(name.clone(), server);
    }
    Ok(servers)
}

/// Write one server's `command`, `args` and `env` into the file's contents.
///
/// Only those three. Any other field of the entry, any other entry, and any
/// other key of the file stay as they were: the file is also edited by hand,
/// and a save from the window is not a reason to lose what was written there.
pub fn set_server(root: &mut Value, name: &str, server: &Server) -> Result<(), String> {
    if !root.is_object() {
        return Err("the file is not a JSON object".to_string());
    }
    let listed = root
        .as_object_mut()
        .expect("checked above")
        .entry(SERVERS_KEY)
        .or_insert_with(|| Value::Object(Map::new()));
    let listed = listed
        .as_object_mut()
        .ok_or_else(|| format!("{SERVERS_KEY} is not an object"))?;
    let entry = listed
        .entry(name.to_string())
        .or_insert_with(|| Value::Object(Map::new()));
    let entry = entry
        .as_object_mut()
        .ok_or_else(|| format!("{SERVERS_KEY}.{name} is not an object"))?;
    entry.insert("command".to_string(), json!(server.command));
    entry.insert("args".to_string(), json!(server.args));
    entry.insert("env".to_string(), json!(server.env));
    Ok(())
}

/// Take one server's entry out of the file's contents (#200).
///
/// That entry and nothing else: any other entry and any other key of the file
/// stay as they were, for the reason `set_server` gives. Returns whether there
/// was an entry to take — a server already gone from the file is not an error,
/// since what was asked for is already the case.
pub fn remove_server(root: &mut Value, name: &str) -> Result<bool, String> {
    let Some(object) = root.as_object_mut() else {
        return Err("the file is not a JSON object".to_string());
    };
    let Some(listed) = object.get_mut(SERVERS_KEY) else {
        return Ok(false);
    };
    let listed = listed
        .as_object_mut()
        .ok_or_else(|| format!("{SERVERS_KEY} is not an object"))?;
    Ok(listed.remove(name).is_some())
}

/// The name a server made on the account form is listed under (#200).
///
/// Taken from the name of the account being made, so the file read by hand
/// says which account each entry is. The space in a name becomes `-`: the key
/// is what names the server in the log and in the account's id, and a key with
/// a gap in it reads as two words there. A name that leaves nothing is
/// `mcp-server`.
///
/// Not a name already in use, counted up past it (`-2`, `-3`, ...). In use is
/// three things: an entry in the file (`names`), a server an account still
/// answers to after its entry has gone (`names` again — a new entry under that
/// name would speak as that old account), and the id the new account would be
/// given (`account_id`) standing on an account already (`ids`).
pub fn new_entry_name(account_name: &str, names: &[String], ids: &[String]) -> String {
    let words: Vec<&str> = account_name.split_whitespace().collect();
    let base = if words.is_empty() {
        "mcp-server".to_string()
    } else {
        words.join("-")
    };
    let free = |candidate: &str| {
        !names.iter().any(|name| name == candidate)
            && !ids.iter().any(|id| *id == account_id(candidate))
    };
    if free(&base) {
        return base;
    }
    (2..)
        .map(|n| format!("{base}-{n}"))
        .find(|candidate| free(candidate))
        .expect("the counter runs past every name in use")
}

/// Build a server from what the window's three fields hold.
///
/// The command is required; it is the one field a server cannot run without.
pub fn server_from_fields(command: &str, args: &str, env: &str) -> Result<Server, String> {
    let command = command.trim();
    if command.is_empty() {
        return Err("コマンドを入力してください。".to_string());
    }
    Ok(Server {
        command: command.to_string(),
        args: args_from_text(args),
        env: env_from_text(env)?,
    })
}

/// The arguments field: one argument per line.
///
/// A line is one argument whatever it holds, spaces included — there is no
/// quoting to get wrong, because nothing splits a line. Blank lines are
/// dropped, and so is the space around a line, which a field typed into by hand
/// collects without anyone meaning it.
pub fn args_from_text(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_string)
        .collect()
}

/// The arguments as the field draws them. The inverse of `args_from_text` for
/// any argument that does not begin or end in space.
pub fn args_text(args: &[String]) -> String {
    args.join("\n")
}

/// The environment field: one `NAME=value` per line.
///
/// Split at the first `=`, so a value may hold `=` (a URL's query does). A
/// value wrapped whole in one pair of matching quotes loses them — what a line
/// copied from a shell or a `.env` file carries, and a quote nobody means as
/// part of the value (the account environment reads its field the same way,
/// #165). Blank lines are dropped.
///
/// Refused, with the line named: a line with no `=`, an empty name, a name
/// holding a space, and a name given twice. Each is a line whose meaning the
/// person would otherwise have to guess from what the server then did.
pub fn env_from_text(text: &str) -> Result<BTreeMap<String, String>, String> {
    let mut env = BTreeMap::new();
    for (index, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        let at = index + 1;
        let Some((name, value)) = line.split_once('=') else {
            return Err(format!("環境変数の {at} 行目に = がありません: {line}"));
        };
        let name = name.trim();
        if name.is_empty() {
            return Err(format!("環境変数の {at} 行目に名前がありません: {line}"));
        }
        if name.chars().any(char::is_whitespace) {
            return Err(format!("環境変数の {at} 行目の名前に空白があります: {name}"));
        }
        let value = unquote(value.trim());
        if env.insert(name.to_string(), value.to_string()).is_some() {
            return Err(format!("環境変数 {name} が二度書かれています（{at} 行目）"));
        }
    }
    Ok(env)
}

/// The environment as the field draws it, in name order.
pub fn env_text(env: &BTreeMap<String, String>) -> String {
    env.iter()
        .map(|(name, value)| format!("{name}={value}"))
        .collect::<Vec<_>>()
        .join("\n")
}

fn unquote(value: &str) -> &str {
    for quote in ['"', '\''] {
        if value.len() >= 2 && value.starts_with(quote) && value.ends_with(quote) {
            return &value[1..value.len() - 1];
        }
    }
    value
}

/// The key on an account that names the entry it answers to.
pub const ACCOUNT_SERVER_KEY: &str = "server";

/// The id an account made for a listed server is given (#193).
///
/// Taken from the entry's name rather than minted at random, so the account a
/// post is said as is the same one whether or not the config holding it has
/// been written yet: the app posts from a server before the screen has read,
/// let alone saved, the accounts (`src-tauri/src/config.rs`). Minted once all
/// the same — an account keeps the id it was given, and an entry renamed in the
/// file by hand is another server, and so another account.
pub fn account_id(server: &str) -> String {
    format!("mcp-{server}")
}

/// Give every listed server that has no account one (#193).
///
/// `root` is `config.json` as JSON, before it is typed; `kind` is the value the
/// `mcp` kind is stored as, handed in by the caller so the kind has one
/// spelling, and it is the enum's (`src-tauri/src/config.rs`). An account
/// answers to an entry when it is of that kind and names the entry as
/// `server`.
///
/// What is added is an account and nothing else: an id, the entry's name as
/// its name, and no colour — chosen and derived are different states, and none
/// was chosen. What is there already stays as it is, the name and colour the
/// person gave it included, and so does an account whose entry has gone from
/// the file: it is who said what that server said, and the room's log still
/// names it.
///
/// Read under either name the account list has had (`tabs` is the older one),
/// and made when there is neither. An id already in use is not given a second
/// time: two accounts on one id would be one identity with two entries, which
/// is what an id exists to rule out.
pub fn migrate_accounts(root: &mut Value, servers: &[String], kind: &Value) {
    let Some(object) = root.as_object_mut() else {
        return;
    };
    let key = if object.contains_key("accounts") || !object.contains_key("tabs") {
        "accounts"
    } else {
        "tabs"
    };
    let accounts = object
        .entry(key)
        .or_insert_with(|| Value::Array(Vec::new()));
    let Some(accounts) = accounts.as_array_mut() else {
        return;
    };
    for server in servers {
        let answered = accounts.iter().any(|account| {
            account.get("kind") == Some(kind)
                && account.get(ACCOUNT_SERVER_KEY).and_then(Value::as_str) == Some(server)
        });
        let id = account_id(server);
        let taken = accounts
            .iter()
            .any(|account| account.get("id").and_then(Value::as_str) == Some(id.as_str()));
        if answered || taken {
            continue;
        }
        accounts.push(json!({
            "id": id,
            "name": server,
            // An account has one shape. Nothing is launched from these: the
            // server is started from its entry in the file.
            "command": "",
            "args": [],
            "cwd": null,
            "hue": null,
            "kind": kind,
            ACCOUNT_SERVER_KEY: server,
        }));
    }
}

/// One line of a server's log.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LogLine {
    /// When it arrived, in milliseconds since the Unix epoch. The screen draws
    /// it in local time.
    pub at_ms: u64,
    pub text: String,
}

/// A server's log: the last `LOG_LINES` lines, oldest first.
///
/// Held by the app across restarts of the server, so the lines that say why the
/// last run ended are still there after the next one starts.
#[derive(Debug, Clone, Default)]
pub struct Log {
    lines: VecDeque<LogLine>,
}

impl Log {
    /// Add a line, dropping the oldest once there are `LOG_LINES`. A blank line
    /// is not kept: it says nothing and takes one of the kept places.
    pub fn push(&mut self, at_ms: u64, text: &str) {
        let text = text.trim_end();
        if text.trim().is_empty() {
            return;
        }
        if self.lines.len() == LOG_LINES {
            self.lines.pop_front();
        }
        self.lines.push_back(LogLine {
            at_ms,
            text: text.to_string(),
        });
    }

    pub fn lines(&self) -> Vec<LogLine> {
        self.lines.iter().cloned().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_file_is_the_bridge_run_as_before() {
        let root = default_file("node", "C:/pullcept/sidecar/src/webhook-bridge.mjs");
        let servers = servers(&root).unwrap();
        assert_eq!(servers.len(), 1);
        let bridge = &servers[BRIDGE_SERVER];
        assert_eq!(bridge.command, "node");
        assert_eq!(bridge.args, ["C:/pullcept/sidecar/src/webhook-bridge.mjs"]);
        // Nothing added: the bridge's own defaults stand, the worker included.
        assert!(bridge.env.is_empty());
        // An installed app writes the Node.js it ships (#699).
        let installed = default_file(r"C:\Program Files\pullcept\node.exe", r"C:\Program Files\pullcept\sidecar\webhook-bridge.mjs");
        assert_eq!(servers_of(&installed)[BRIDGE_SERVER].command, r"C:\Program Files\pullcept\node.exe");
    }

    fn servers_of(root: &Value) -> BTreeMap<String, Server> {
        servers(root).unwrap()
    }

    const NODE: &str = r"C:\Users\u\AppData\Local\pullcept\node.exe";
    const BRIDGE: &str = r"C:\Users\u\AppData\Local\pullcept\sidecar\webhook-bridge.mjs";

    #[test]
    fn an_installed_app_moves_the_bridge_a_development_tree_wrote_onto_its_own_node() {
        // A file from a run that had `node` on PATH (#699): the installed app
        // may be on a PC with none, so its own Node.js takes the entry. The
        // name, `env` and fields the app does not write stay.
        let mut root = json!({SERVERS_KEY: {
            "renamed": {"command": "node", "args": ["D:/dev/pullcept/sidecar/src/webhook-bridge.mjs"], "env": {"A": "1"}, "disabled": false},
            "theirs": {"command": "node", "args": ["C:/tools/other.mjs"]},
        }});
        assert!(migrate_bridge(&mut root, NODE, BRIDGE, |_| true));
        let moved = &root[SERVERS_KEY]["renamed"];
        assert_eq!(moved["command"], NODE);
        assert_eq!(moved["args"], json!([BRIDGE]));
        assert_eq!(moved["env"], json!({"A": "1"}));
        assert_eq!(moved["disabled"], false);
        assert_eq!(root[SERVERS_KEY]["theirs"]["command"], "node", "not the app's bridge");
        // Done once: the second read changes nothing.
        assert!(!migrate_bridge(&mut root, NODE, BRIDGE, |_| true));
    }

    #[test]
    fn a_verbatim_bridge_entry_is_moved_onto_a_plain_path() {
        // The first installed build wrote the resource directory as Tauri
        // hands it over, with the verbatim prefix, and Node.js stops on it
        // (#699). The files are there, so only the prefix moves the entry.
        let verbatim_node = r"\\?\C:\Users\u\AppData\Local\pullcept\node.exe";
        let verbatim_bridge = r"\\?\C:\Users\u\AppData\Local\pullcept\sidecar\webhook-bridge.mjs";
        let mut root = json!({SERVERS_KEY: {BRIDGE_SERVER: {"command": NODE, "args": [verbatim_bridge], "env": {"A": "1"}}}});
        assert!(migrate_bridge(&mut root, NODE, BRIDGE, |_| true));
        assert_eq!(root[SERVERS_KEY][BRIDGE_SERVER]["args"], json!([BRIDGE]));
        assert_eq!(root[SERVERS_KEY][BRIDGE_SERVER]["env"], json!({"A": "1"}));
        assert!(!migrate_bridge(&mut root, NODE, BRIDGE, |_| true));
        // Handed a verbatim pair itself, it writes the plain one.
        let mut handed = json!({SERVERS_KEY: {BRIDGE_SERVER: {"command": verbatim_node, "args": [verbatim_bridge]}}});
        assert!(migrate_bridge(&mut handed, verbatim_node, verbatim_bridge, |_| true));
        assert_eq!(handed[SERVERS_KEY][BRIDGE_SERVER]["command"], NODE);
        assert_eq!(handed[SERVERS_KEY][BRIDGE_SERVER]["args"], json!([BRIDGE]));
        assert!(!default_file(verbatim_node, verbatim_bridge).to_string().contains('?'));
        assert_eq!(plain(r"\\?\UNC\host\share\a.mjs"), r"\\host\share\a.mjs");
        assert_eq!(plain("node"), "node");
    }

    #[test]
    fn a_bridge_on_a_node_it_names_is_left_unless_its_files_are_gone() {
        let other_node = r"D:\other\pullcept\node.exe";
        let other_bridge = r"D:\other\pullcept\sidecar\webhook-bridge.mjs";
        let file = || json!({SERVERS_KEY: {BRIDGE_SERVER: {"command": other_node, "args": [other_bridge]}}});
        let mut kept = file();
        assert!(!migrate_bridge(&mut kept, NODE, BRIDGE, |_| true));
        assert_eq!(kept, file());
        // The install it pointed at was removed.
        let mut gone = file();
        assert!(migrate_bridge(&mut gone, NODE, BRIDGE, |path| path != other_node));
        assert_eq!(gone[SERVERS_KEY][BRIDGE_SERVER]["command"], NODE);
        // A development tree has no Node.js of its own to move a working entry
        // onto, and leaves one it did not write alone.
        let mut dev = file();
        assert!(!migrate_bridge(&mut dev, "node", "D:/dev/sidecar/src/webhook-bridge.mjs", |_| true));
        // Its own deleted tree is moved, onto `node` by name.
        let mut stale = json!({SERVERS_KEY: {BRIDGE_SERVER: {"command": "node", "args": ["D:/old/sidecar/src/webhook-bridge.mjs"]}}});
        assert!(migrate_bridge(&mut stale, "node", "D:/dev/sidecar/src/webhook-bridge.mjs", |p| !p.starts_with("D:/old")));
        assert_eq!(stale[SERVERS_KEY][BRIDGE_SERVER]["args"], json!(["D:/dev/sidecar/src/webhook-bridge.mjs"]));
    }

    #[test]
    fn the_own_bridge_is_recognised_by_shape_only() {
        let server = |command: &str, args: &[&str]| Server {
            command: command.into(),
            args: args.iter().map(|a| a.to_string()).collect(),
            env: BTreeMap::new(),
        };
        assert!(is_own_bridge(&server("node", &["C:/p/sidecar/src/webhook-bridge.mjs"])));
        assert!(is_own_bridge(&server(NODE, &[BRIDGE])));
        assert!(is_own_bridge(&server("C:/n/NODE.EXE", &[r"C:\p\sidecar\webhook-bridge.mjs"])));
        assert!(!is_own_bridge(&server("npx", &["github-webhook-mcp"])));
        assert!(!is_own_bridge(&server("node", &["C:/p/webhook-bridge.mjs"])));
        assert!(!is_own_bridge(&server("node", &["C:/p/sidecar/webhook-bridge.mjs", "--x"])));
    }

    #[test]
    fn the_file_is_read_in_claude_desktops_shape() {
        let root: Value = serde_json::from_str(
            r#"{"mcpServers":{"a":{"command":"node","args":["x.mjs"],"env":{"WEBHOOK_WORKER_URL":"https://w.example"}},"b":{"command":"uvx"}}}"#,
        )
        .unwrap();
        let servers = servers(&root).unwrap();
        assert_eq!(servers["a"].env["WEBHOOK_WORKER_URL"], "https://w.example");
        // `args` and `env` may be left out, as Desktop allows.
        assert!(servers["b"].args.is_empty());
        assert!(servers["b"].env.is_empty());
    }

    #[test]
    fn a_file_with_no_servers_lists_none() {
        assert!(servers(&json!({})).unwrap().is_empty());
    }

    #[test]
    fn an_entry_that_is_not_a_server_is_named() {
        let err = servers(&json!({ "mcpServers": { "broken": { "args": [] } } })).unwrap_err();
        assert!(err.contains("broken"), "{err}");
        assert!(servers(&json!({ "mcpServers": [] })).is_err());
    }

    #[test]
    fn a_save_touches_only_the_three_fields_it_was_handed() {
        let mut root: Value = serde_json::from_str(
            r#"{
                "note": "written by hand",
                "mcpServers": {
                    "github-webhook-mcp": {"command":"node","args":["old.mjs"],"env":{"A":"1"},"disabled":false},
                    "other": {"command":"uvx","args":["tool"]}
                }
            }"#,
        )
        .unwrap();
        let server = Server {
            command: "node".to_string(),
            args: vec!["new.mjs".to_string()],
            env: BTreeMap::from([("WEBHOOK_WORKER_URL".to_string(), "https://w".to_string())]),
        };
        set_server(&mut root, BRIDGE_SERVER, &server).unwrap();

        assert_eq!(root["note"], "written by hand");
        assert_eq!(root["mcpServers"]["other"], json!({"command":"uvx","args":["tool"]}));
        let entry = &root["mcpServers"][BRIDGE_SERVER];
        assert_eq!(entry["disabled"], false);
        assert_eq!(entry["args"], json!(["new.mjs"]));
        // Replaced, not merged: a variable removed in the field is removed.
        assert_eq!(entry["env"], json!({"WEBHOOK_WORKER_URL":"https://w"}));
        assert_eq!(servers(&root).unwrap()[BRIDGE_SERVER], server);
    }

    #[test]
    fn a_save_into_a_file_that_cannot_hold_it_is_refused() {
        let server = Server {
            command: "node".to_string(),
            ..Server::default()
        };
        assert!(set_server(&mut json!([]), "a", &server).is_err());
        assert!(set_server(&mut json!({"mcpServers": 1}), "a", &server).is_err());
        let mut root = json!({});
        set_server(&mut root, "a", &server).unwrap();
        assert_eq!(servers(&root).unwrap()["a"], server);
    }

    #[test]
    fn a_removal_takes_that_entry_and_nothing_else() {
        let mut root: Value = serde_json::from_str(
            r#"{
                "note": "written by hand",
                "mcpServers": {
                    "gone": {"command":"node"},
                    "other": {"command":"uvx","args":["tool"],"disabled":true}
                }
            }"#,
        )
        .unwrap();
        assert!(remove_server(&mut root, "gone").unwrap());
        assert_eq!(
            root,
            json!({
                "note": "written by hand",
                "mcpServers": { "other": {"command":"uvx","args":["tool"],"disabled":true} }
            })
        );
        // Already gone is what was asked for, not a failure.
        assert!(!remove_server(&mut root, "gone").unwrap());
        assert!(!remove_server(&mut json!({}), "a").unwrap());
    }

    #[test]
    fn a_removal_from_a_file_that_cannot_hold_it_is_refused() {
        assert!(remove_server(&mut json!([]), "a").is_err());
        assert!(remove_server(&mut json!({"mcpServers": 1}), "a").is_err());
    }

    #[test]
    fn a_new_entry_is_named_after_its_account() {
        assert_eq!(new_entry_name("通知", &[], &[]), "通知");
        assert_eq!(new_entry_name("  my  server ", &[], &[]), "my-server");
        assert_eq!(new_entry_name("   ", &[], &[]), "mcp-server");
    }

    #[test]
    fn a_new_entry_does_not_take_a_name_in_use() {
        // An entry in the file.
        let listed = names(&["x", "x-2"]);
        assert_eq!(new_entry_name("x", &listed, &[]), "x-3");
        // The id the account would be given, already standing on another.
        assert_eq!(new_entry_name("y", &[], &[account_id("y")]), "y-2");
        // The same for a server an account still answers to, which `names`
        // carries beside the entries: the caller puts both in.
        assert_eq!(new_entry_name("old", &names(&["old"]), &[]), "old-2");
    }

    #[test]
    fn one_line_is_one_argument_spaces_and_all() {
        assert_eq!(
            args_from_text("  C:/Program Files/x/bridge.mjs \r\n\n--flag\n"),
            ["C:/Program Files/x/bridge.mjs", "--flag"]
        );
        let args = vec!["a b".to_string(), "--c=d".to_string()];
        assert_eq!(args_from_text(&args_text(&args)), args);
    }

    #[test]
    fn the_environment_field_reads_name_equals_value() {
        let env = env_from_text(
            "WEBHOOK_WORKER_URL=https://w.example/?a=b\r\n\n  WEBHOOK_CHANNEL = 0 \nQ=\"quoted value\"\nS='x'\nE=",
        )
        .unwrap();
        assert_eq!(env["WEBHOOK_WORKER_URL"], "https://w.example/?a=b");
        assert_eq!(env["WEBHOOK_CHANNEL"], "0");
        assert_eq!(env["Q"], "quoted value");
        assert_eq!(env["S"], "x");
        // An empty value is a value.
        assert_eq!(env["E"], "");
        assert_eq!(env_from_text(&env_text(&env)).unwrap(), env);
    }

    #[test]
    fn a_quote_on_one_side_only_is_kept() {
        let env = env_from_text("A=\"half\nB=\"").unwrap();
        assert_eq!(env["A"], "\"half");
        assert_eq!(env["B"], "\"");
    }

    #[test]
    fn a_line_whose_meaning_would_be_guessed_is_refused() {
        for text in ["NO_EQUALS", "=value", "TWO WORDS=x", "A=1\nA=2"] {
            assert!(env_from_text(text).is_err(), "{text}");
        }
        let err = env_from_text("A=1\n\nbad").unwrap_err();
        assert!(err.contains("3 行目"), "{err}");
    }

    #[test]
    fn a_server_needs_a_command() {
        assert!(server_from_fields("  ", "x", "").is_err());
        let server = server_from_fields(" node ", "x.mjs", "A=1").unwrap();
        assert_eq!(server.command, "node");
        assert_eq!(server.args, ["x.mjs"]);
        assert_eq!(server.env["A"], "1");
        // A bad environment line is not dropped to let the rest through.
        assert!(server_from_fields("node", "", "oops").is_err());
    }

    const MCP: &str = "mcp";

    fn names(servers: &[&str]) -> Vec<String> {
        servers.iter().map(|name| name.to_string()).collect()
    }

    #[test]
    fn a_listed_server_with_no_account_is_given_one() {
        let mut root =
            json!({ "accounts": [{ "id": "account-1", "name": "Claude Code", "kind": "claude_code" }] });
        migrate_accounts(&mut root, &names(&[BRIDGE_SERVER]), &json!(MCP));

        let accounts = root["accounts"].as_array().unwrap();
        assert_eq!(accounts.len(), 2);
        let made = &accounts[1];
        assert_eq!(made["id"], json!(account_id(BRIDGE_SERVER)));
        assert_eq!(made["name"], json!(BRIDGE_SERVER));
        assert_eq!(made["kind"], json!(MCP));
        assert_eq!(made[ACCOUNT_SERVER_KEY], json!(BRIDGE_SERVER));
        // No colour was chosen, and none is written as though it had been.
        assert_eq!(made["hue"], Value::Null);
        // The account that was there is left as it was.
        assert_eq!(accounts[0]["name"], json!("Claude Code"));
    }

    #[test]
    fn a_server_that_has_its_account_is_not_given_a_second() {
        let mut root = json!({ "accounts": [{
            "id": account_id(BRIDGE_SERVER), "name": "通知", "hue": 30.0,
            "kind": MCP, "server": BRIDGE_SERVER
        }] });
        let before = root.clone();
        migrate_accounts(&mut root, &names(&[BRIDGE_SERVER]), &json!(MCP));
        // The name and colour the person gave it stand.
        assert_eq!(root, before);
    }

    #[test]
    fn an_account_whose_entry_has_gone_stays() {
        let mut root = json!({ "accounts": [{
            "id": "mcp-old", "name": "old", "kind": MCP, "server": "old"
        }] });
        migrate_accounts(&mut root, &names(&["new"]), &json!(MCP));
        let accounts = root["accounts"].as_array().unwrap();
        assert_eq!(accounts.len(), 2);
        assert_eq!(accounts[0]["id"], json!("mcp-old"));
        assert_eq!(accounts[1]["server"], json!("new"));
    }

    #[test]
    fn an_id_already_in_use_is_not_given_twice() {
        // Improbable, and not to be answered with a second account on one id.
        let mut root =
            json!({ "accounts": [{ "id": account_id("x"), "name": "someone", "kind": "cli" }] });
        migrate_accounts(&mut root, &names(&["x"]), &json!(MCP));
        assert_eq!(root["accounts"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn the_older_name_of_the_list_is_read_and_a_missing_list_is_made() {
        let mut tabs = json!({ "tabs": [] });
        migrate_accounts(&mut tabs, &names(&["a"]), &json!(MCP));
        assert_eq!(tabs["tabs"][0]["server"], json!("a"));
        assert!(tabs.get("accounts").is_none());

        let mut none = json!({});
        migrate_accounts(&mut none, &names(&["a"]), &json!(MCP));
        assert_eq!(none["accounts"][0]["server"], json!("a"));
    }

    #[test]
    fn a_config_that_is_not_an_object_is_left_alone() {
        let mut root = json!([]);
        migrate_accounts(&mut root, &names(&["a"]), &json!(MCP));
        assert_eq!(root, json!([]));
    }

    #[test]
    fn the_log_keeps_the_last_lines_and_skips_blank_ones() {
        let mut log = Log::default();
        log.push(1, "   ");
        assert!(log.lines().is_empty());
        for i in 0..LOG_LINES + 5 {
            log.push(i as u64, &format!("line {i}\r"));
        }
        let lines = log.lines();
        assert_eq!(lines.len(), LOG_LINES);
        assert_eq!(lines[0].text, "line 5");
        assert_eq!(lines.last().unwrap().text, format!("line {}", LOG_LINES + 4));
    }
}
