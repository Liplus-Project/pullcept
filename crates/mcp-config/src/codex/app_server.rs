//! A Codex seat launched through its own app-server (#299). See docs/3-accounts.md,
//! "Codex の席を app-server 経由で起動する".
//!
//! Pure parts only: which of the person's launch options go to the server, to
//! the terminal and to `thread/start`; the two lines; the requests; and the
//! checks read off the server's answers. The process, the socket and the seat
//! are `src-tauri/src/codex_app_server.rs`.
use serde_json::{json, Map, Value};
use toml_edit::Value as TomlValue;

/// The variable the terminal reads the server's token from
/// (`--remote-auth-token-env`). Set by the app on the terminal's environment
/// only; the server is handed the token's SHA-256, never the token.
pub const REMOTE_TOKEN_ENV: &str = "PULLCEPT_CODEX_REMOTE_TOKEN";

/// Loopback, port chosen by the OS. The server prints the port it bound.
pub const LISTEN: &str = "ws://127.0.0.1:0";

/// Named in the account's setting and in the preview.
pub const STYLE_HELPER: &str = "codex-output-style.py";

/// What the thread is started (and resumed) with, read off the person's
/// launch options. `None` leaves the server's own configuration in place.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ThreadSettings {
    pub model: Option<String>,
    pub approval_policy: Option<String>,
    pub sandbox: Option<String>,
    pub effort: Option<String>,
}

/// The person's launch options, split by where each one acts.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Plan {
    /// Configuration options for the server's line (`-c`, `--enable`, `--disable`).
    pub server: Vec<String>,
    /// Options only the terminal reads (`-c tui.*`, `--no-alt-screen`).
    pub tui: Vec<String>,
    pub thread: ThreadSettings,
}

const APPROVALS: &[&str] = &["untrusted", "on-request", "never"];
const SANDBOXES: &[&str] = &["read-only", "workspace-write", "danger-full-access"];

fn refused(arg: &str) -> String {
    format!("app-server 方式の Codex の席では起動オプション {arg} を引き継げません。起動を止めました。オプションを外すか、このアカウントの「app-server 方式」を切ってください。")
}

fn string_value(raw: &str) -> Option<String> {
    raw.parse::<TomlValue>()
        .ok()
        .and_then(|v| v.as_str().map(str::to_string))
        .or_else(|| Some(raw.to_string()))
}

/// Split options already through `transport_options` (every `-c` is `-c`,
/// `key=value`, its value TOML-encoded).
///
/// Flags win over `-c` for the same setting, as they do in the CLI. Options
/// that have no place on either line are refused, never dropped: a seat that
/// quietly ran without them would look like it had them.
pub fn plan(options: &[String]) -> Result<Plan, String> {
    let mut plan = Plan::default();
    let mut flags = ThreadSettings::default();
    let mut i = 0;
    let value = |i: &mut usize, flag: &str| -> Result<String, String> {
        *i += 1;
        options
            .get(*i)
            .cloned()
            .ok_or_else(|| format!("Codex のオプション {flag} には値が必要です。"))
    };
    while i < options.len() {
        let arg = options[i].as_str();
        match arg {
            "-c" | "--config" => {
                let pair = value(&mut i, arg)?;
                let (key, raw) = pair
                    .split_once('=')
                    .ok_or("Codex -c には key=value が必要です。")?;
                let key = key.trim();
                if key.starts_with("tui.") {
                    plan.tui.extend(["-c".into(), pair.clone()]);
                } else {
                    match key {
                        "model" => plan.thread.model = string_value(raw),
                        "approval_policy" => plan.thread.approval_policy = string_value(raw),
                        "sandbox_mode" => plan.thread.sandbox = string_value(raw),
                        "model_reasoning_effort" => plan.thread.effort = string_value(raw),
                        _ => {}
                    }
                    if !matches!(
                        key,
                        "model" | "approval_policy" | "sandbox_mode" | "model_reasoning_effort"
                    ) {
                        plan.server.extend(["-c".into(), pair.clone()]);
                    }
                }
            }
            "--enable" | "--disable" => {
                let feature = value(&mut i, arg)?;
                plan.server.extend([arg.to_string(), feature]);
            }
            "-m" | "--model" => flags.model = Some(value(&mut i, arg)?),
            "-a" | "--ask-for-approval" => flags.approval_policy = Some(value(&mut i, arg)?),
            "-s" | "--sandbox" => flags.sandbox = Some(value(&mut i, arg)?),
            "--dangerously-bypass-approvals-and-sandbox" | "--yolo" => {
                flags.approval_policy = Some("never".into());
                flags.sandbox = Some("danger-full-access".into());
            }
            // Read by `effective_cwd`: the thread's cwd.
            "-C" | "--cd" => {
                value(&mut i, arg)?;
            }
            super::NO_ALT_SCREEN => plan.tui.push(arg.to_string()),
            _ => return Err(refused(arg)),
        }
        i += 1;
    }
    let thread = &mut plan.thread;
    thread.model = flags.model.or(thread.model.take());
    thread.approval_policy = flags.approval_policy.or(thread.approval_policy.take());
    thread.sandbox = flags.sandbox.or(thread.sandbox.take());
    if let Some(policy) = &thread.approval_policy {
        if !APPROVALS.contains(&policy.as_str()) {
            return Err(format!("app-server 方式では承認の指定 {policy} を thread/start に渡せません（{} のどれか）。", APPROVALS.join(" / ")));
        }
    }
    if let Some(sandbox) = &thread.sandbox {
        if !SANDBOXES.contains(&sandbox.as_str()) {
            return Err(format!("app-server 方式では sandbox の指定 {sandbox} を thread/start に渡せません（{} のどれか）。", SANDBOXES.join(" / ")));
        }
    }
    Ok(plan)
}

/// `-c hooks.state={…}` turning off exactly the named hooks for this server.
///
/// The value form, not a dotted key: Codex splits a `-c` key on every `.`
/// (`config/src/overrides.rs`), and a hook key holds the hooks file's path.
/// Merged over the user's own `hooks.state`, so the hook keeps its trust.
pub fn hook_override(keys: &[String]) -> Result<Option<String>, String> {
    if keys.is_empty() {
        return Ok(None);
    }
    let mut entries = Vec::new();
    for key in keys {
        if key.is_empty() || key.contains(['\'', '%']) || !crate::console_safe(key) {
            return Err("Codex の output style hook の名前を app-server の起動行で指定できません。起動を止めました。".into());
        }
        entries.push(format!("'{key}'={{enabled=false}}"));
    }
    Ok(Some(format!("hooks.state={{{}}}", entries.join(","))))
}

/// The server's line: the person's configuration, the room server, hooks on,
/// the one hook off, and the authenticated loopback listener.
pub fn server_args(
    plan: &Plan,
    own: &str,
    sidecar: &crate::Sidecar,
    hook_keys: &[String],
    token_sha256: &str,
) -> Result<Vec<String>, String> {
    let (command, sidecar_args) = super::sidecar_paths(sidecar)?;
    let mut args = plan.server.clone();
    args.extend([
        "-c".into(),
        super::room_server_definition(own, &command, &sidecar_args),
    ]);
    args.extend(["-c".into(), "features.codex_hooks=true".into()]);
    if let Some(off) = hook_override(hook_keys)? {
        args.extend(["-c".into(), off]);
    }
    args.extend(
        [
            "app-server",
            "--listen",
            LISTEN,
            "--ws-auth",
            "capability-token",
            "--ws-token-sha256",
            token_sha256,
        ]
        .map(String::from),
    );
    Ok(args)
}

/// Split per-thread config from genuinely process-wide options for the pool.
pub fn shared_options(plan: &Plan) -> Result<(Vec<String>, Value), String> {
    let mut process = Vec::new();
    let mut config = Map::new();
    let mut i = 0;
    while i < plan.server.len() {
        if plan.server[i] == "-c" {
            let pair = plan
                .server
                .get(i + 1)
                .ok_or("Codex 設定の値がありません。")?;
            let (key, raw) = pair.split_once('=').ok_or("Codex 設定が不正です。")?;
            if key.starts_with("hooks.")
                || key == "hooks"
                || key.starts_with("tools.")
                || key == "tools"
                || key.starts_with("mcp_servers.")
                || key == "mcp_servers"
            {
                let value = raw
                    .parse::<TomlValue>()
                    .map_err(|_| "Codex thread 設定が不正です。")?;
                config.insert(key.into(), toml_json(&value)?);
            } else {
                process.extend(["-c".into(), pair.clone()]);
            }
            i += 2;
        } else {
            process.push(plan.server[i].clone());
            i += 1;
        }
    }
    Ok((process, Value::Object(config)))
}
fn toml_json(value: &TomlValue) -> Result<Value, String> {
    Ok(match value {
        TomlValue::String(s) => json!(s.value()),
        TomlValue::Boolean(v) => json!(v.value()),
        TomlValue::Integer(v) => json!(v.value()),
        TomlValue::Float(v) => json!(v.value()),
        TomlValue::Array(a) => Value::Array(a.iter().map(toml_json).collect::<Result<_, _>>()?),
        TomlValue::InlineTable(t) => Value::Object(
            t.iter()
                .map(|(k, v)| Ok((k.into(), toml_json(v)?)))
                .collect::<Result<_, String>>()?,
        ),
        _ => return Err("この Codex thread 設定値は共有接続へ渡せません。".into()),
    })
}

pub fn shared_server_args(options: Vec<String>, digest: &str) -> Vec<String> {
    let mut args = options;
    if !args.windows(2).any(|pair| {
        pair[0] == "-c" && pair[1].split('=').next() == Some("thread_unload_delay_secs")
    }) {
        args.extend(["-c".into(), "thread_unload_delay_secs=0".into()]);
    }
    args.extend(["-c".into(), "features.codex_hooks=true".into()]);
    args.extend(
        [
            "app-server",
            "--listen",
            LISTEN,
            "--ws-auth",
            "capability-token",
            "--ws-token-sha256",
            digest,
        ]
        .map(String::from),
    );
    args
}

/// What a resume is told when native still has the thread loaded after the
/// wait for its unload (#586). The holder cannot be named here: native's API
/// does not tell subscribers (its log DB does afterwards, `held_log_line`), and
/// it may be a phone, another client of the shared connection, or a turn still
/// running with no seat. `status` is `thread/read`'s `thread.status`; an active one says the
/// conversation is still working rather than open elsewhere.
pub fn held_message(status: &Value) -> &'static str {
    if status["type"] == "active" {
        "この会話はまだ処理を続けています（前の作業が終わっていないか、ほかの端末やアプリで実行中です）。席の部屋設定を安全に更新するため、終わるまで少し待って再試行してください。履歴は保持しています。"
    } else {
        "この会話はほかの端末やアプリ（スマホ・デスクトップアプリなど）でまだ開かれています。席の部屋設定を安全に更新するため、そちらで会話を閉じて少し待ち、再試行してください。履歴は保持しています。"
    }
}

/// The room settings did not reach a resumed thread in time (#586: not only a
/// phone can hold it).
pub const SETTINGS_NOT_APPLIED: &str = "会話へ今回の部屋設定を適用できませんでした。ほかの端末やアプリで会話を閉じ、少し待って再試行してください。履歴は保持しています。";

/// Where a held thread is diagnosed, under the app's `logs` (#592).
pub const HOLD_LOG_FILE: &str = "codex-thread-hold.log";

fn hold_token(text: &str) -> String {
    let cleaned: String = text
        .chars()
        .map(|c| {
            if c.is_whitespace() || c.is_control() {
                '_'
            } else {
                c
            }
        })
        .take(120)
        .collect();
    if cleaned.is_empty() {
        "-".into()
    } else {
        cleaned
    }
}

fn hold_flag(seen: Option<bool>) -> &'static str {
    match seen {
        Some(true) => "yes",
        Some(false) => "no",
        None => "-",
    }
}

/// A resume stopped because native still had `thread` loaded (#592). Native
/// does not tell its subscribers; its own log DB under `sqlite_home` does,
/// in the rows whose `process_uuid` starts `pid:<backend_pid>:`. This line
/// pins those rows and the time, and counts the Pullcept gateway connections
/// still open to the thread. No token and no conversation text.
pub fn held_log_line(
    thread: &str,
    status: &Value,
    backend_pid: u32,
    gateway: usize,
    sqlite_home: Option<&str>,
    at: &str,
) -> String {
    format!(
        "[codex-thread-hold] held thread={} at={} status={} pid={} gateway={} sqlite_home={}",
        hold_token(thread),
        hold_token(at),
        hold_token(status["type"].as_str().unwrap_or_default()),
        backend_pid,
        gateway,
        sqlite_home.map_or_else(|| "-".to_string(), |path| Value::from(path).to_string()),
    )
}

/// A stopped shared seat's observer has left `thread` (#592): whether the
/// interrupt's answer (the turn's end) and the unsubscribe's answer were seen.
/// `-` = not attempted.
pub fn left_log_line(
    thread: &str,
    turn: Option<&str>,
    turn_ended: Option<bool>,
    unsubscribed: Option<bool>,
    at: &str,
) -> String {
    format!(
        "[codex-thread-hold] left thread={} at={} turn={} turn_ended={} unsubscribed={}",
        hold_token(thread),
        hold_token(at),
        hold_token(turn.unwrap_or_default()),
        hold_flag(turn_ended),
        hold_flag(unsubscribed),
    )
}

/// `bootstrap` (`shared-seat.mjs`) runs on the sidecar's Node.js and then
/// runs the sidecar's own arguments in that process (#699).
pub fn shared_room_config(
    config: &mut Value,
    own: &str,
    bootstrap: &std::path::Path,
    credential: &std::path::Path,
    sidecar: &crate::Sidecar,
    hook_keys: &[String],
) {
    let mut tools = Map::new();
    for name in [
        "say_to_room",
        "read_room_history",
        "list_room_topics",
        "my_usage",
        "status",
        "list_account_sessions",
        "account_session_status",
        "control_account_session",
        "mcp_server_status",
        "restart_mcp_server",
    ] {
        tools.insert(name.into(), json!({"approval_mode":"approve"}));
    }
    let args: Vec<String> = [bootstrap, credential]
        .into_iter()
        .map(|p| crate::plain_path(p).to_string_lossy().to_string())
        .chain(sidecar.args())
        .collect();
    config[format!("mcp_servers.{own}")] = json!({"command":crate::plain_path(&sidecar.node), "args":args, "env_vars":[], "enabled":true, "tools":tools});
    if !hook_keys.is_empty() {
        if !config["hooks.state"].is_object() {
            config["hooks.state"] = json!({});
        }
        for key in hook_keys {
            config["hooks.state"][key]["enabled"] = json!(false);
        }
    }
}

/// The terminal's line: the real TUI, attached to the seat's server.
pub fn tui_args(plan: &Plan, thread_id: &str, url: &str) -> Vec<String> {
    let mut args: Vec<String> = [
        "resume",
        thread_id,
        "--remote",
        url,
        "--remote-auth-token-env",
        REMOTE_TOKEN_ENV,
    ]
    .map(String::from)
    .to_vec();
    args.extend(plan.tui.iter().cloned());
    if !super::sets_alternate_screen(&plan.tui) {
        args.push(super::NO_ALT_SCREEN.into());
    }
    args
}

/// The port out of the server's `listening on: ws://127.0.0.1:<port>` line.
pub fn listening_port(line: &str) -> Option<u16> {
    let rest = line.split("listening on: ws://127.0.0.1:").nth(1)?;
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    digits.parse().ok().filter(|port| *port != 0)
}

pub fn initialize_params(version: &str) -> Value {
    json!({
        "clientInfo": {"name": "pullcept", "title": "Pullcept", "version": version},
        "capabilities": {"experimentalApi": true},
    })
}

fn overrides(settings: &ThreadSettings, params: &mut Map<String, Value>) {
    if let Some(model) = &settings.model {
        params.insert("model".into(), json!(model));
    }
    if let Some(policy) = &settings.approval_policy {
        params.insert("approvalPolicy".into(), json!(policy));
    }
    if let Some(sandbox) = &settings.sandbox {
        params.insert("sandbox".into(), json!(sandbox));
    }
    if let Some(effort) = &settings.effort {
        params.insert("config".into(), json!({"model_reasoning_effort": effort}));
    }
}

/// Append one instruction part after another, preserving nonempty bytes.
/// The seat's mode decides the base via `seat_instructions` (#303).
pub fn developer_instructions(base: Option<&str>, room: Option<&str>) -> Option<String> {
    match (base.filter(|b| !b.is_empty()), room) {
        (Some(base), Some(room)) => Some(format!("{base}\n\n{room}")),
        (Some(base), None) => Some(base.to_string()),
        (None, Some(room)) => Some(room.to_string()),
        (None, None) => None,
    }
}

/// Compose the seat's developer instructions after loader validation (#303).
/// File mode preserves native common instructions before the character. Legacy
/// selection already contains them; characterless seats retain the old fallback.
pub fn seat_instructions(
    mode: &str,
    character: Option<&str>,
    room: Option<&str>,
    effective: impl FnOnce() -> Result<Option<String>, String>,
) -> Result<Option<String>, String> {
    let base = if mode == "file" {
        let common = effective()?;
        developer_instructions(common.as_deref(), character)
    } else if character.is_none() && room.is_some() {
        effective()?
    } else {
        character.map(str::to_string)
    };
    Ok(developer_instructions(base.as_deref(), room))
}

/// `thread/start`: the character as developer instructions, the person's
/// permissions, model and effort.
pub fn start_params(cwd: &str, instructions: Option<&str>, settings: &ThreadSettings) -> Value {
    let mut params = Map::new();
    params.insert("cwd".into(), json!(cwd));
    params.insert("historyMode".into(), json!("paginated"));
    if let Some(text) = instructions {
        params.insert("developerInstructions".into(), json!(text));
    }
    overrides(settings, &mut params);
    Value::Object(params)
}

/// `thread/resume`: the same character again, every time. A resumed thread
/// keeps its first instructions in its history; the ones handed here are the
/// thread's current ones, which compaction puts back.
pub fn resume_params(
    thread_id: &str,
    cwd: &str,
    instructions: Option<&str>,
    settings: &ThreadSettings,
) -> Value {
    let mut params = Map::new();
    params.insert("threadId".into(), json!(thread_id));
    params.insert("cwd".into(), json!(cwd));
    params.insert("excludeTurns".into(), json!(true));
    if let Some(text) = instructions {
        params.insert("developerInstructions".into(), json!(text));
    }
    overrides(settings, &mut params);
    Value::Object(params)
}

/// The text the new thread is given so it has a rollout before the terminal
/// attaches (an empty thread cannot be resumed). Developer, so it puts no
/// words in the character's mouth or in a room member's; model-free.
pub const SEAT_OPENED: &str =
    "Pullcept opened this conversation as a seat in a room. Room posts arrive as user input.";

pub fn inject_params(thread_id: &str) -> Value {
    json!({
        "threadId": thread_id,
        "items": [{"type": "message", "role": "developer", "content": [{"type": "input_text", "text": SEAT_OPENED}]}],
    })
}

/// The thread id and rollout path out of a `thread/start` or `thread/resume` result.
pub fn thread_of(result: &Value) -> Result<(String, Option<String>), String> {
    let thread = &result["thread"];
    let id = thread["id"]
        .as_str()
        .filter(|id| super::valid_id(id))
        .ok_or("Codex app-server の会話 id を読めません。")?;
    Ok((id.to_string(), thread["path"].as_str().map(str::to_string)))
}

/// What the server says the thread runs with, against what was asked for.
pub fn check_settings(result: &Value, settings: &ThreadSettings) -> Result<(), String> {
    let mismatch = |what: &str| {
        Err(format!(
            "Codex app-server の会話が起動オプションの{what}で始まりませんでした。起動を止めました。"
        ))
    };
    if let Some(model) = &settings.model {
        if result["model"].as_str() != Some(model) {
            return mismatch("モデル");
        }
    }
    if let Some(policy) = &settings.approval_policy {
        if result["approvalPolicy"].as_str() != Some(policy) {
            return mismatch("承認");
        }
    }
    if let Some(sandbox) = &settings.sandbox {
        let active = result["sandbox"]["type"].as_str().unwrap_or_default();
        let expected: &[&str] = match sandbox.as_str() {
            "read-only" => &["readOnly"],
            "workspace-write" => &["workspaceWrite"],
            _ => &["dangerFullAccess", "externalSandbox"],
        };
        if !expected.contains(&active) {
            return mismatch("sandbox");
        }
    }
    if let Some(effort) = &settings.effort {
        if result["reasoningEffort"].as_str() != Some(effort) {
            return mismatch("effort");
        }
    }
    Ok(())
}

/// The seat's `hooks/list` answer: each hook turned off is listed and off,
/// and no Li+ style handler is left on to deliver the character a second time.
pub fn check_hooks(result: &Value, disabled: &[String]) -> Result<(), String> {
    let hooks: Vec<&Value> = result["data"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|entry| entry["hooks"].as_array().into_iter().flatten())
        .collect();
    for key in disabled {
        let found = hooks.iter().find(|h| h["key"].as_str() == Some(key));
        if found.is_none_or(|h| h["enabled"] != json!(false)) {
            return Err("Codex app-server で Li+ の output style hook を止められませんでした。キャラクターが二重に届くため起動を止めました。".into());
        }
    }
    let style_on = hooks.iter().any(|h| {
        h["eventName"] == json!("sessionStart")
            && h["enabled"] == json!(true)
            && h["command"]
                .as_str()
                .is_some_and(|c| c.contains(STYLE_HELPER))
    });
    if style_on {
        return Err("Codex app-server に止めていない Li+ の output style hook が残っています。キャラクターが二重に届くため起動を止めました。".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shared_room_server_carries_no_verbatim_prefix() {
        // The installed layout as Tauri hands it over (#699).
        let sidecar = crate::Sidecar {
            node: r"\\?\C:\p\node.exe".into(),
            runner: None,
            entry: r"\\?\C:\p\sidecar\index.mjs".into(),
        };
        let mut config = json!({});
        shared_room_config(
            &mut config,
            "own",
            std::path::Path::new(r"\\?\C:\p\sidecar\shared-seat.mjs"),
            std::path::Path::new(r"C:\data\seat.json"),
            &sidecar,
            &[],
        );
        let server = &config["mcp_servers.own"];
        assert_eq!(server["command"], r"C:\p\node.exe");
        assert_eq!(
            server["args"],
            json!([
                r"C:\p\sidecar\shared-seat.mjs",
                r"C:\data\seat.json",
                r"C:\p\sidecar\index.mjs"
            ])
        );
        assert!(!config.to_string().contains('?'), "{config}");
    }

    #[test]
    fn held_message_tells_a_running_turn_from_an_open_client_and_names_no_single_cause() {
        let running = held_message(&json!({"type":"active","activeFlags":[]}));
        let open = held_message(&json!({"type":"idle"}));
        assert!(running.contains("処理を続けて"));
        assert!(open.contains("開かれています"));
        assert_eq!(held_message(&Value::Null), open);
        for text in [running, open, SETTINGS_NOT_APPLIED] {
            assert!(text.contains("ほかの端末やアプリ"), "{text}");
            assert!(!text.contains("スマホで"), "{text}");
            assert!(text.contains("履歴は保持しています"), "{text}");
        }
    }
    #[test]
    fn hold_lines_pin_the_native_log_rows_and_carry_no_free_text() {
        let held = held_log_line(
            "T 1",
            &json!({"type":"idle"}),
            23956,
            0,
            Some("C:/app data/codex-seat-sqlite/ab"),
            "2026-11-22T12:41:23Z",
        );
        assert_eq!(held, "[codex-thread-hold] held thread=T_1 at=2026-11-22T12:41:23Z status=idle pid=23956 gateway=0 sqlite_home=\"C:/app data/codex-seat-sqlite/ab\"");
        assert!(held_log_line("T", &Value::Null, 1, 2, None, "t")
            .ends_with("status=- pid=1 gateway=2 sqlite_home=-"));
        let left = left_log_line("T", Some("turn-1"), Some(true), Some(false), "t");
        assert_eq!(
            left,
            "[codex-thread-hold] left thread=T at=t turn=turn-1 turn_ended=yes unsubscribed=no"
        );
        assert!(left_log_line("T", None, None, Some(true), "t")
            .ends_with("turn=- turn_ended=- unsubscribed=yes"));
        for line in [held, left] {
            assert_eq!(line.lines().count(), 1);
        }
    }
    const ID: &str = "01a110c0-c898-75f0-be7d-ffff2e05b9f5";
    fn s(items: &[&str]) -> Vec<String> {
        items.iter().map(|v| v.to_string()).collect()
    }
    fn planned(items: &[&str]) -> Result<Plan, String> {
        plan(&crate::codex::transport_options(&s(items)).unwrap())
    }

    #[test]
    fn yolo_effort_and_model_reach_the_thread_and_flags_beat_config() {
        let p = planned(&[
            "--yolo",
            "-c",
            "model_reasoning_effort=high",
            "-c",
            "model=gpt-a",
            "-m",
            "gpt-b",
        ])
        .unwrap();
        assert_eq!(
            p.thread,
            ThreadSettings {
                model: Some("gpt-b".into()),
                approval_policy: Some("never".into()),
                sandbox: Some("danger-full-access".into()),
                effort: Some("high".into()),
            }
        );
        // Thread options do not prevent sharing a native process.
        assert!(p.server.is_empty());
        let p = planned(&["--dangerously-bypass-approvals-and-sandbox"]).unwrap();
        assert_eq!(p.thread.sandbox.as_deref(), Some("danger-full-access"));
        let p = planned(&[
            "-a",
            "on-request",
            "-s",
            "workspace-write",
            "--enable",
            "x",
            "-C",
            "sub",
        ])
        .unwrap();
        assert_eq!(p.thread.approval_policy.as_deref(), Some("on-request"));
        assert_eq!(p.thread.sandbox.as_deref(), Some("workspace-write"));
        assert_eq!(p.server, s(&["--enable", "x"]));
        let p = planned(&[
            "-c",
            "approval_policy=never",
            "-c",
            "sandbox_mode=read-only",
        ])
        .unwrap();
        assert_eq!(p.thread.approval_policy.as_deref(), Some("never"));
        assert_eq!(p.thread.sandbox.as_deref(), Some("read-only"));
    }

    #[test]
    fn options_with_no_place_are_refused_not_dropped() {
        for bad in [
            vec!["--profile", "work"],
            vec!["--add-dir", "x"],
            vec!["-i", "a.png"],
            vec!["--search"],
            vec!["--oss"],
            vec!["--approve-for-me"],
            vec!["--dangerously-bypass-hook-trust"],
            vec!["first prompt"],
            vec!["-a", "on-failure"],
            vec!["-s", "everything"],
        ] {
            assert!(planned(&bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn terminal_options_stay_on_the_terminal_and_inline_is_kept() {
        let p = planned(&["-c", "tui.theme=dark"]).unwrap();
        assert!(p.server.is_empty());
        let tui = tui_args(&p, ID, "ws://127.0.0.1:5");
        assert_eq!(
            &tui[..6],
            &[
                "resume",
                ID,
                "--remote",
                "ws://127.0.0.1:5",
                "--remote-auth-token-env",
                REMOTE_TOKEN_ENV
            ]
        );
        assert_eq!(
            tui.last().map(String::as_str),
            Some(crate::codex::NO_ALT_SCREEN)
        );
        let chosen = planned(&["-c", "tui.alternate_screen=always"]).unwrap();
        assert!(!tui_args(&chosen, ID, "ws://x").contains(&crate::codex::NO_ALT_SCREEN.to_string()));
        let own = planned(&["--no-alt-screen"]).unwrap();
        assert_eq!(
            tui_args(&own, ID, "ws://x")
                .iter()
                .filter(|a| *a == crate::codex::NO_ALT_SCREEN)
                .count(),
            1
        );
    }

    #[test]
    fn server_line_carries_room_hooks_and_auth_but_never_the_token() {
        let p = planned(&["-c", "model_reasoning_effort=low"]).unwrap();
        let key = r"D:\proj\.codex\hooks.json:session_start:0:1".to_string();
        let sidecar = crate::Sidecar {
            node: "node".into(),
            runner: Some("C:/r/cli.mjs".into()),
            entry: "C:/r/sidecar.ts".into(),
        };
        let args = server_args(&p, "own", &sidecar, &[key.clone()], "ab12").unwrap();
        let tail: Vec<&str> = args
            .iter()
            .rev()
            .take(7)
            .rev()
            .map(String::as_str)
            .collect();
        assert_eq!(
            tail,
            [
                "app-server",
                "--listen",
                LISTEN,
                "--ws-auth",
                "capability-token",
                "--ws-token-sha256",
                "ab12"
            ]
        );
        assert!(args.iter().any(|a| a.starts_with("mcp_servers.own=")));
        assert!(args.contains(&"features.codex_hooks=true".to_string()));
        let off = args.iter().find(|a| a.starts_with("hooks.state=")).unwrap();
        // The value parses as TOML into exactly the one key, turned off.
        let value: TomlValue = off.split_once('=').unwrap().1.parse().unwrap();
        let table = value.as_inline_table().unwrap();
        assert_eq!(table.len(), 1);
        assert_eq!(
            table
                .get(&key)
                .unwrap()
                .as_inline_table()
                .unwrap()
                .get("enabled")
                .unwrap()
                .as_bool(),
            Some(false)
        );
        assert!(!args.iter().any(|a| a.contains(NO_TOKEN)));
        assert!(args.iter().all(|a| !a.contains('%')));
        assert_eq!(hook_override(&[]).unwrap(), None);
        assert!(hook_override(&["it's".into()]).is_err());
        assert!(hook_override(&["a%PATH%".into()]).is_err());
    }
    const NO_TOKEN: &str = "secret-token";

    #[test]
    fn requests_carry_the_character_every_time() {
        let settings = ThreadSettings {
            model: Some("m".into()),
            approval_policy: Some("never".into()),
            sandbox: Some("danger-full-access".into()),
            effort: Some("high".into()),
        };
        let start = start_params("C:/w", Some("CHAR"), &settings);
        assert_eq!(start["developerInstructions"], "CHAR");
        assert_eq!(start["approvalPolicy"], "never");
        assert_eq!(start["sandbox"], "danger-full-access");
        assert_eq!(start["config"]["model_reasoning_effort"], "high");
        assert_eq!(start["historyMode"], "paginated");
        let resume = resume_params(ID, "C:/w", Some("CHAR"), &settings);
        assert_eq!(resume["developerInstructions"], "CHAR");
        assert_eq!(resume["threadId"], ID);
        assert_eq!(resume["model"], "m");
        let bare = start_params("C:/w", None, &ThreadSettings::default());
        assert!(bare.get("developerInstructions").is_none() && bare.get("config").is_none());
        let inject = inject_params(ID);
        assert_eq!(inject["items"][0]["role"], "developer");
    }

    #[test]
    fn the_room_text_follows_the_character_and_never_changes_it() {
        let room = crate::Cli::CodexCli
            .room_system_prompt("pullcept-room-lin-r1")
            .expect("a safe text");
        // The same text a Claude seat is handed on its launch line.
        assert_eq!(
            Some(room.clone()),
            crate::Cli::ClaudeCode.room_system_prompt("pullcept-room-lin-r1")
        );
        assert!(room.contains("mcp__pullcept-room-lin-r1__say_to_room"));
        assert!(room.contains("instructions of the room MCP server mcp__pullcept-room-lin-r1."));
        let character = "# ルナ\n口調は柔らかく。\n";
        let both = developer_instructions(Some(character), Some(&room)).unwrap();
        // The character's bytes come through whole, so the length and sha256
        // the loader checked are still the character's own.
        assert!(both.starts_with(character));
        assert_eq!(&both[character.len()..], format!("\n\n{room}"));
        assert_eq!(
            developer_instructions(None, Some(&room)).as_deref(),
            Some(room.as_str())
        );
        assert_eq!(
            developer_instructions(Some("x"), None).as_deref(),
            Some("x")
        );
        assert_eq!(developer_instructions(Some(""), None), None);
        assert_eq!(developer_instructions(None, None), None);
        let start = start_params("C:/w", Some(&both), &ThreadSettings::default());
        let resume = resume_params(ID, "C:/w", Some(&both), &ThreadSettings::default());
        assert_eq!(
            start["developerInstructions"],
            resume["developerInstructions"]
        );
        assert!(resume["developerInstructions"]
            .as_str()
            .unwrap()
            .ends_with(&room));
    }

    #[test]
    fn file_seats_keep_common_character_and_room_on_start_and_resume() {
        let common = "共通指示\r\n引用 \" & %PATH% 😀";
        let character = "# ルナ\r\n本文\r\n";
        let room = crate::Cli::CodexCli
            .room_system_prompt("pullcept-room-luna-r1")
            .unwrap();
        let text = seat_instructions("file", Some(character), Some(&room), || {
            Ok(Some(common.into()))
        })
        .unwrap()
        .unwrap();
        assert_eq!(text, format!("{common}\n\n{character}\n\n{room}"));
        let start = start_params("C:/w", Some(&text), &ThreadSettings::default());
        let resume = resume_params(ID, "C:/w", Some(&text), &ThreadSettings::default());
        assert_eq!(start["developerInstructions"], text);
        assert_eq!(resume["developerInstructions"], text);
        for common in [None, Some(String::new())] {
            assert_eq!(
                seat_instructions("file", Some(character), Some(&room), || Ok(common)).unwrap(),
                Some(format!("{character}\n\n{room}"))
            );
        }
        assert_eq!(
            seat_instructions("file", Some(character), None, || Err(
                "discovery failed".into()
            )),
            Err("discovery failed".into())
        );
    }

    #[test]
    fn characterless_seat_keeps_the_effective_instructions() {
        assert_eq!(
            seat_instructions("disabled", None, Some("ROOM"), || Ok(Some("COMMON".into())))
                .unwrap(),
            Some("COMMON\n\nROOM".into())
        );
        assert_eq!(
            seat_instructions("disabled", None, Some("ROOM"), || Ok(None)).unwrap(),
            Some("ROOM".into())
        );
        assert!(seat_instructions("disabled", None, Some("ROOM"), || Err(
            "discovery failed".into()
        ))
        .is_err());
        assert_eq!(
            seat_instructions("disabled", None, None, || panic!("no override needed")).unwrap(),
            None
        );
    }

    #[test]
    fn answers_are_checked_against_what_was_asked() {
        // Shapes as Codex 0.160.1 answered thread/start (measured 2026-10-06).
        let result = json!({"thread":{"id":ID,"path":"C:/h/sessions/r.jsonl"},"model":"gpt-5.2","approvalPolicy":"never",
            "sandbox":{"type":"dangerFullAccess"},"reasoningEffort":"low"});
        assert_eq!(
            thread_of(&result).unwrap(),
            (ID.to_string(), Some("C:/h/sessions/r.jsonl".into()))
        );
        let asked = ThreadSettings {
            model: Some("gpt-5.2".into()),
            approval_policy: Some("never".into()),
            sandbox: Some("danger-full-access".into()),
            effort: Some("low".into()),
        };
        assert!(check_settings(&result, &asked).is_ok());
        assert!(check_settings(&result, &ThreadSettings::default()).is_ok());
        for wrong in [
            ThreadSettings {
                sandbox: Some("read-only".into()),
                ..Default::default()
            },
            ThreadSettings {
                effort: Some("high".into()),
                ..Default::default()
            },
            ThreadSettings {
                approval_policy: Some("on-request".into()),
                ..Default::default()
            },
            ThreadSettings {
                model: Some("other".into()),
                ..Default::default()
            },
        ] {
            assert!(check_settings(&result, &wrong).is_err());
        }
        assert!(thread_of(&json!({"thread":{"id":"../x"}})).is_err());
    }

    #[test]
    fn hooks_list_must_show_the_style_hook_off_and_no_other_style_handler_on() {
        let key = "C:\\p\\.codex\\hooks.json:session_start:0:1";
        let list = |enabled: bool, extra: Value| {
            json!({"data":[{"cwd":"C:/p","hooks":[
            {"key":"C:\\p\\.codex\\hooks.json:session_start:0:0","eventName":"sessionStart","command":"bash on-session-start.sh","enabled":true},
            {"key":key,"eventName":"sessionStart","command":"python \"C:/p/.codex/hooks/codex-output-style.py\" hook --root \"C:/p\"","enabled":enabled},
            extra]}]})
        };
        let other = json!({"key":"k","eventName":"userPromptSubmit","command":"x","enabled":true});
        assert!(check_hooks(&list(false, other.clone()), &[key.into()]).is_ok());
        assert!(check_hooks(&list(true, other.clone()), &[key.into()]).is_err());
        assert!(check_hooks(&list(false, other.clone()), &["missing".into()]).is_err());
        let second = json!({"key":"k2","eventName":"sessionStart","command":"python codex-output-style.py hook","enabled":true});
        assert!(check_hooks(&list(false, second), &[key.into()]).is_err());
    }

    #[test]
    fn the_bound_port_is_read_from_the_banner() {
        assert_eq!(
            listening_port("  listening on: ws://127.0.0.1:57367"),
            Some(57367)
        );
        assert_eq!(
            listening_port("  readyz: http://127.0.0.1:57367/readyz"),
            None
        );
        assert_eq!(listening_port("  listening on: ws://127.0.0.1:0"), None);
    }
}
