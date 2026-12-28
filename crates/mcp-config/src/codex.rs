//! Codex CLI 0.160: room MCP on the launch line, guarded root hook, native history.
use super::*;
use toml_edit::{Document as DocumentMut, Item};
pub mod activity;
pub mod admission;
pub mod app_server;
pub mod style_setup;
pub mod style_diagnostic;
pub mod instructions_diagnostic;
pub mod remote;
mod character;
pub mod limit;
pub mod prompt_turn;
pub mod status;
pub use character::{check_command_length, instruction_value, transport_options};

pub const LAUNCH_ID_ENV: &str = "PULLCEPT_LAUNCH_ID";
pub const LAUNCH_ROOM_ENV: &str = "PULLCEPT_LAUNCHED_ROOM";
pub const NATIVE_URL_ENV: &str = "PULLCEPT_NATIVE_URL";
pub const OUTPUT_STYLE_ENV: &str = "LI_PLUS_OUTPUT_STYLE";
pub const NATIVE_PATH: &str = "/hooks/codex-session";
pub const SIDECAR_ENV: &[&str] = &[
    crate::session_control::CAPABILITY_ENV,
    LAUNCH_ID_ENV,
    admission::REQUIRED_ENV,
    ROOM_TOKEN_ENV,
    LAUNCHED_AS_ENV,
    LAUNCH_ROOM_ENV,
    "PULLCEPT_ROOM_URL",
    "PULLCEPT_AGENT_NAME",
    "PULLCEPT_ACCOUNT_NAME",
    "PULLCEPT_ACCOUNT_ID",
    ROOM_ID_ENV,
    "PULLCEPT_AGENT_HUE",
    "PULLCEPT_UNSEEN_HISTORY",
];

pub fn runtime_args(
    base: &[String],
    own: &str,
    disabled: &[String],
    sidecar: &Sidecar,
) -> Result<Vec<String>, String> {
    let (command, args) = sidecar_paths(sidecar)?;
    let mut line = launch_args(&transport_options(base)?, own, disabled);
    line.extend(["-c".into(), room_server_definition(own, &command, &args)]);
    Ok(line)
}

/// The room server's whole `-c` table for a seat named `own` (#297). The same
/// table rides on the CLI's line (`runtime_args`) or, for a seat launched
/// through its own app-server (#299), on that server's line: wherever the
/// process that starts MCP servers is.
pub(crate) fn room_server_definition(own: &str, command: &str, args: &[String]) -> String {
    let vars = SIDECAR_ENV
        .iter()
        .map(|key| format!("'{key}'"))
        .collect::<Vec<_>>()
        .join(",");
    // The only registration (#297). The whole table, so it works before project trust
    // and an entry left in a trusted project's config cannot override this launch.
    let args = args.iter().map(|arg| instruction_value(arg)).collect::<Vec<_>>().join(",");
    format!("mcp_servers.{own}={{command={},args=[{args}],env_vars=[{vars}],enabled=true,tools={{say_to_room={{approval_mode='approve'}},read_room_history={{approval_mode='approve'}},list_room_topics={{approval_mode='approve'}},search_room_history={{approval_mode='approve'}},my_usage={{approval_mode='approve'}},status={{approval_mode='approve'}},list_account_sessions={{approval_mode='approve'}},account_session_status={{approval_mode='approve'}},control_account_session={{approval_mode='approve'}},mcp_server_status={{approval_mode='approve'}},restart_mcp_server={{approval_mode='approve'}}}}}}", instruction_value(command))
}

/// The room server's command and arguments as its table carries them, or why
/// they cannot be carried: the Node.js the sidecar runs on (#699), then the
/// runner where there is one, then the entry.
pub fn sidecar_paths(sidecar: &Sidecar) -> Result<(String, Vec<String>), String> {
    let slash = |p: &str| p.replace('\\', "/");
    let command = slash(&crate::plain_path(&sidecar.node).to_string_lossy());
    let args: Vec<String> = sidecar.args().iter().map(|arg| slash(arg)).collect();
    if std::iter::once(&command).chain(&args).any(|p| !console_safe(p) || p.contains("'''")) {
        return Err("Codex MCP runner path cannot be carried by the Windows launch line".into());
    }
    Ok((command, args))
}

pub fn launch_args(base: &[String], own: &str, disabled: &[String]) -> Vec<String> {
    let mut args = base.to_vec();
    for name in disabled
        .iter()
        .map(String::as_str)
        .chain(std::iter::once(own))
    {
        args.extend([
            "-c".into(),
            format!("mcp_servers.{name}.enabled={}", name == own),
        ]);
    }
    args.extend(["-c".into(), "features.codex_hooks=true".into()]);
    if !sets_alternate_screen(base) {
        args.push(NO_ALT_SCREEN.into());
    }
    args
}

/// Inline TUI: the seat's terminal keeps Codex's output as scrollback (#293).
/// Accepted after `resume <id>` as well as on a fresh line (`codex resume --help`, 0.160).
pub const NO_ALT_SCREEN: &str = "--no-alt-screen";

/// The person already chose the screen mode: the flag itself, or a `-c` value keyed
/// `tui.alternate_screen` in any form the option parsing accepts. Adding ours then
/// would only risk a launch the CLI refuses.
fn sets_alternate_screen(args: &[String]) -> bool {
    let mut i = 0;
    while i < args.len() {
        let arg = args[i].as_str();
        if arg == "--" {
            return false;
        }
        if arg == NO_ALT_SCREEN {
            return true;
        }
        let config = if ["-c", "--config"].contains(&arg) {
            i += 1;
            args.get(i).map(String::as_str)
        } else {
            arg.strip_prefix("--config=").or_else(|| arg.strip_prefix("-c="))
        };
        if config
            .and_then(|c| c.split_once('='))
            .is_some_and(|(key, _)| key.trim() == "tui.alternate_screen")
        {
            return true;
        }
        i += 1;
    }
    false
}

/// Codex resolves a --cd value against the process's original working directory.
pub fn effective_cwd(initial: &Path, args: &[String]) -> Result<PathBuf, String> {
    let mut cwd = initial.to_path_buf();
    let mut i = 0;
    while i < args.len() {
        let arg = &args[i];
        let target = if ["-C", "--cd"].contains(&arg.as_str()) {
            i += 1;
            Some(
                args.get(i)
                    .ok_or("Codex --cd requires a directory")?
                    .as_str(),
            )
        } else {
            arg.strip_prefix("--cd=")
                .or_else(|| arg.strip_prefix("-C="))
        };
        if let Some(target) = target {
            cwd = initial.join(target);
        } else if !arg.contains('=')
            && [
                "-c",
                "--config",
                "-p",
                "--profile",
                "-m",
                "--model",
                "-a",
                "--ask-for-approval",
                "-s",
                "--sandbox",
                "--add-dir",
                "--enable",
                "--disable",
                "-i",
                "--image",
            ]
            .contains(&arg.as_str())
        {
            i += 1;
        }
        i += 1;
    }
    if !cwd.is_dir() {
        return Err(format!(
            "Codex の作業フォルダーがありません: {}",
            cwd.display()
        ));
    }
    Ok(cwd)
}

/// app-server rejects --profile. Only the profile's discovery setting is carried
/// over; the actual interactive command still receives the original profile.
pub fn discovery_options(args: &[String], home: &Path) -> Result<Vec<String>, String> {
    let mut options = Vec::new();
    let mut profile = None;
    let mut i = 0;
    while i < args.len() {
        let arg = &args[i];
        if ["-p", "--profile"].contains(&arg.as_str()) {
            i += 1;
            profile = Some(
                args.get(i)
                    .ok_or("Codex --profile requires a name")?
                    .as_str(),
            );
        } else if let Some(name) = arg.strip_prefix("--profile=") {
            profile = Some(name);
        } else {
            options.push(arg.clone());
            if !arg.contains('=')
                && [
                    "-c",
                    "--config",
                    "-m",
                    "--model",
                    "-a",
                    "--ask-for-approval",
                    "-s",
                    "--sandbox",
                    "-C",
                    "--cd",
                    "--add-dir",
                    "--enable",
                    "--disable",
                    "-i",
                    "--image",
                ]
                .contains(&arg.as_str())
            {
                i += 1;
                if let Some(value) = args.get(i) {
                    options.push(value.clone());
                }
            }
        }
        i += 1;
    }
    if let Some(name) = profile {
        if name.is_empty() || name.contains(['/', '\\', ':']) {
            return Err("Codex profile 名にパスは指定できません。".into());
        }
        let file = home.join(format!("{name}.config.toml"));
        let text = std::fs::read_to_string(&file)
            .map_err(|_| format!("Codex profile を読めません: {}", file.display()))?;
        let doc: DocumentMut = text
            .parse()
            .map_err(|_| format!("Codex profile の TOML を読めません: {}", file.display()))?;
        if let Some(markers) = doc.get("project_root_markers") {
            let markers = markers
                .as_array()
                .ok_or("Codex profile の project_root_markers は文字列配列が必要です。")?;
            let markers=markers.iter().map(|v|{
                let s=v.as_str().ok_or("Codex project_root_markers は文字列配列が必要です。")?;
                if s.contains(['\'', '\r', '\n']) {return Err("Codex profile の project_root_markers を discovery に保持できません。診断端末で確認してください。");}
                Ok(format!("'{s}'"))
            }).collect::<Result<Vec<_>,&str>>()?.join(",");
            options.splice(
                0..0,
                ["-c".into(), format!("project_root_markers=[{markers}]")],
            );
        }
    }
    Ok(options)
}

/// Mirrors native 0.160 git-utils/trust.rs ownership checks, then the loader's
/// root_checkout_hooks_folder_for_dir mapping. No unrelated checkout is written.
pub fn native_hook_dir(cwd: &Path, config_dir: &Path) -> Result<PathBuf, String> {
    fn metadata_text(path: &Path) -> Result<String, String> {
        let meta =
            std::fs::symlink_metadata(path).map_err(|_| "Codex hook の Git 境界を読めません。")?;
        if !meta.is_file() || meta.file_type().is_symlink() || meta.len() > 65536 {
            return Err("Codex hook の Git 境界が不正です。".into());
        }
        std::fs::read_to_string(path).map_err(|_| "Codex hook の Git 境界を読めません。".into())
    }
    fn gitdir(path: &Path) -> Result<PathBuf, String> {
        let text = metadata_text(path)?;
        let target = text
            .trim()
            .strip_prefix("gitdir:")
            .filter(|v| !v.trim().is_empty())
            .ok_or("Codex hook の .git 参照が不正です。")?;
        Ok(path.parent().unwrap().join(target.trim()))
    }
    fn canonical(path: &Path) -> Result<PathBuf, String> {
        std::fs::canonicalize(path).map_err(|_| "Codex hook の Git 境界を確認できません。".into())
    }
    fn mismatch() -> String {
        "Codex hook の root checkout が同じ Git repository に属することを確認できません。診断端末で worktree の登録を確認してください。".into()
    }
    let cwd = canonical(cwd)?;
    let config_dir = canonical(config_dir)?;
    for ancestor in cwd.ancestors() {
        let marker = ancestor.join(".git");
        if marker.is_dir() && marker.join("HEAD").exists() {
            break;
        }
        if marker.is_file() {
            let linked = gitdir(&marker)?;
            if std::fs::symlink_metadata(&linked)
                .map_err(|_| mismatch())?
                .file_type()
                .is_symlink()
            {
                return Err(mismatch());
            }
            let linked = canonical(&linked)?;
            let worktrees = linked.parent().ok_or_else(mismatch)?;
            if worktrees.file_name().and_then(|v| v.to_str()) != Some("worktrees") {
                return Ok(config_dir);
            }
            let common = worktrees.parent().ok_or_else(mismatch)?;
            let registered = linked.join(metadata_text(&linked.join("gitdir"))?.trim());
            if registered.file_name().and_then(|v| v.to_str()) != Some(".git")
                || canonical(registered.parent().ok_or_else(mismatch)?)? != ancestor
                || canonical(&linked.join(metadata_text(&linked.join("commondir"))?.trim()))?
                    != common
            {
                return Err(mismatch());
            }
            let main = common.parent().ok_or_else(mismatch)?;
            let main_marker = main.join(".git");
            let main_git = if main_marker.is_dir() {
                main_marker
            } else {
                gitdir(&main_marker)?
            };
            if canonical(&main_git)? != common {
                return Err(mismatch());
            }
            let relative = config_dir.strip_prefix(ancestor).map_err(|_| mismatch())?;
            let target = main.join(relative);
            let existing = target
                .ancestors()
                .find(|dir| dir.exists())
                .ok_or_else(mismatch)?;
            if !canonical(existing)?.starts_with(main) {
                return Err(mismatch());
            }
            return Ok(target);
        }
    }
    Ok(config_dir)
}

fn check_write_path(dir: &Path, name: &str) -> Result<(), String> {
    let boundary =
        std::fs::canonicalize(dir).map_err(|_| "Codex 設定の配置先を確認できません。")?;
    let target = dir.join(".codex").join(name);
    for existing in target.ancestors() {
        match std::fs::symlink_metadata(existing) {
            Ok(_) => {
                let resolved = std::fs::canonicalize(existing)
                    .map_err(|_| "Codex 設定のリンク先を確認できません。")?;
                if !resolved.starts_with(&boundary) {
                    return Err("Codex 設定／hook のリンク先が認定した配置先の外にあります。登録せず起動を止めました。".into());
                }
                return Ok(());
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(_) => return Err("Codex 設定の配置境界を調べられません。".into()),
        }
    }
    Err("Codex 設定の配置境界を確認できません。".into())
}

fn document(dir: &Path) -> Result<DocumentMut, String> {
    check_write_path(dir, "config.toml")?;
    let path = dir.join(".codex/config.toml");
    match std::fs::read_to_string(&path) {
        Ok(text) => text.parse().map_err(|_| {
            format!(
                "{}: Codex 設定の TOML を読めません。診断端末で設定ファイルを確認してください。",
                path.display()
            )
        }),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(DocumentMut::new()),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

/// Readies the effective cwd for a seat. Nothing about the room is written (#297).
///
/// The room server reaches Codex on the launch line alone (`runtime_args`): the
/// whole table, its approvals and the names of the variables it reads, before
/// project trust as well as after. What the launch needs on disk is the `.codex`
/// folder: native discovery lists a project layer for that folder whether or not
/// it holds a config.toml, and the seat's hook is placed through that layer.
///
/// Registrations an earlier build wrote into this folder's config.toml are
/// removed: they were disabled there and never started a server, and every build
/// that wrote them also carried the whole definition on its launch line. Only
/// app-owned entries go (the room prefix and an account id in their env); other
/// keys, entries and comments stay, and a file with none is not rewritten.
pub fn prepare_project(dir: &Path) -> Result<(), String> {
    check_write_path(dir, "config.toml")?;
    std::fs::create_dir_all(dir.join(".codex")).map_err(|e| e.to_string())?;
    let mut doc = document(dir)?;
    let Some(servers) = doc
        .get_mut("mcp_servers")
        .and_then(Item::as_table_like_mut)
    else {
        return Ok(());
    };
    let owned: Vec<String> = servers
        .iter()
        .filter(|(key, entry)| {
            key.starts_with(SERVER_PREFIX)
                && entry
                    .get("env")
                    .and_then(|env| env.get("PULLCEPT_ACCOUNT_ID"))
                    .is_some()
        })
        .map(|(key, _)| key.to_string())
        .collect();
    if owned.is_empty() {
        return Ok(());
    }
    for key in &owned {
        servers.remove(key);
    }
    // The table was the app's when nothing else is left in it.
    if servers.is_empty() {
        doc.remove("mcp_servers");
    }
    check_write_path(dir, "config.toml")?;
    std::fs::write(dir.join(".codex/config.toml"), doc.to_string()).map_err(|e| e.to_string())
}

/// Add the session-id hook (`codex-session.mjs`) to the project's
/// `hooks.json`, run by `node` — the Node.js the sidecar runs on (#699).
///
/// The hook's command goes through a shell, so `node` is written unquoted and
/// must be a `line_word`: the caller hands in its 8.3 form when the long one
/// holds a space (`session::line_path`). The script stays quoted as before.
pub fn register_hook(dir: &Path, node: &Path, script: &Path) -> Result<(), String> {
    let script = &crate::plain_path(script);
    if !console_safe(&script.to_string_lossy()) {
        return Err("Codex hook path contains shell characters".into());
    }
    let node = line_word(node).ok_or("Codex hook の Node.js のパスを起動の行へ安全に運べません。")?;
    // A mapped nested root may not exist yet. Validate its existing ancestry
    // before creating it, then enforce the actual .codex/file write boundary.
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    check_write_path(dir, "hooks.json")?;
    let path = dir.join(".codex/hooks.json");
    let mut root = read_config(&path)?;
    let hooks = root
        .as_object_mut()
        .unwrap()
        .entry("hooks")
        .or_insert_with(|| json!({}));
    let hooks = hooks.as_object_mut().ok_or("hooks must be an object")?;
    let handlers = hooks.entry("SessionStart").or_insert_with(|| json!([]));
    let handlers = handlers
        .as_array_mut()
        .ok_or("SessionStart must be an array")?;
    let command = format!("{node} \"{}\"", script.to_string_lossy().replace('\\', "/"));
    let handler = json!({"hooks":[{"type":"command","command":command,"timeout":10}]});
    // Idempotent without touching other commands or their trust state. A
    // handler an earlier registration left with another Node.js or script
    // location (dev build, installed, moved install) is replaced, not kept
    // beside this one (#701), and where it stands, so that no other handler
    // moves (#797).
    let current = handlers.iter().position(|h| h == &handler);
    let kept = match current.or_else(|| handlers.iter().position(is_session_hook)) {
        Some(at) => {
            handlers[at] = handler;
            at
        }
        None => {
            handlers.push(handler);
            handlers.len() - 1
        }
    };
    let dropped = drop_handlers(handlers, |at, h| at != kept && is_session_hook(h));
    if current.is_some() && !dropped {
        return Ok(());
    }
    std::fs::create_dir_all(dir.join(".codex")).map_err(|e| e.to_string())?;
    check_write_path(dir, "hooks.json")?;
    std::fs::write(path, serde_json::to_string_pretty(&root).unwrap()).map_err(|e| e.to_string())
}

/// The Codex CLI seat's session-id hook, or nothing when its Node.js cannot be
/// written onto the hook's line (#701).
///
/// `Ok(false)` when `node` is not a `line_word` — a path holding a space or a
/// name outside ASCII on a volume that keeps no 8.3 name for it — and nothing is
/// written. The seat launches without the hook, as the status line does without
/// its command (`session::status_command_beside`): the first conversation id is
/// then not delivered, and the caller says so. No quoting is tried instead, for
/// the reason `register_hook` gives. Every other refusal `register_hook` makes
/// still stops the launch.
pub fn register_session_hook(dir: &Path, node: &Path, script: &Path) -> Result<bool, String> {
    if line_word(node).is_none() {
        return Ok(false);
    }
    register_hook(dir, node, script).map(|()| true)
}

/// Why `register_session_hook` wrote nothing for `node`, in the words the
/// launch's notice and [`SESSION_HOOK_LOG_FILE`] both carry (#731). The path
/// is the one a person would look for, without the `\\?\` prefix.
pub fn session_hook_skip_reason(node: &Path) -> String {
    format!(
        "Node.js のパス（{}）に空白か ASCII 外の文字があり、8.3 形式の短い名前もありません。この席の会話 id は記録されず、続きから再開できません",
        crate::plain_path(node).display()
    )
}

/// One line per Codex CLI seat launched without its session-id hook (#731),
/// beside the app's other logs (`logs/<SESSION_HOOK_LOG_FILE>`): the notice
/// on the screen is replaced by the next one, and this is where the skip can
/// still be read afterwards.
pub const SESSION_HOOK_LOG_FILE: &str = "codex-session-hook.log";

/// One line of [`SESSION_HOOK_LOG_FILE`]: `[codex-session-hook] skipped
/// room=<topic id> account=<account id> at=<time> <reason>`, the shape of
/// `claude_resume::log_line`.
pub fn session_hook_log_line(topic_id: &str, account_id: &str, at: &str, reason: &str) -> String {
    crate::claude_resume::tagged_log_line("codex-session-hook", "skipped", topic_id, account_id, at, reason)
}

/// A `SessionStart` handler `register_hook` wrote: one command hook that runs
/// the sidecar's `codex-session.mjs`, whatever Node.js or folder it names.
fn is_session_hook(handler: &Value) -> bool {
    let Some([hook]) = handler.get("hooks").and_then(Value::as_array).map(Vec::as_slice) else {
        return false;
    };
    hook.get("type").and_then(Value::as_str) == Some("command")
        && hook
            .get("command")
            .and_then(Value::as_str)
            .is_some_and(|command| command.ends_with("/codex-session.mjs\""))
}

/// Takes the `SessionStart` handlers `drop` picks out without moving any other,
/// and says whether there were any.
///
/// Codex keys a hook's trust by its place in `SessionStart`, so an entry with
/// others after it is emptied where it stands; only one at the end is dropped.
fn drop_handlers(handlers: &mut Vec<Value>, drop: impl Fn(usize, &Value) -> bool) -> bool {
    let mut dropped = false;
    for at in (0..handlers.len()).rev() {
        if !drop(at, &handlers[at]) {
            continue;
        }
        dropped = true;
        if at + 1 == handlers.len() {
            handlers.pop();
        } else {
            handlers[at] = json!({"hooks": []});
        }
    }
    dropped
}

/// Whether a session hook names a Node.js or a script that is no longer there
/// (#795). Only an absolute path can be looked up from here: a bare `node` is
/// left to the shell, and a command of any other shape than the one
/// `register_hook` writes is not read. A path that cannot be looked up is not
/// taken as missing.
fn session_hook_is_stale(handler: &Value) -> bool {
    let Some((node, script)) = handler["hooks"][0]["command"]
        .as_str()
        .and_then(|command| command.strip_suffix('"')?.split_once(" \""))
    else {
        return false;
    };
    if node.contains([' ', '"']) || script.contains('"') {
        return false;
    }
    [node, script]
        .iter()
        .map(Path::new)
        .any(|path| path.is_absolute() && matches!(path.try_exists(), Ok(false)))
}

/// Takes a session hook whose files are gone out of the `hooks.json` a seat in
/// `cwd` reads, and says whether it wrote (#795).
///
/// For the app-server launch, which registers no such hook and so never
/// replaces one (`register_hook`). `cwd` is the effective cwd `prepare_project`
/// readied: its own `.codex` is the project layer nearest to it, so the file is
/// found without asking the CLI. Nothing is created. The user-wide file (`cwd`'s
/// `.codex` being `codex_home`) never held this hook and is left alone.
pub fn remove_stale_session_hook(cwd: &Path, codex_home: &Path) -> Result<bool, String> {
    let same = |a: &Path, b: &Path| matches!((a.canonicalize(), b.canonicalize()), (Ok(a), Ok(b)) if a == b);
    if same(&cwd.join(".codex"), codex_home) {
        return Ok(false);
    }
    let dir = native_hook_dir(cwd, cwd)?;
    check_write_path(&dir, "hooks.json")?;
    let path = dir.join(".codex/hooks.json");
    let mut root = read_config(&path)?;
    let Some(handlers) = root
        .get_mut("hooks")
        .and_then(|hooks| hooks.get_mut("SessionStart"))
        .and_then(Value::as_array_mut)
    else {
        return Ok(false);
    };
    if !drop_handlers(handlers, |_, h| is_session_hook(h) && session_hook_is_stale(h)) {
        return Ok(false);
    }
    check_write_path(&dir, "hooks.json")?;
    std::fs::write(path, serde_json::to_string_pretty(&root).unwrap()).map_err(|e| e.to_string())?;
    Ok(true)
}

pub fn hook_dir_from_layers(cwd: &Path, layers: &[Value]) -> Result<PathBuf, String> {
    let cwd = std::fs::canonicalize(cwd).map_err(|e| e.to_string())?;
    for layer in layers {
        let Some(folder) = layer.get("folder").and_then(Value::as_str) else {
            continue;
        };
        let folder = PathBuf::from(folder);
        if folder.file_name().and_then(|v| v.to_str()) != Some(".codex") {
            continue;
        }
        let Some(parent) = folder.parent() else {
            continue;
        };
        let root = std::fs::canonicalize(parent).map_err(|e| e.to_string())?;
        // Only an actual native layer in this cwd's ancestry can be written.
        if cwd.starts_with(&root) {
            return Ok(root);
        }
    }
    Err("Codex がこの作業フォルダー内の project layer を見つけませんでした。診断端末でフォルダーの信頼と project_root_markers を確認してください。登録先を確認できないため起動しません。".into())
}

pub fn valid_id(id: &str) -> bool {
    id.len() == 36
        && id.bytes().enumerate().all(|(i, b)| {
            if [8, 13, 18, 23].contains(&i) {
                b == b'-'
            } else {
                b.is_ascii_hexdigit()
            }
        })
}

pub fn native_matches<'a>(
    value: &'a Value,
    room: &str,
    account: &str,
    launch: &str,
    known: Option<&str>,
) -> Option<&'a str> {
    let get = |key: &str| value.get(key).and_then(Value::as_str);
    let id = get("session_id")?;
    (get("hook_event_name") == Some("SessionStart")
        && get("room_id") == Some(room)
        && get("account_id") == Some(account)
        && get("launch_id") == Some(launch)
        && valid_id(id)
        && known.is_none_or(|known| known == id))
    .then_some(id)
}

/// The rollout of conversation `id` that is being written: the latest of its
/// files, or `None` when it has none yet.
///
/// **One conversation can span several files** (#598). Codex CLI 0.170.0
/// carries a rollout on in a new file named `rollout-<time>-<id>_<other id>.jsonl`,
/// whose first line is a `session_meta` naming the same `id`; the file before
/// it stops growing. When or why it does so is not known here, so nothing is
/// assumed about it: a file is this conversation's by its name and, for such a
/// continuation, by the id its first line names. Among them the latest is the
/// one whose name sorts last on `<time>`, then on the other id — both are
/// written so that later sorts after earlier.
///
/// `sessions/` is looked in first and `archived_sessions/` only when it has
/// none. An empty file is not one yet. A failure to read a directory or a
/// candidate is an error, not missing history.
pub fn transcript_checked(home: &Path, id: &str) -> Result<Option<PathBuf>, std::io::Error> {
    if !valid_id(id) {
        return Ok(None);
    }
    /// Where a file of this conversation sorts, or `None` when its name is
    /// not one: `<time>` part, then the continuation's other id (empty for
    /// the first file).
    fn place(name: &str, id: &str) -> Option<(String, String)> {
        let rest = name.strip_suffix(".jsonl")?;
        if let Some(head) = rest.strip_suffix(&format!("-{id}")) {
            return Some((head.to_owned(), String::new()));
        }
        let (head, other) = rest.rsplit_once('_')?;
        let head = head.strip_suffix(&format!("-{id}"))?;
        valid_id(other).then(|| (head.to_owned(), other.to_owned()))
    }
    fn find(
        dir: &Path,
        id: &str,
        depth: usize,
        found: &mut Vec<((String, String), PathBuf)>,
    ) -> Result<(), std::io::Error> {
        let entries = match std::fs::read_dir(dir) {
            Ok(entries) => entries,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(e),
        };
        for entry in entries {
            let entry = entry?;
            let path = entry.path();
            let kind = entry.file_type()?;
            if kind.is_file() {
                if let Some(key) = place(&entry.file_name().to_string_lossy(), id) {
                    if entry.metadata()?.len() > 0 {
                        found.push((key, path));
                    }
                }
            } else if kind.is_dir() && depth > 0 {
                find(&path, id, depth - 1, found)?;
            }
        }
        Ok(())
    }
    /// Whether a continuation's first line is the `session_meta` of `id`. A
    /// first line not yet written out is not yet this conversation's.
    fn continues(path: &Path, id: &str) -> Result<bool, std::io::Error> {
        #[derive(serde::Deserialize)]
        struct Meta {
            #[serde(rename = "type")]
            kind: String,
            payload: Payload,
        }
        #[derive(serde::Deserialize)]
        struct Payload {
            #[serde(default)]
            id: Option<String>,
            #[serde(default)]
            session_id: Option<String>,
        }
        let file = std::io::BufReader::new(std::fs::File::open(path)?);
        match serde_json::Deserializer::from_reader(file)
            .into_iter::<Meta>()
            .next()
        {
            Some(Ok(meta)) => Ok(meta.kind == "session_meta"
                && (meta.payload.id.as_deref() == Some(id)
                    || meta.payload.session_id.as_deref() == Some(id))),
            Some(Err(e)) if e.is_io() => Err(e.into()),
            _ => Ok(false),
        }
    }
    for (root, depth) in [("sessions", 3), ("archived_sessions", 0)] {
        let mut found = Vec::new();
        find(&home.join(root), id, depth, &mut found)?;
        found.sort_by(|a, b| b.0.cmp(&a.0));
        for ((_, other), path) in found {
            if other.is_empty() || continues(&path, id)? {
                return Ok(Some(path));
            }
        }
    }
    Ok(None)
}

pub fn transcript(home: &Path, id: &str) -> Option<PathBuf> {
    transcript_checked(home, id).ok().flatten()
}

pub fn supported_version(text: &str) -> bool {
    let parts: Vec<u32> = text
        .trim()
        .strip_prefix("codex-cli ")
        .unwrap_or("")
        .split('.')
        .map(|v| v.parse().unwrap_or(0))
        .collect();
    parts.len() >= 3 && (parts[0] > 0 || parts[1] >= 160)
}

pub fn reject_options(args: &[String]) -> Result<(), String> {
    transport_options(args)?;
    let mut value_next = false;
    for arg in args {
        if value_next {
            value_next = false;
            continue;
        }
        if arg == "--" {
            break;
        }
        let head = arg.split('=').next().unwrap_or(arg);
        if [
            "--last",
            "--all",
            "--session-id",
            "--settings",
            "--remote",
            "--worktree",
        ]
        .contains(&head)
            || arg.contains(SESSION_ID_PLACEHOLDER)
            || (!arg.starts_with('-')
                && [
                    "agents",
                    "exec",
                    "e",
                    "review",
                    "login",
                    "logout",
                    "mcp",
                    "plugin",
                    "app-server",
                    "remote-control",
                    "app",
                    "completion",
                    "update",
                    "doctor",
                    "sandbox",
                    "debug",
                    "apply",
                    "a",
                    "resume",
                    "queue",
                    "archive",
                    "delete",
                    "migrate-rollouts",
                    "unarchive",
                    "fork",
                    "cloud",
                    "exec-server",
                    "features",
                    "help",
                ]
                .contains(&head))
        {
            return Err(format!(
                "Codex の対話起動に {arg} は指定できません。再開 ID はトピックから渡します。"
            ));
        }
        value_next = !arg.contains('=')
            && [
                "-c",
                "--config",
                "-p",
                "--profile",
                "-m",
                "--model",
                "-a",
                "--ask-for-approval",
                "-s",
                "--sandbox",
                "-C",
                "--cd",
                "--add-dir",
                "--enable",
                "--disable",
                "-i",
                "--image",
            ]
            .contains(&head);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    const ID: &str = "12345678-1234-1234-1234-123456789abc";
    fn scratch() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("pullcept-codex-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(dir.join(".codex")).unwrap();
        dir
    }
    fn room<'a>(sidecar: &'a Sidecar, account: &'a str, room_id: &'a str) -> RoomRegistration<'a> {
        RoomRegistration {
            room_url: "ws://127.0.0.1:12345",
            token: "secret-never-in-argv",
            account_id: account,
            room_id,
            agent_name: "Codex Luna",
            agent_hue: Some(120.),
            unseen_history: true,
            sidecar,
        }
    }
    /// A config.toml as builds before #297 left it: two seats' disabled entries.
    const OLD_BUILD: &str = "# retained comment
model = 'gpt-6'
developer_instructions = 'existing identity'

[mcp_servers]

[mcp_servers.foreign]
command='custom'

[mcp_servers.pullcept-room-a-0000000a]
command = \"node\"
args = [\"C:/r/cli.mjs\", \"C:/r/sidecar.ts\"]
enabled = false
env_vars = [\"PULLCEPT_ROOM_TOKEN\", \"PULLCEPT_LAUNCHED_AS\", \"PULLCEPT_LAUNCHED_ROOM\"]

[mcp_servers.pullcept-room-a-0000000a.env]
PULLCEPT_ROOM_URL = \"ws://127.0.0.1:1\"
PULLCEPT_AGENT_NAME = \"Codex Luna\"
PULLCEPT_ACCOUNT_ID = \"a\"
PULLCEPT_ROOM_ID = \"t\"

[mcp_servers.pullcept-room-b-0000000b]
command = \"node\"
enabled = false

[mcp_servers.pullcept-room-b-0000000b.env]
PULLCEPT_ROOM_URL = \"ws://127.0.0.1:12345\"
PULLCEPT_ACCOUNT_ID = \"b\"

[mcp_servers.pullcept-room-hand]
command='hand-written'

[mcp_servers.other-tool.env]
PULLCEPT_ACCOUNT_ID = \"not-ours\"
";
    #[test]
    fn launch_writes_no_room_registration_and_removes_what_old_builds_left() {
        let dir = scratch();
        let script = dir.join("sidecar.ts");
        let path = dir.join(".codex/config.toml");
        std::fs::write(&path, OLD_BUILD).unwrap();
        prepare_project(&dir).unwrap();
        let doc = document(&dir).unwrap();
        let text = doc.to_string();
        assert!(text.contains("# retained comment"));
        assert_eq!(doc["developer_instructions"].as_str(), Some("existing identity"));
        assert_eq!(doc["mcp_servers"]["foreign"]["command"].as_str(), Some("custom"));
        // Prefix without an account id, or an account id without the prefix: not ours.
        assert_eq!(doc["mcp_servers"]["pullcept-room-hand"]["command"].as_str(), Some("hand-written"));
        assert!(doc["mcp_servers"].get("other-tool").is_some());
        // Every app-owned entry goes, whatever room address it carries.
        assert!(!text.contains("pullcept-room-a-") && !text.contains("pullcept-room-b-"));
        // Nothing left to remove: the file is not rewritten.
        prepare_project(&dir).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), text);

        // A table the app made and emptied goes with its entries.
        std::fs::write(&path, "model = 'kept'

[mcp_servers]

[mcp_servers.pullcept-room-a-0000000a.env]
PULLCEPT_ACCOUNT_ID = \"a\"
").unwrap();
        prepare_project(&dir).unwrap();
        let doc = document(&dir).unwrap();
        assert!(doc.get("mcp_servers").is_none());
        assert_eq!(doc["model"].as_str(), Some("kept"));

        // A folder without one gets the .codex folder discovery needs, and no file.
        let fresh = std::env::temp_dir().join(format!("pullcept-codex-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&fresh).unwrap();
        prepare_project(&fresh).unwrap();
        assert!(fresh.join(".codex").is_dir());
        assert!(!fresh.join(".codex/config.toml").exists());
        std::fs::remove_dir_all(fresh).unwrap();

        // The seat's line carries only its own server; no sibling is named.
        let own = server_name_for("a", "t");
        let args = super::super::launch_args(
            &["--model".into(), "gpt-6".into()],
            Some(Cli::CodexCli),
            &own,
            Some("character"),
            &[],
            Some(&crate::SeatReport {
                status_command: "claude-status".into(),
                hooks: serde_json::json!({ "PreToolUse": [] }),
            }),
        );
        assert!(args.contains(&format!("mcp_servers.{own}.enabled=true")));
        assert_eq!(args.iter().filter(|arg| arg.starts_with("mcp_servers.")).count(), 1);
        assert!(!args.iter().any(|arg| arg.contains("secret")
            || arg.contains("--settings")
            || arg.contains("--session-id")
            || arg.contains("character")));
        // A Claude seat in the same folder still writes .mcp.json and leaves Codex's file alone.
        let before = std::fs::read_to_string(&path).unwrap();
        let sidecar = Sidecar { node: "node".into(), runner: None, entry: script.clone() };
        let claude = register_sidecar(&dir, &room(&sidecar, "claude", "t")).unwrap();
        assert!(claude.is_file());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), before);
        assert!(!before.contains("secret-never-in-argv"));
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn hook_registration_is_idempotent_and_preserves_other_hooks() {
        let dir = scratch();
        let path = dir.join(".codex/hooks.json");
        std::fs::write(&path,r#"{"other":"keep","hooks":{"SessionStart":[{"hooks":[{"type":"command","command":"user-hook"}]}],"Stop":[]}}"#).unwrap();
        register_hook(&dir, Path::new("node"), &dir.join("codex-session.mjs")).unwrap();
        register_hook(&dir, Path::new("node"), &dir.join("codex-session.mjs")).unwrap();
        let doc: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        assert_eq!(doc["hooks"]["SessionStart"].as_array().unwrap().len(), 2);
        assert_eq!(
            doc["hooks"]["SessionStart"][0]["hooks"][0]["command"],
            "user-hook"
        );
        assert!(doc["hooks"]["Stop"].is_array());
        assert_eq!(doc["other"], "keep");
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn hook_registration_replaces_an_earlier_pullcept_handler_only() {
        let dir = scratch();
        let path = dir.join(".codex/hooks.json");
        // A dev build's handler (another Node.js, sidecar/src), a user's hook
        // and one that only mentions the name stay apart.
        std::fs::write(&path, r#"{"hooks":{"SessionStart":[
            {"hooks":[{"type":"command","command":"user-hook"}]},
            {"hooks":[{"type":"command","command":"C:/dev/node.exe \"D:/dev/pullcept/sidecar/src/codex-session.mjs\"","timeout":10}]},
            {"hooks":[{"type":"command","command":"echo codex-session.mjs"}]}
        ]}}"#).unwrap();
        let installed = dir.join("app/sidecar/codex-session.mjs");
        register_hook(&dir, Path::new(r"C:\app\node.exe"), &installed).unwrap();
        register_hook(&dir, Path::new(r"C:\app\node.exe"), &installed).unwrap();
        let doc: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let commands: Vec<&str> = doc["hooks"]["SessionStart"]
            .as_array()
            .unwrap()
            .iter()
            .map(|h| h["hooks"][0]["command"].as_str().unwrap())
            .collect();
        assert_eq!(commands.len(), 3, "{commands:?}");
        assert_eq!(commands[0], "user-hook");
        assert!(commands[1].starts_with("C:/app/node.exe \""), "{commands:?}");
        assert_eq!(commands[2], "echo codex-session.mjs");
        assert!(commands.iter().all(|c| !c.contains("D:/dev")), "{commands:?}");
        std::fs::remove_dir_all(dir).unwrap();
    }
    /// `hooks.json` of `dir` with these SessionStart commands, one per entry.
    fn write_start_hooks(dir: &Path, commands: &[&str]) -> String {
        let starts: Vec<Value> = commands
            .iter()
            .map(|command| json!({"hooks":[{"type":"command","command":command,"timeout":10}]}))
            .collect();
        // Compact, so that any rewrite (pretty) shows.
        let text = json!({"other":"keep","hooks":{"SessionStart":starts,"Stop":[]}}).to_string();
        std::fs::write(dir.join(".codex/hooks.json"), &text).unwrap();
        text
    }
    fn hooks_text(dir: &Path) -> String {
        std::fs::read_to_string(dir.join(".codex/hooks.json")).unwrap()
    }
    /// Registers the current hook over these SessionStart commands and returns
    /// what stands at each place after, `""` for an emptied entry.
    fn register_over(dir: &Path, commands: &[&str]) -> Vec<String> {
        write_start_hooks(dir, commands);
        register_hook(dir, Path::new("C:/app/node.exe"), Path::new("C:/app/codex-session.mjs")).unwrap();
        let doc: Value = serde_json::from_str(&hooks_text(dir)).unwrap();
        assert_eq!(doc["other"], "keep");
        doc["hooks"]["SessionStart"]
            .as_array()
            .unwrap()
            .iter()
            .map(|h| h["hooks"].as_array().unwrap().first().map_or("", |hook| hook["command"].as_str().unwrap()).to_string())
            .collect()
    }
    const CURRENT_HOOK: &str = "C:/app/node.exe \"C:/app/codex-session.mjs\"";
    const DEV_HOOK: &str = "node \"D:/dev/codex-session.mjs\"";
    const MOVED_HOOK: &str = "D:/app/node.exe \"D:/app/codex-session.mjs\"";
    #[test]
    fn codex_launch_r8_a_replaced_session_hook_moves_no_other_hook() {
        let dir = scratch();
        for (before, after) in [
            // One old entry: rewritten where it stands.
            (vec![DEV_HOOK, "a", "b"], vec![CURRENT_HOOK, "a", "b"]),
            (vec!["a", DEV_HOOK], vec!["a", CURRENT_HOOK]),
            // Two: the first is rewritten, the other emptied, or dropped at the end.
            (vec![DEV_HOOK, "a", MOVED_HOOK, "b"], vec![CURRENT_HOOK, "a", "", "b"]),
            (vec!["a", DEV_HOOK, "b", MOVED_HOOK], vec!["a", CURRENT_HOOK, "b"]),
            // The current one beside an old one stays where it is.
            (vec![DEV_HOOK, "a", CURRENT_HOOK, "b"], vec!["", "a", CURRENT_HOOK, "b"]),
            (vec![CURRENT_HOOK, "a", DEV_HOOK], vec![CURRENT_HOOK, "a"]),
            // None: added at the end.
            (vec!["a", "b"], vec!["a", "b", CURRENT_HOOK]),
            (vec![], vec![CURRENT_HOOK]),
        ] {
            assert_eq!(register_over(&dir, &before), after, "{before:?}");
        }
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn codex_launch_r8_a_current_session_hook_alone_leaves_the_file_unwritten() {
        let dir = scratch();
        let text = write_start_hooks(&dir, &["a", CURRENT_HOOK, "b"]);
        register_hook(&dir, Path::new("C:/app/node.exe"), Path::new("C:/app/codex-session.mjs")).unwrap();
        assert_eq!(hooks_text(&dir), text);
        std::fs::remove_dir_all(dir).unwrap();
    }
    /// A folder with a Node.js and a session script, as `hooks.json` spells them.
    fn sidecar_files(dir: &Path) -> (String, String) {
        let spell = |name: &str| {
            std::fs::write(dir.join(name), "").unwrap();
            dir.join(name).to_string_lossy().replace('\\', "/")
        };
        (spell("node.exe"), spell("codex-session.mjs"))
    }
    #[test]
    fn codex_app_server_r11_a_session_hook_with_a_missing_file_is_removed() {
        let dir = scratch();
        let home = dir.join("home");
        let (node, script) = sidecar_files(&dir);
        let gone = dir.join("gone").to_string_lossy().replace('\\', "/");
        for stale in [
            format!("{gone}/node.exe \"{script}\""),
            format!("{node} \"{gone}/codex-session.mjs\""),
            format!("node \"{gone}/codex-session.mjs\""),
        ] {
            write_start_hooks(&dir, &["user-hook", &stale]);
            assert_eq!(remove_stale_session_hook(&dir, &home), Ok(true), "{stale}");
            let doc: Value = serde_json::from_str(&hooks_text(&dir)).unwrap();
            assert_eq!(doc, json!({"other":"keep","hooks":{
                "SessionStart":[{"hooks":[{"type":"command","command":"user-hook","timeout":10}]}],"Stop":[]}}));
        }
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn codex_app_server_r11_hooks_after_a_removed_one_keep_their_place() {
        let dir = scratch();
        let (node, script) = sidecar_files(&dir);
        let live = format!("{node} \"{script}\"");
        let stale = format!("{node} \"{script}.gone/codex-session.mjs\"");
        write_start_hooks(&dir, &[&stale, "user-hook", &live, &stale]);
        assert_eq!(remove_stale_session_hook(&dir, &dir.join("home")), Ok(true));
        let doc: Value = serde_json::from_str(&hooks_text(&dir)).unwrap();
        let starts = doc["hooks"]["SessionStart"].as_array().unwrap();
        assert_eq!(starts.len(), 3, "{starts:?}");
        assert_eq!(starts[0], json!({"hooks":[]}));
        assert_eq!(starts[1]["hooks"][0]["command"], "user-hook");
        assert_eq!(starts[2]["hooks"][0]["command"], live.as_str());
        // The emptied entry is not a registration: the next launch writes nothing.
        let before = hooks_text(&dir);
        assert_eq!(remove_stale_session_hook(&dir, &dir.join("home")), Ok(false));
        assert_eq!(hooks_text(&dir), before);
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn codex_app_server_r11_live_unreadable_and_other_hooks_leave_the_file_unwritten() {
        let dir = scratch();
        let (node, script) = sidecar_files(&dir);
        let gone = dir.join("gone").to_string_lossy().replace('\\', "/");
        let text = write_start_hooks(&dir, &[
            &format!("{node} \"{script}\""),
            &format!("node \"{script}\""),
            // Targets that cannot be read from the command.
            &format!("\"{gone}/node.exe\" \"{gone}/codex-session.mjs\""),
            &format!("{gone}/node.exe --flag \"{gone}/codex-session.mjs\""),
            "%APP%/node.exe \"%APP%/codex-session.mjs\"",
            // Not this hook, though its files are gone too.
            &format!("{gone}/node.exe \"{gone}/other.mjs\""),
            &format!("{gone}/python.exe {gone}/codex-output-style.py"),
        ]);
        assert_eq!(remove_stale_session_hook(&dir, &dir.join("home")), Ok(false));
        assert_eq!(hooks_text(&dir), text);
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn codex_app_server_r11_absent_broken_and_user_wide_files_are_left_as_they_are() {
        let dir = scratch();
        let home = dir.join("home");
        assert_eq!(remove_stale_session_hook(&dir, &home), Ok(false));
        assert!(!dir.join(".codex/hooks.json").exists());
        std::fs::write(dir.join(".codex/hooks.json"), "{broken").unwrap();
        assert!(remove_stale_session_hook(&dir, &home).is_err());
        assert_eq!(hooks_text(&dir), "{broken");
        let gone = dir.join("gone").to_string_lossy().replace('\\', "/");
        let text = write_start_hooks(&dir, &[&format!("{gone}/node.exe \"{gone}/codex-session.mjs\"")]);
        assert_eq!(remove_stale_session_hook(&dir, &dir.join(".codex")), Ok(false));
        assert_eq!(hooks_text(&dir), text);
        std::fs::remove_dir_all(dir.join(".codex")).unwrap();
        assert_eq!(remove_stale_session_hook(&dir, &home), Ok(false));
        assert!(!dir.join(".codex").exists());
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn invalid_foreign_toml_never_returns_source_values_in_diagnostics() {
        let dir = scratch();
        std::fs::write(
            dir.join(".codex/config.toml"),
            "[mcp_servers.foreign.env]\nTOKEN='private-value-do-not-display\n",
        )
        .unwrap();
        let err = prepare_project(&dir).unwrap_err();
        assert!(!err.contains("private-value-do-not-display"));
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn codex_directory_link_cannot_redirect_config_or_hook_outside_the_boundary() {
        let dir = scratch();
        let outside = scratch();
        std::fs::remove_dir(dir.join(".codex")).unwrap();
        let link = dir.join(".codex");
        #[cfg(windows)]
        {
            let result = std::process::Command::new("cmd.exe")
                .args(["/C", "mklink", "/J"])
                .arg(&link)
                .arg(&outside)
                .output()
                .unwrap();
            assert!(
                result.status.success(),
                "fixture directory junction must be created"
            );
        }
        #[cfg(unix)]
        std::os::unix::fs::symlink(&outside, &link).unwrap();
        assert!(prepare_project(&dir).is_err());
        assert!(register_hook(&dir, Path::new("node"), Path::new("script")).is_err());
        assert!(remove_stale_session_hook(&dir, &dir.join("home")).is_err());
        assert!(!outside.join("config.toml").exists());
        assert!(!outside.join("hooks.json").exists());
        #[cfg(windows)]
        std::fs::remove_dir(link).unwrap();
        #[cfg(unix)]
        std::fs::remove_file(link).unwrap();
        std::fs::remove_dir_all(dir).unwrap();
        std::fs::remove_dir_all(outside).unwrap();
    }
    #[test]
    fn native_capture_requires_the_current_root_launch_and_never_rebinds() {
        let original = json!({"session_id":ID,"hook_event_name":"SessionStart","room_id":"topic","account_id":"a","launch_id":"nonce"});
        assert_eq!(
            native_matches(&original, "topic", "a", "nonce", None),
            Some(ID)
        );
        assert_eq!(
            native_matches(&original, "topic", "a", "nonce", Some(ID)),
            Some(ID)
        );
        for (key, bad) in [
            ("room_id", "other"),
            ("account_id", "b"),
            ("launch_id", "old"),
            ("session_id", "../wrong"),
            ("hook_event_name", "SubagentStart"),
        ] {
            let mut wrong = original.clone();
            wrong[key] = json!(bad);
            assert_eq!(native_matches(&wrong, "topic", "a", "nonce", None), None);
        }
        assert!(native_matches(
            &original,
            "topic",
            "a",
            "nonce",
            Some("00000000-0000-0000-0000-000000000000")
        )
        .is_none());
    }
    #[test]
    fn explicit_native_resume_and_missing_transcript() {
        let dir = scratch();
        let history = dir.join("sessions/2026/10/04");
        std::fs::create_dir_all(&history).unwrap();
        assert!(transcript(&dir, ID).is_none());
        let file = history.join(format!("rollout-now-{ID}.jsonl"));
        std::fs::write(&file, "native rollout").unwrap();
        assert_eq!(transcript(&dir, ID), Some(file.clone()));
        assert!(transcript(&dir, "../wrong").is_none());
        let args = resume_launch_args(
            &["resume".into(), SESSION_ID_PLACEHOLDER.into()],
            &["--model".into(), "gpt-6".into()],
            Cli::CodexCli,
        );
        let composed = substitute_session_id(&launch_args(&args, "own", &[]), ID);
        assert_eq!(&composed[..4], &["resume", ID, "--model", "gpt-6"]);
        assert!(!composed.contains(&"--last".into()));
        assert_eq!(composed.last().map(String::as_str), Some(NO_ALT_SCREEN));
        std::fs::remove_file(file).unwrap();
        assert!(transcript(&dir, ID).is_none());
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn a_rollout_gone_on_in_another_file_is_found_there() {
        // The two files of one conversation, as Codex CLI 0.170.0 wrote them
        // (2026-11-23, #598).
        const THREAD: &str = "01a20331-7ef7-7b80-b3f4-06f80fbb4158";
        const OTHER: &str = "01a203fc-cf28-7b61-a4eb-d84ffb1fa481";
        let meta = |id: &str| {
            format!(
                "{{\"timestamp\":\"2026-11-22T16:00:29.481Z\",\"ordinal\":2725,\"type\":\"session_meta\",\"payload\":{{\"session_id\":\"{id}\",\"id\":\"{id}\",\"cwd\":\"D:\\\\w\"}}}}\n"
            )
        };
        let dir = scratch();
        let (day1, day2) = (dir.join("sessions/2026/11/22"), dir.join("sessions/2026/11/23"));
        std::fs::create_dir_all(&day1).unwrap();
        std::fs::create_dir_all(&day2).unwrap();
        let first = day1.join(format!("rollout-2026-11-22T21-18-25-{THREAD}.jsonl"));
        std::fs::write(&first, meta(THREAD)).unwrap();
        assert_eq!(transcript(&dir, THREAD), Some(first.clone()));

        // Not yet a continuation: empty, then its first line cut short.
        let next = day2.join(format!("rollout-2026-11-23T01-00-29-{THREAD}_{OTHER}.jsonl"));
        std::fs::write(&next, "").unwrap();
        assert_eq!(transcript(&dir, THREAD), Some(first.clone()));
        std::fs::write(&next, &meta(THREAD)[..60]).unwrap();
        assert_eq!(transcript(&dir, THREAD), Some(first.clone()));
        // Written out: the later file is the one the conversation goes on in.
        std::fs::write(&next, meta(THREAD)).unwrap();
        assert_eq!(transcript(&dir, THREAD), Some(next.clone()));
        // The other id is not a conversation of its own to this search.
        assert_eq!(transcript(&dir, OTHER), None);

        // A file named as a continuation whose first line names another
        // conversation is not this one's.
        let stranger = day2.join(format!("rollout-2026-11-23T09-00-00-{THREAD}_{ID}.jsonl"));
        std::fs::write(&stranger, meta(ID)).unwrap();
        assert_eq!(transcript(&dir, THREAD), Some(next.clone()));
        std::fs::write(&stranger, "{\"type\":\"response_item\",\"payload\":{}}\n").unwrap();
        assert_eq!(transcript(&dir, THREAD), Some(next.clone()));

        // Names only near the shape are not this conversation's files.
        for name in [
            format!("rollout-2026-11-23T10-00-00-{THREAD}_not-an-id.jsonl"),
            format!("rollout-2026-11-23T10-00-00-{THREAD}_{OTHER}.json"),
            format!("rollout-2026-11-23T10-00-00-x{THREAD}.jsonl"),
        ] {
            std::fs::write(day2.join(name), meta(THREAD)).unwrap();
        }
        assert_eq!(transcript(&dir, THREAD), Some(next));
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn version_floor_and_interactive_options_are_explicit() {
        assert!(supported_version("codex-cli 0.160.0\n"));
        assert!(supported_version("codex-cli 1.0.0"));
        assert!(!supported_version("codex-cli 0.120.0"));
        assert!(!supported_version("unknown"));
        for text in [
            "exec",
            "--last",
            "--session-id",
            "--settings",
            SESSION_ID_PLACEHOLDER,
        ] {
            assert!(reject_options(&[text.into()]).is_err());
        }
        assert!(reject_options(&[
            "--profile".into(),
            "resume".into(),
            "-m".into(),
            "exec".into()
        ])
        .is_ok());
    }
    #[test]
    fn cd_values_resolve_from_initial_cwd_and_preserve_option_values() {
        let dir = scratch();
        let other = dir.join("other");
        std::fs::create_dir(&other).unwrap();
        for args in [
            vec!["-C", "other"],
            vec!["--cd", "other"],
            vec!["--cd=other"],
            vec!["-C=other"],
        ] {
            assert_eq!(
                effective_cwd(
                    &dir,
                    &args.into_iter().map(String::from).collect::<Vec<_>>()
                )
                .unwrap(),
                other
            );
        }
        assert_eq!(
            effective_cwd(&dir, &["--profile".into(), "--cd=ignored".into()]).unwrap(),
            dir
        );
        assert!(effective_cwd(&dir, &["--cd".into()]).is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn profile_discovery_uses_selected_home_and_dotted_name_before_user_overrides() {
        let dir = scratch();
        std::fs::write(
            dir.join("custom.v2.config.toml"),
            "project_root_markers=['.root']\nmodel='preserved-by-native-cli'\n",
        )
        .unwrap();
        let options = vec![
            "--profile=custom.v2".into(),
            "-c".into(),
            "project_root_markers=['.git']".into(),
            "--cd=other".into(),
        ];
        assert_eq!(
            discovery_options(&options, &dir).unwrap(),
            vec![
                "-c",
                "project_root_markers=['.root']",
                "-c",
                "project_root_markers=['.git']",
                "--cd=other"
            ]
        );
        assert!(discovery_options(&["--profile=missing".into()], &dir).is_err());
        assert!(discovery_options(&["--profile=../other".into()], &dir).is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn linked_worktree_maps_only_the_verified_repository_and_relative_directory() {
        let dir = scratch();
        let main = dir.join("main");
        let checkout = dir.join("checkout");
        let gitdir = main.join(".git/worktrees/owned");
        std::fs::create_dir_all(&gitdir).unwrap();
        let nested = checkout.join("nested");
        std::fs::create_dir_all(&nested).unwrap();
        std::fs::write(gitdir.join("commondir"), "../..").unwrap();
        std::fs::write(
            gitdir.join("gitdir"),
            checkout.join(".git").to_string_lossy().as_ref(),
        )
        .unwrap();
        std::fs::write(
            checkout.join(".git"),
            format!("gitdir: {}", gitdir.display()),
        )
        .unwrap();
        assert_eq!(
            native_hook_dir(&nested, &nested).unwrap(),
            std::fs::canonicalize(&main).unwrap().join("nested")
        );
        std::fs::write(
            gitdir.join("gitdir"),
            dir.join("wrong/.git").to_string_lossy().as_ref(),
        )
        .unwrap();
        assert!(native_hook_dir(&nested, &nested).is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn declared_codex_accounts_round_trip_and_generic_accounts_stay_generic() {
        let mut data = json!({"accounts":[{"kind":"codex_cli","command":"custom.exe","args":["--model","gpt-6"]},{"kind":"cli","command":"codex","args":[]}]});
        migrate_account_kinds(&mut data, "ai", |cli| match cli {
            Some(Cli::ClaudeCode) => json!("claude_code"),
            Some(Cli::CodexCli) => json!("codex_cli"),
            None => json!("cli"),
        });
        let read: Value = serde_json::from_str(&serde_json::to_string(&data).unwrap()).unwrap();
        assert_eq!(read["accounts"][0]["kind"], "codex_cli");
        assert_eq!(read["accounts"][0]["command"], "custom.exe");
        assert_eq!(read["accounts"][1]["kind"], "cli");
    }
    #[test]
    fn native_layers_select_only_a_real_ancestor_and_io_errors_are_unknown() {
        let dir = scratch();
        let nested = dir.join("nested");
        std::fs::create_dir_all(&nested).unwrap();
        assert_eq!(
            hook_dir_from_layers(&nested, &[json!({"folder":dir.join(".codex")})]).unwrap(),
            std::fs::canonicalize(&dir).unwrap()
        );
        assert!(hook_dir_from_layers(
            &nested,
            &[json!({"folder":std::env::temp_dir().join("other-project/.codex")})]
        )
        .is_err());
        std::fs::write(dir.join("sessions"), "not a directory").unwrap();
        assert!(
            transcript_checked(&dir, ID).is_err(),
            "an I/O failure is not missing history"
        );
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn every_line_runs_inline_unless_the_person_chose_the_screen_mode() {
        let count = |args: &[String]| args.iter().filter(|a| *a == NO_ALT_SCREEN).count();
        let fresh = launch_args(&["--model".into(), "gpt-6".into()], "own", &[]);
        assert_eq!(count(&fresh), 1);
        assert_eq!(fresh.last().map(String::as_str), Some(NO_ALT_SCREEN));
        let resumed = launch_args(
            &resume_launch_args(&["resume".into(), ID.into()], &[], Cli::CodexCli),
            "own",
            &[],
        );
        assert_eq!(&resumed[..2], &["resume", ID]);
        assert_eq!(count(&resumed), 1);
        let runtime = runtime_args(
            &[],
            "own",
            &[],
            &Sidecar {
                node: "node".into(),
                runner: Some("C:/runner/cli.mjs".into()),
                entry: "C:/repo/sidecar.ts".into(),
            },
        )
        .unwrap();
        assert_eq!(count(&runtime), 1);
        let own = launch_args(&[NO_ALT_SCREEN.into()], "own", &[]);
        assert_eq!(count(&own), 1);
        for chosen in [
            vec!["-c".to_string(), "tui.alternate_screen=always".into()],
            vec!["--config".into(), "tui.alternate_screen=\"never\"".into()],
            vec!["-c=tui.alternate_screen=auto".into()],
            vec!["--config=tui.alternate_screen=never".into()],
        ] {
            assert_eq!(count(&launch_args(&chosen, "own", &[])), 0, "{chosen:?}");
            // A form the launch refuses (`-c=`) never reaches the line at all.
            if let Ok(normalized) = transport_options(&chosen) {
                assert_eq!(count(&launch_args(&normalized, "own", &[])), 0, "{chosen:?}");
            }
        }
        let other = launch_args(&["-c".into(), "tui.theme=dark".into()], "own", &[]);
        assert_eq!(count(&other), 1);
        assert!(reject_options(&[NO_ALT_SCREEN.into()]).is_ok());
    }
    #[test]
    fn runtime_table_replaces_stale_env_and_carries_only_current_launch_names() {
        let args = runtime_args(
            &[],
            "own",
            &[],
            &Sidecar {
                node: "node".into(),
                runner: Some("C:/runner path/cli.mjs".into()),
                entry: "C:/repo/sidecar.ts".into(),
            },
        )
        .unwrap();
        let definition = args.last().unwrap();
        let parsed: DocumentMut = definition.parse().unwrap();
        let own = &parsed["mcp_servers"]["own"];
        assert!(own.get("env").is_none());
        assert_eq!(own["command"].as_str(), Some("node"));
        assert_eq!(
            own["tools"]["say_to_room"]["approval_mode"].as_str(),
            Some("approve")
        );
        assert_eq!(
            own["tools"]["read_room_history"]["approval_mode"].as_str(),
            Some("approve")
        );
        // #729: the topic list is a read like the pull.
        assert_eq!(
            own["tools"]["list_room_topics"]["approval_mode"].as_str(),
            Some("approve")
        );
        // #785: so is the search.
        assert_eq!(own["tools"]["search_room_history"]["approval_mode"].as_str(), Some("approve"));
        assert_eq!(
            own["tools"]["my_usage"]["approval_mode"].as_str(),
            Some("approve")
        );
        assert_eq!(own["tools"]["status"]["approval_mode"].as_str(), Some("approve"));
        // #620: reading and restarting the app's own MCP servers are room tools like the rest.
        assert_eq!(own["tools"]["mcp_server_status"]["approval_mode"].as_str(), Some("approve"));
        assert_eq!(own["tools"]["restart_mcp_server"]["approval_mode"].as_str(), Some("approve"));
        assert!(own["env_vars"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v.as_str() == Some(ROOM_TOKEN_ENV)));
        assert!(!definition.contains("secret-never-in-argv"));
    }

    #[test]
    fn an_installed_app_runs_the_room_server_on_its_own_node_with_no_runner() {
        // #699: the Node.js the installer ships, then the bundled entry alone.
        let sidecar = Sidecar {
            node: r"C:\Users\u\AppData\Local\pullcept\node.exe".into(),
            runner: None,
            entry: r"C:\Users\u\AppData\Local\pullcept\sidecar\index.mjs".into(),
        };
        let args = runtime_args(&[], "own", &[], &sidecar).unwrap();
        let parsed: DocumentMut = args.last().unwrap().parse().unwrap();
        let own = &parsed["mcp_servers"]["own"];
        assert_eq!(own["command"].as_str(), Some("C:/Users/u/AppData/Local/pullcept/node.exe"));
        let carried: Vec<&str> = own["args"].as_array().unwrap().iter().filter_map(|v| v.as_str()).collect();
        assert_eq!(carried, ["C:/Users/u/AppData/Local/pullcept/sidecar/index.mjs"]);
        // A Node.js under a directory `cmd.exe` acts on is refused like the entry.
        let unsafe_node = Sidecar { node: r"C:\Program Files (x86)\p\node.exe".into(), ..sidecar };
        assert!(runtime_args(&[], "own", &[], &unsafe_node).is_err());
    }
    #[test]
    fn no_codex_launch_or_hook_carries_a_verbatim_prefix() {
        // The installed layout as Tauri hands it over (#699).
        let sidecar = Sidecar {
            node: r"\\?\C:\Users\u\AppData\Local\pullcept\node.exe".into(),
            runner: None,
            entry: r"\\?\C:\Users\u\AppData\Local\pullcept\sidecar\index.mjs".into(),
        };
        let args = runtime_args(&[], "own", &[], &sidecar).unwrap();
        assert!(args.iter().all(|arg| !arg.contains('?')), "{args:?}");
        let parsed: DocumentMut = args.last().unwrap().parse().unwrap();
        let own = &parsed["mcp_servers"]["own"];
        assert_eq!(own["command"].as_str(), Some("C:/Users/u/AppData/Local/pullcept/node.exe"));
        let dir = scratch();
        let script = PathBuf::from(format!(r"\\?\{}", dir.join("codex-session.mjs").display()));
        register_hook(&dir, &sidecar.node, &script).unwrap();
        let hooks = std::fs::read_to_string(dir.join(".codex/hooks.json")).unwrap();
        assert!(!hooks.contains('?'), "{hooks}");
        assert!(hooks.contains("C:/Users/u/AppData/Local/pullcept/node.exe"), "{hooks}");
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn the_session_hook_runs_on_the_node_it_is_given_as_a_line_word() {
        let dir = scratch();
        let script = dir.join("codex-session.mjs");
        register_hook(&dir, Path::new(r"C:\PROGRA~1\pullcept\node.exe"), &script).unwrap();
        let doc: Value = serde_json::from_str(&std::fs::read_to_string(dir.join(".codex/hooks.json")).unwrap()).unwrap();
        let command = doc["hooks"]["SessionStart"][0]["hooks"][0]["command"].as_str().unwrap().to_string();
        assert!(command.starts_with("C:/PROGRA~1/pullcept/node.exe \""), "{command}");
        // Unquoted, the program path cannot hold a space: no quoting is read
        // alike by every shell a hook may go through.
        assert!(register_hook(&dir, Path::new(r"C:\Program Files\pullcept\node.exe"), &script).is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_session_hook_whose_node_has_no_line_word_is_skipped_and_writes_nothing() {
        let dir = scratch();
        let script = dir.join("codex-session.mjs");
        // No 8.3 name to fall back on (#701): the seat launches without the
        // hook rather than being refused.
        for node in [r"C:\Program Files\pullcept\node.exe", r"C:\ユーザー\pullcept\node.exe"] {
            assert_eq!(register_session_hook(&dir, Path::new(node), &script), Ok(false), "{node}");
            assert!(!dir.join(".codex/hooks.json").exists(), "{node}");
        }
        assert_eq!(register_session_hook(&dir, Path::new(r"C:\PROGRA~1\pullcept\node.exe"), &script), Ok(true));
        let doc: Value = serde_json::from_str(&std::fs::read_to_string(dir.join(".codex/hooks.json")).unwrap()).unwrap();
        let command = doc["hooks"]["SessionStart"][0]["hooks"][0]["command"].as_str().unwrap();
        assert!(command.starts_with("C:/PROGRA~1/pullcept/node.exe \""), "{command}");
        // Refusals other than the Node.js word still stop the launch.
        assert!(register_session_hook(&dir, Path::new(r"C:\PROGRA~1\pullcept\node.exe"), Path::new("a&b/codex-session.mjs")).is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_skipped_session_hook_names_its_node_without_the_verbatim_prefix_and_logs_one_line() {
        // #731: the reason the launch's notice carries in place of 登録済み,
        // and the same reason in the app's log.
        let reason = session_hook_skip_reason(Path::new(r"\\?\D:\8dot3テスト 用\pullcept\node.exe"));
        assert!(reason.starts_with(r"Node.js のパス（D:\8dot3テスト 用\pullcept\node.exe）"), "{reason}");
        assert!(!reason.contains(r"\\?\"), "{reason}");
        assert!(reason.contains("会話 id は記録されず"), "{reason}");
        assert!(!reason.ends_with('。'), "the notice closes the bracket it sits in");
        let line = session_hook_log_line("topic-1", "luna", "2026-12-12T19:11:00+09:00", &reason);
        assert_eq!(
            line,
            format!("[codex-session-hook] skipped room=topic-1 account=luna at=2026-12-12T19:11:00+09:00 {reason}")
        );
        assert!(!line.contains('\n'));
        assert_eq!(SESSION_HOOK_LOG_FILE, "codex-session-hook.log");
    }
}
