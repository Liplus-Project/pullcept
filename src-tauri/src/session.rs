//! Putting one CLI session into the room.
//!
//! The conditions the round trip does not survive without — registration by
//! name in `.mcp.json`, and the launch flag carried alone — live in the
//! `mcp-config` crate, which holds no tauri so that they can be tested. What
//! stays here is the part that needs the app: the room's port and token, the
//! working directory, and the PTY the session is held open on.
//!
//! The session must be interactive: `--print` never receives a push.

use crate::config::{Account, AccountKind};
use crate::pty::{self, PtyState};
use crate::room::RoomState;
use crate::room_log::{self, TopicRef};
use mcp_config::{
    carried_launch_options, console_safe, declared_character, declares_session_id,
    declares_settings, other_room_servers, register_sidecar, reject_incompatible_flags,
    resume_launch_args, runtime_launch_args, server_name_for, session_id_launch_args,
    split_launch_options, substitute_session_id, Cli, RoomRegistration, SeatReport, Sidecar,
    LAUNCHED_AS_ENV, ROOM_ID_ENV, ROOM_TOKEN_ENV,
};
use parking_lot::Mutex;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tauri::{AppHandle, Manager};

#[cfg(all(test, windows))]
#[path = "session_codex_requirements_tests.rs"]
mod requirements_tests;

/// Where the app's resources are, as Tauri resolves them, set once at setup.
/// Unset (a test, or before setup), the executable's own directory stands in:
/// that is where an installer puts them on Windows.
static RESOURCE_DIR: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

/// Record the app's resource directory for `resolve_sidecar` (#699).
///
/// Tauri hands it over through `canonicalize`, which on Windows writes the
/// verbatim prefix (`\\?\C:\…`); it is kept in its plain form
/// (`mcp_config::plain_path`), the one every process the app starts can use.
pub(crate) fn set_resource_dir(dir: PathBuf) {
    let _ = RESOURCE_DIR.set(mcp_config::plain_path(&dir));
}

/// The Node.js executable's file name.
const NODE_EXE: &str = if cfg!(windows) { "node.exe" } else { "node" };

/// The sidecar, and the Node.js and runner that run it (`Sidecar`).
///
/// Every path is absolute but a development tree's `node`. The CLI spawns the
/// sidecar from the user's own project directory, so a path resolved by name
/// there resolves against their tree, not ours (#22).
///
/// Three layouts, tried in this order (#699):
///
/// 1. `PULLCEPT_SIDECAR_ENTRY` and `PULLCEPT_SIDECAR_RUNNER` together: a
///    layout nothing below predicts. One of them alone fills its half of the
///    development walk, as before.
/// 2. An installed app: `node.exe` beside the executable (Tauri's
///    `bundle.externalBin`) and the bundled `sidecar/index.mjs` in the
///    resources (`scripts/build-sidecar.mjs`). Its own Node.js, so a PC with
///    none on PATH runs seats, and no runner: the sidecar is plain JavaScript.
/// 3. A development tree: the walk up from the working directory for
///    `sidecar/src/index.ts` beside `node_modules/tsx`, run by `node` from
///    PATH. `tauri dev` copies neither file of layout 2 (the installer's
///    config is `tauri.bundle.conf.json`), so a tree always takes this one.
///
/// `PULLCEPT_SIDECAR_NODE` names the Node.js in any layout.
///
/// Every path comes back in its plain form (`Sidecar::plain`): each one is
/// handed to another process, and none of them can start from a verbatim path
/// (#699).
pub(crate) fn resolve_sidecar() -> Result<Sidecar, String> {
    find_sidecar().map(Sidecar::plain)
}

fn find_sidecar() -> Result<Sidecar, String> {
    fn from_env(key: &str) -> Result<Option<PathBuf>, String> {
        match std::env::var(key) {
            Err(_) => Ok(None),
            Ok(value) => {
                let path = PathBuf::from(&value);
                if path.is_file() {
                    Ok(Some(path))
                } else {
                    Err(format!("{key} points at a missing file: {value}"))
                }
            }
        }
    }

    let node_override = from_env("PULLCEPT_SIDECAR_NODE")?;
    let entry_override = from_env("PULLCEPT_SIDECAR_ENTRY")?;
    let runner_override = from_env("PULLCEPT_SIDECAR_RUNNER")?;
    let path_node = || node_override.clone().unwrap_or_else(|| PathBuf::from("node"));
    if let (Some(entry), Some(runner)) = (&entry_override, &runner_override) {
        return Ok(Sidecar {
            node: path_node(),
            runner: Some(runner.clone()),
            entry: entry.clone(),
        });
    }

    if let Some(exe_dir) = std::env::current_exe().ok().and_then(|exe| exe.parent().map(Path::to_path_buf)) {
        let node = exe_dir.join(NODE_EXE);
        let resources = RESOURCE_DIR.get().cloned().unwrap_or_else(|| exe_dir.clone());
        let entry = resources.join("sidecar").join("index.mjs");
        if node.is_file() && entry.is_file() {
            return Ok(Sidecar {
                node: node_override.clone().unwrap_or(node),
                runner: None,
                entry,
            });
        }
    }

    let mut dir = std::env::current_dir()
        .map_err(|e| format!("Failed to resolve the working directory: {e}"))?;
    for _ in 0..4 {
        let entry = dir.join("sidecar").join("src").join("index.ts");
        let runner = dir
            .join("node_modules")
            .join("tsx")
            .join("dist")
            .join("cli.mjs");
        if entry.is_file() && runner.is_file() {
            return Ok(Sidecar {
                node: path_node(),
                runner: Some(runner_override.unwrap_or(runner)),
                entry: entry_override.unwrap_or(entry),
            });
        }
        if !dir.pop() {
            break;
        }
    }
    Err(
        "サイドカーが見つかりません。Pullcept を入れ直してください。\
         開発用のフォルダーから動かしている場合は npm install を実行するか、\
         PULLCEPT_SIDECAR_ENTRY と PULLCEPT_SIDECAR_RUNNER を設定してください。"
            .to_string(),
    )
}

/// `path` as a word a shell on the launch line reads as written
/// (`mcp_config::line_word`), or `None` (#699).
///
/// Its long form when that passes; otherwise its Windows 8.3 short form
/// (`C:/PROGRA~1/…`), which carries no space and no name outside ASCII. The
/// short form exists only where the volume keeps 8.3 names; where it does not,
/// `None`, and the caller leaves off what needed the word. A name without a
/// directory (`node` in a development tree) is passed as it is.
pub(crate) fn line_path(path: &Path) -> Option<PathBuf> {
    let path = mcp_config::plain_path(path);
    if mcp_config::line_word(&path).is_some() {
        return Some(path);
    }
    short_path(&path).map(|short| mcp_config::plain_path(&short)).filter(|short| mcp_config::line_word(short).is_some())
}

#[cfg(windows)]
fn short_path(path: &Path) -> Option<PathBuf> {
    use std::ffi::OsString;
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    let mut buffer = vec![0u16; 1024];
    // SAFETY: `wide` is NUL-terminated and `buffer` is as long as we say.
    let len = unsafe {
        winapi::um::fileapi::GetShortPathNameW(wide.as_ptr(), buffer.as_mut_ptr(), buffer.len() as u32)
    } as usize;
    (len > 0 && len < buffer.len()).then(|| PathBuf::from(OsString::from_wide(&buffer[..len])))
}

#[cfg(not(windows))]
fn short_path(_: &Path) -> Option<PathBuf> {
    None
}

fn ensure_codex_version(command: &str, env: &[(String, String)], cwd: &Path) -> Result<(), String> {
    use std::process::{Command, Stdio};
    let mut cmd = if cfg!(windows) && !command.to_ascii_lowercase().ends_with(".exe") {
        let mut cmd = Command::new("cmd.exe");
        cmd.args(["/C", command]);
        cmd
    } else {
        Command::new(command)
    };
    cmd.arg("--version")
        .current_dir(cwd)
        .envs(env.iter().cloned())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Codex の版を確認できません: {e}"))?;
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while child.try_wait().map_err(|e| e.to_string())?.is_none() {
        if std::time::Instant::now() >= deadline {
            #[cfg(windows)] {
                use std::os::windows::process::CommandExt;
                let _=Command::new("taskkill").args(["/PID",&child.id().to_string(),"/T","/F"])
                    .creation_flags(0x08000000).stdout(Stdio::null()).stderr(Stdio::null()).status();
            }
            let _ = child.kill();
            let _ = child.wait();
            return Err("Codex の版確認がタイムアウトしました。".into());
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    let result = child.wait_with_output().map_err(|e| e.to_string())?;
    if !result.status.success()
        || !mcp_config::codex::supported_version(&String::from_utf8_lossy(&result.stdout))
    {
        return Err("Codex CLI 0.160.0 以上が必要です。診断端末で codex --version を確認してください。Pullcept は CLI のインストールや認証を変更しません。".into());
    }
    Ok(())
}

#[derive(serde::Serialize)]
pub struct LaunchPreview {
    args: Vec<String>,
    character_mode: Option<String>,
    character_name: Option<String>,
    /// The seat server's line, for an account launched through its own
    /// app-server (#299); `args` is then the terminal's line.
    server_args: Option<Vec<String>>,
    /// The room's text an app-server seat is handed after its character in
    /// `developerInstructions` (#301). A Claude seat's is on `args`.
    room_prompt: Option<String>,
}

struct CodexCharacterLaunch {
    preview: LaunchPreview,
    output_style: Option<String>,
}

fn codex_character_args(
    app: &AppHandle,
    command: &str,
    options: &[String],
    cwd: &Path,
    env: &[(String, String)],
    sidecar: &Sidecar,
    character: Option<&str>,
    enabled: Option<bool>,
    mut composed: Vec<String>,
) -> Result<CodexCharacterLaunch, String> {
    if !console_safe(command) || command.contains('%') {
        return Err("Codex のコマンドを Windows の起動の行へ安全に運べません。起動を止めました。".into());
    }
    let selected = character.map(str::trim).filter(|name| !name.is_empty());
    let options = mcp_config::codex::transport_options(options)?;
    let style = codex_style(app, command, &options, cwd, env, sidecar, selected, false, enabled)?;
    let effective = mcp_config::codex::effective_cwd(cwd, &options)?;
    let home = mcp_config::codex::style_setup::codex_home(cwd, env)?;
    if enabled != Some(false) && (enabled == Some(true) || selected.is_some()) {
        composed = mcp_config::codex::style_setup::scoped_options(&composed, &effective, &home)?;
    }
    let mode = style["mode"].as_str().filter(|mode| ["file", "disabled"].contains(mode))
        .ok_or("Codex の output style 応答が不正です。")?.to_string();
    let name = style["name"].as_str().map(str::to_string);
    if enabled == Some(false) {
        let keys: Vec<String> = style["hook_keys"].as_array().into_iter().flatten()
            .filter_map(|v| v.as_str().map(str::to_string)).collect();
        if let Some(off) = mcp_config::codex::app_server::hook_override(&keys)? {
            composed.extend(["-c".into(), off]);
        }
    }
    mcp_config::codex::check_command_length(command, &composed)?;
    Ok(CodexCharacterLaunch {
        preview: LaunchPreview { args: composed, character_mode: Some(mode.clone()), character_name: name, server_args: None, room_prompt: None },
        output_style: (mode == "file").then(|| selected.map(str::to_string)).flatten(),
    })
}

/// The project's output style, as `codex-style.mjs` resolves it through the
/// installed Li+ loader. `body` also asks for the text the loader's hook would
/// deliver and the keys of that hook (#299).
fn codex_style(
    app: &AppHandle,
    command: &str,
    options: &[String],
    cwd: &Path,
    env: &[(String, String)],
    sidecar: &Sidecar,
    selected: Option<&str>,
    body: bool,
    enabled: Option<bool>,
) -> Result<serde_json::Value, String> {
    let home = env.iter().find(|(key, _)| key.eq_ignore_ascii_case("CODEX_HOME"))
        .map(|(_, value)| PathBuf::from(value))
        .or_else(|| std::env::var_os("CODEX_HOME").map(PathBuf::from))
        .or_else(|| std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(|home| PathBuf::from(home).join(".codex")))
        .ok_or("Codex home が見つかりません。")?;
    let home = if home.is_absolute() { home } else { cwd.join(home) };
    let effective = mcp_config::codex::effective_cwd(cwd, options)?;
    let options = if enabled != Some(false) && (enabled == Some(true) || selected.is_some()) {
        mcp_config::codex::style_setup::scoped_options(options, &effective, &home)?
    } else { options.to_vec() };
    let mut discovery = mcp_config::codex::discovery_options(&options, &home)?;
    discovery.extend(["-c".into(), "features.codex_hooks=true".into()]);
    let mut resolver = std::process::Command::new(&sidecar.node);
    resolver.arg(sidecar.beside("codex-style.mjs"))
        .arg(command).arg(cwd).arg(serde_json::to_string(&discovery).unwrap())
        .arg(effective).arg(selected.unwrap_or("")).arg(if body { "body" } else { "" }).arg(match enabled { Some(true) => "on", Some(false) => "off", None => "" })
        .envs(env.iter().cloned()).env_remove(mcp_config::codex::OUTPUT_STYLE_ENV)
        .env("CODEX_HOME", &home).current_dir(cwd)
        .stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    #[cfg(windows)] {
        use std::os::windows::process::CommandExt;
        resolver.creation_flags(0x08000000);
    }
    let output = resolver.output().map_err(|_| "Codex の output style 確認を起動できません。node と Python 3.11 以上を確認してください。")?;
    mcp_config::codex::style_diagnostic::decode(output.status.success(), &output.stdout,
        || room_log::open_probe(app, "codex-style-probe.log"))
}

/// The effective developer instructions (`codex-character.mjs`), model-free:
/// `None` when the CLI runs with none. A failure appends its fixed stage code
/// and elapsed time to `logs/codex-instructions-probe.log` (#622).
fn codex_effective_instructions(
    app: &AppHandle,
    command: &str,
    options: &[String],
    cwd: &Path,
    env: &[(String, String)],
    sidecar: &Sidecar,
) -> Result<Option<String>, String> {
    let mut child = std::process::Command::new(&sidecar.node);
    child.arg(sidecar.beside("codex-character.mjs"))
        .arg(command).arg(cwd).arg(serde_json::to_string(options).unwrap())
        .envs(env.iter().cloned()).env_remove(mcp_config::codex::OUTPUT_STYLE_ENV).current_dir(cwd)
        .stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        child.creation_flags(0x08000000);
    }
    let output = child.output().map_err(|_| "Codex のキャラ探索を起動できません。node と CLI コマンドを確認してください。")?;
    let data: serde_json::Value = serde_json::from_slice(&output.stdout)
        .map_err(|_| "Codex のキャラ探索に失敗しました。CLI の設定を診断端末で確認してください。")?;
    if !output.status.success() || data.get("error").is_some() {
        mcp_config::codex::instructions_diagnostic::record(&data, std::time::SystemTime::now(),
            || room_log::open_probe(app, mcp_config::codex::instructions_diagnostic::LOG_FILE));
        return Err("Codex の有効指示を確認できません。診断端末で CLI の設定・profile・信頼を確認してください。".into());
    }
    match data.get("instructions") {
        Some(serde_json::Value::String(text)) => Ok(Some(text.clone())),
        Some(serde_json::Value::Null) => Ok(None),
        _ => Err("Codex のキャラ探索に失敗しました。CLI の設定を診断端末で確認してください。".into()),
    }
}

/// How an app-server seat's character is delivered (#299): the text handed
/// to the thread as `developerInstructions`, and the Li+ output style hook
/// turned off on the seat's server so the text is not delivered twice.
///
/// In file mode `instructions` is the effective common instructions, the
/// character, then the room's text (#303, `app_server::seat_instructions`).
/// The character part is the loader's
/// bytes as checked against its length and sha256 (`codex-style.mjs`); the
/// room's text is appended after that check, never folded into it.
struct CodexDelivery {
    mode: String,
    name: Option<String>,
    instructions: Option<String>,
    hook_keys: Vec<String>,
    room_prompt: Option<String>,
}

fn codex_delivery(
    app: &AppHandle,
    command: &str,
    options: &[String],
    cwd: &Path,
    env: &[(String, String)],
    sidecar: &Sidecar,
    character: Option<&str>,
    server_name: &str,
    enabled: Option<bool>,
) -> Result<CodexDelivery, String> {
    if !console_safe(command) || command.contains('%') {
        return Err("Codex のコマンドを Windows の起動の行へ安全に運べません。起動を止めました。".into());
    }
    let selected = character.map(str::trim).filter(|name| !name.is_empty());
    let options = mcp_config::codex::transport_options(options)?;
    let style = codex_style(app, command, &options, cwd, env, sidecar, selected, true, enabled)?;
    let mode = style["mode"].as_str().filter(|mode| ["file", "disabled"].contains(mode))
        .ok_or("Codex の output style 応答が不正です。")?.to_string();
    let name = style["name"].as_str().map(str::to_string);
    let mut hook_keys = Vec::new();
    for key in style["hook_keys"].as_array().into_iter().flatten() {
        hook_keys.push(key.as_str().ok_or("Codex の hook 名が不正です。")?.to_string());
    }
    let instructions = match mode.as_str() {
        "file" => Some(style["body"].as_str().filter(|body| !body.trim().is_empty())
            .ok_or("Codex のキャラ本文を読めません。起動を止めました。")?.to_string()),
        _ => None,
    };
    let room_prompt = mcp_config::Cli::CodexCli.room_system_prompt(server_name);
    let instructions = mcp_config::codex::app_server::seat_instructions(
        &mode, instructions.as_deref(), room_prompt.as_deref(),
        || codex_effective_instructions(app, command, &options, cwd, env, sidecar),
    )?;
    Ok(CodexDelivery { mode, name, instructions, hook_keys, room_prompt })
}

fn codex_hook_dir(
    app: &AppHandle,
    command: &str,
    options: &[String],
    cwd: &Path,
    env: &[(String, String)],
    sidecar: &Sidecar,
    verify_hook: bool,
) -> Result<PathBuf, String> {
    let script = sidecar.beside("codex-project.mjs");
    let home = env
        .iter()
        .find(|(key, _)| key.eq_ignore_ascii_case("CODEX_HOME"))
        .map(|(_, value)| PathBuf::from(value))
        .or_else(|| std::env::var_os("CODEX_HOME").map(PathBuf::from))
        .or_else(|| app.path().home_dir().ok().map(|home| home.join(".codex")))
        .ok_or("Codex home が見つかりません。")?;
    let home=if home.is_absolute() {home} else {cwd.join(home)};
    let options = mcp_config::codex::transport_options(options)?;
    let mut discovery = mcp_config::codex::discovery_options(&options, &home)?;
    discovery.extend(["-c".into(), "features.codex_hooks=true".into()]);
    let mut child = std::process::Command::new(&sidecar.node);
    child
        .arg(script)
        .arg(command)
        .arg(cwd)
        .arg(serde_json::to_string(&discovery).unwrap())
        .envs(env.iter().cloned())
        .env("CODEX_HOME",&home)
        .current_dir(cwd)
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        child.creation_flags(0x08000000);
    }
    let output = child.output().map_err(|_| {
        "Codex の project discovery を起動できません。node と CLI コマンドを確認してください。"
            .to_string()
    })?;
    let data: serde_json::Value = serde_json::from_slice(&output.stdout).map_err(|_| {
        "Codex の project discovery が失敗しました。診断端末で CLI の設定を確認してください。"
            .to_string()
    })?;
    if let Some(error) = data.get("error").and_then(serde_json::Value::as_str) {
        return Err(error.to_string());
    }
    let folders = data
        .get("projects")
        .and_then(serde_json::Value::as_array)
        .ok_or("Codex config/read returned no project layers")?;
    let effective = mcp_config::codex::effective_cwd(cwd, &options)?;
    let config_dir = mcp_config::codex::hook_dir_from_layers(&effective, folders)?;
    let dir = mcp_config::codex::native_hook_dir(&effective, &config_dir)?;
    let hook = dir.join(".codex/hooks.json");
    if verify_hook
        && folders
            .iter()
            .find(|v| {
                v.get("folder")
                    .and_then(serde_json::Value::as_str)
                    .and_then(|path| std::fs::canonicalize(path).ok())
                    == std::fs::canonicalize(config_dir.join(".codex")).ok()
            })
            .is_some_and(|v| v["disabled"].is_null())
    {
        let expected =
            std::fs::canonicalize(hook).map_err(|_| "Codex hook を登録できませんでした。")?;
        let found = data["hooks"].as_array().is_some_and(|hooks| {
            hooks.iter().any(|h| {
                h["path"]
                    .as_str()
                    .and_then(|path| std::fs::canonicalize(path).ok())
                    == Some(expected.clone())
            })
        });
        if !found {
            return Err("Codex の hooks/list が専用 SessionStart hook を列挙しませんでした。診断端末で project trust と hook の設定を確認してください。".into());
        }
    }
    Ok(dir)
}

/// The status-line script, which ships beside the sidecar entry point (#155).
///
/// Derived from the one walk above rather than looked for by a second one, and
/// with no override of its own: an override that pointed the sidecar somewhere
/// else and left this behind would be two halves of one distribution in two
/// places.
///
/// `None` when the file is not there. A launch is not refused for it — the
/// statusLine simply does not go on the line, and the panel's five values read
/// `—` for that seat.
fn status_script(entry: &Path) -> Option<PathBuf> {
    let script = entry.parent()?.join("status.mjs");
    script.is_file().then_some(script)
}

/// The app's own webhook receiver, which ships beside the sidecar entry point
/// the same way the status-line script does (#169).
///
/// From the same walk, for the same reason `status_script` gives: one
/// distribution, found once. The error names what was not found, and the app
/// says it and carries on without webhooks.
///
/// Returned with the Node.js the sidecar runs on, which runs the bridge too
/// (#699): the installed app's own, so a PC without Node.js still receives.
pub fn webhook_bridge() -> Result<(PathBuf, PathBuf), String> {
    let sidecar = resolve_sidecar()?;
    let script = sidecar.beside("webhook-bridge.mjs");
    if !script.is_file() {
        return Err(format!("webhook-bridge.mjs is not beside {}", sidecar.entry.display()));
    }
    Ok((sidecar.node, script))
}

/// This seat's status-line command and the activity probe's hooks (#325),
/// given the sidecar entry it ships beside.
///
/// Two ways to have nothing: the script is not where the distribution puts it,
/// or its own path holds a character a shell on the way acts on
/// (`mcp_config::line_safe_word`). Both are the same answer here, because both
/// leave the same rows reading `—` — and the probe's hooks ride only where the
/// status line does (`SeatReport`).
///
/// A third, since the app ships its own Node.js (#699): its path, or the
/// script's, holds a space or a name outside ASCII and the volume keeps no 8.3
/// name for it (`line_path`).
fn status_command_beside(
    sidecar: &Sidecar,
    port: u16,
    topic_id: &str,
    account_id: &str,
) -> Option<SeatReport> {
    let script = line_path(&status_script(&sidecar.entry)?)?;
    let node = line_path(&sidecar.node)?;
    SeatReport::for_seat(&node, &script, port, topic_id, account_id)
}

/// The same command for a caller that is not holding a resolved sidecar — the
/// preview, which answers for a launch that has not happened.
///
/// A third way to have nothing joins the two above: a room with no port to
/// address, and a tree the sidecar cannot be found in at all. The launch
/// resolves the sidecar for itself and passes it in, so the line it spawns and
/// the line the form shows cannot come from two different walks.
fn status_command(port: Option<u16>, topic_id: &str, account_id: &str) -> Option<SeatReport> {
    let sidecar = resolve_sidecar().ok()?;
    status_command_beside(&sidecar, port?, topic_id, account_id)
}

/// Which seat each account is holding, in which room.
///
/// **One account, one seat per room.** An account is who someone is, and the
/// same someone cannot be in one room twice: two connections under one account
/// would put one identity in the roster twice, and a post addressed to that
/// name would have two places to land.
///
/// **The rule is scoped to the room, not to the account, and rooms are plural
/// now (#141).** A room is a topic, and the key here is the pair — the topic a
/// launch goes into, and the account launched. One account holding a seat in
/// each of two topics is the intended shape and not a violation: a session left
/// running in the topic the screen moved away from, and the same account
/// started again in the topic the screen moved to (decisions 2 and 3). What is
/// still refused is the same account twice in the same topic.
///
/// That scope was written down here while there was one room, precisely so a
/// rule remembered as "an account runs once" would not outlive its reason and
/// block this case. It did not: the key gained its room and the refusal kept
/// its meaning.
#[derive(Clone)]
pub struct RoomSeats {
    pub lifecycle: Arc<Mutex<()>>,
    seats: Arc<Mutex<BTreeMap<SeatKey, Seat>>>,
}

/// Which seat: the topic it is in, then the account holding it.
///
/// Topic first, so every seat of one topic sits together in the map — which is
/// the order a topic delete reads them in (`running_in_topic`).
type SeatKey = (String, String);

fn seat_key(topic_id: &str, account_id: &str) -> SeatKey {
    (topic_id.to_string(), account_id.to_string())
}

/// One account's seat, from the launch being decided to the session ending.
enum Seat {
    /// A launch is in flight: the registration is being written, or the CLI is
    /// being spawned. Held so that two launches racing for one account cannot
    /// both find the seat empty — the loser is refused before a second process
    /// exists, rather than after.
    Starting { generation: String, requires_admission: bool, sidecar: Option<StartingSidecar> },
    /// A session is running. The PTY id is what says so, and asking the PTY is
    /// the only liveness question anyone asks here.
    Running(RunningSession),
}

struct StartingSidecar {
    launch_id: String,
    child: Arc<Mutex<std::process::Child>>,
    sidecar: mcp_config::codex::admission::Admission,
}

impl StartingSidecar {
    fn is_live(&self) -> bool { matches!(self.child.lock().try_wait(), Ok(None)) }
}

/// What is running under a held seat.
///
/// The screen holds these same facts while it is up, in the terminal it opened
/// for the session, and loses every one of them when the webview reloads. This
/// does not: it lives in the app, which a reload does not touch.
///
/// The pty id is the load-bearing one. It is made at spawn and handed out once,
/// so a screen that has forgotten it has no way back to the session at all —
/// the account cannot be started (this seat refuses it) and cannot be ended
/// (there is no id to kill). Keeping it here is what lets the screen ask (#84).
///
/// The other three are what the session panel says about a session. They are
/// kept beside the id rather than read off the account, because the account is
/// editable while its session runs: its command and directory are what a launch
/// would use now, not what this one used.
#[derive(Clone, serde::Serialize)]
pub struct RunningSession {
    #[serde(skip)]
    generation: String,
    #[serde(skip)]
    launch_id: Option<String>,
    #[serde(skip)]
    sidecar: mcp_config::codex::admission::Admission,
    #[serde(skip)]
    native_id: Option<String>,
    pub pty_id: String,
    /// When the PTY was spawned, RFC 3339. The stamp `StartedSession` carries.
    pub started_at: String,
    /// The command this session was launched from.
    pub command: String,
    /// The working directory it was launched in.
    pub cwd: String,
    /// The topic this session was started into, which is the room it is in.
    ///
    /// Which topic a session belongs to is a fact about the launch, not about
    /// the account and not about the screen now: the screen moves between
    /// topics while a session keeps running in its own (#141, decision 2).
    /// Half of the seat's key, and carried here as well so the screen can put
    /// the session's terminal under its topic. Deleting a topic ends the
    /// sessions that were in it and nothing else (#119, decision 4) — read off
    /// the topic's `sessions` map instead, a delete would reach an account that
    /// ran in this topic once and is now running in another one.
    ///
    /// A seat still being claimed (`Seat::Starting`) has no entry here at all,
    /// which is the one session a delete cannot see; see the accepted tradeoff
    /// in docs/requirements/topics.md (適用範囲).
    pub topic_id: String,
    /// The session id this launch went back into, or `None` when it started
    /// fresh.
    ///
    /// Which of the two lines ran is a fact about the launch, like the three
    /// above, and it is kept here for the reason the pty id is: the screen
    /// loses it on a reload and the seat does not. What reads it is the exit —
    /// a resume that ends without the room ever having seen it leaves a record
    /// with no conversation behind it, and dropping that record is what puts
    /// the next launch back on the normal line (#127).
    pub resumed_from: Option<String>,
}

/// One account's seat, as the screen reads it.
#[derive(Clone, serde::Serialize)]
pub struct SeatedAccount {
    pub account_id: String,
    /// The topic the seat is in.
    ///
    /// On the seat rather than only on the session under it: a seat whose
    /// launch is still in flight has no session yet, and it is still a seat in
    /// one topic and not in another (#141).
    pub topic_id: String,
    /// What is running under the seat, or `null` while a launch is in flight.
    ///
    /// Null is a state, not a missing value: the seat is claimed before
    /// anything is spawned (`Seat::Starting`), so there is a window in which an
    /// account holds a seat and no session exists to reach. In that window the
    /// screen may neither start the account nor end it, and it can only say so
    /// if the case is distinguishable from a running one.
    pub session: Option<RunningSession>,
}

impl RoomSeats {
    // App-server prepares MCP before it has a PTY. Bind only after its process
    // exists, and carry this owner into Running rather than reopening admission.
    fn starting_sidecar(&self, topic: &str, account: &str, launch: &str, child: Arc<Mutex<std::process::Child>>) {
        if let Some(Seat::Starting { requires_admission: true, sidecar: slot, .. }) = self.seats.lock().get_mut(&seat_key(topic, account)) {
            *slot = Some(StartingSidecar { launch_id: launch.into(), child, sidecar: Default::default() });
        }
    }

    pub fn admit_sidecar(&self, ptys: &PtyState, claim: &mcp_config::codex::admission::Claim) -> u16 {
        let mut seats = self.seats.lock();
        let (launch, live, sidecar) = match seats.get_mut(&seat_key(&claim.room_id, &claim.account_id)) {
            Some(Seat::Starting { requires_admission: true, sidecar: None, .. }) => return 425,
            Some(Seat::Starting { requires_admission: false, .. }) => return 409,
            Some(Seat::Starting { sidecar: Some(starting), .. }) => {
                (starting.launch_id.clone(), starting.is_live(), &mut starting.sidecar)
            }
            Some(Seat::Running(session)) => {
                let Some(launch) = &session.launch_id else { return 409; };
                (launch.clone(), ptys.is_running(&session.pty_id), &mut session.sidecar)
            }
            None => return 409,
        };
        if sidecar.admit(claim, &launch, &claim.account_id, &claim.room_id, live, &uuid::Uuid::new_v4().to_string()) { 200 } else { 409 }
    }

    pub fn connect_sidecar(&self, ptys: &PtyState, claim: &mcp_config::codex::admission::Claim, socket: &str) -> Option<String> {
        let mut seats = self.seats.lock();
        match seats.get_mut(&seat_key(&claim.room_id, &claim.account_id)) {
            Some(Seat::Running(session)) if session.launch_id.as_deref() == Some(claim.launch_id.as_str()) && ptys.is_running(&session.pty_id) => session.sidecar.connect(claim, socket),
            Some(Seat::Starting { sidecar: Some(starting), .. }) if starting.launch_id == claim.launch_id && starting.is_live() => starting.sidecar.connect(claim, socket),
            _ => None,
        }
    }

    pub fn current_sidecar(&self, ptys: &PtyState, claim: &mcp_config::codex::admission::Claim, socket: &str) -> bool {
        match self.seats.lock().get(&seat_key(&claim.room_id, &claim.account_id)) {
            Some(Seat::Running(session)) => session.launch_id.as_deref() == Some(claim.launch_id.as_str())
                && ptys.is_running(&session.pty_id) && session.sidecar.current(claim, socket),
            Some(Seat::Starting { sidecar: Some(starting), .. }) => starting.launch_id == claim.launch_id
                && starting.is_live() && starting.sidecar.current(claim, socket),
            _ => false,
        }
    }

    // Old sockets cannot unseat a newer socket of the same instance. When the
    // launch itself has gone away its unique old origin may still be removed.
    pub fn may_unseat_sidecar(&self, claim: &mcp_config::codex::admission::Claim, socket: &str) -> bool {
        match self.seats.lock().get(&seat_key(&claim.room_id, &claim.account_id)) {
            Some(Seat::Running(session)) if session.launch_id.as_deref() == Some(claim.launch_id.as_str()) => session.sidecar.current(claim, socket),
            Some(Seat::Starting { sidecar: Some(starting), .. }) if starting.launch_id == claim.launch_id => starting.sidecar.current(claim, socket),
            _ => true,
        }
    }

    pub fn requires_sidecar_admission(&self, topic: &str, account: &str) -> bool {
        match self.seats.lock().get(&seat_key(topic, account)) {
            Some(Seat::Running(session)) => session.launch_id.is_some(),
            Some(Seat::Starting { requires_admission, .. }) => *requires_admission,
            None => false,
        }
    }

    pub fn capture_native(
        &self,
        app: &AppHandle,
        ptys: &PtyState,
        room: &RoomState,
        body: &[u8],
    ) -> bool {
        let Ok(value) = serde_json::from_slice::<serde_json::Value>(body) else {
            return false;
        };
        let get = |key: &str| value.get(key).and_then(serde_json::Value::as_str);
        let (Some(topic), Some(account), Some(_launch), Some(id)) = (
            get("room_id"),
            get("account_id"),
            get("launch_id"),
            get("session_id"),
        ) else {
            return false;
        };
        if get("hook_event_name") != Some("SessionStart") || !mcp_config::codex::valid_id(id) {
            return false;
        }
        let Some(topic_ref) = room.topic_of(topic) else {
            return false;
        };
        let mut seats = self.seats.lock();
        let Some(Seat::Running(session)) = seats.get_mut(&seat_key(topic, account)) else {
            return false;
        };
        if !ptys.is_running(&session.pty_id)
            || session.launch_id.as_deref().is_none_or(|active| {
                mcp_config::codex::native_matches(
                    &value,
                    topic,
                    account,
                    active,
                    session
                        .native_id
                        .as_deref()
                        .or(session.resumed_from.as_deref()),
                )
                .is_none()
            })
        {
            return false;
        }
        match room_log::record_session(app, &topic_ref, account, id) {
            Ok(()) => {
                session.native_id = Some(id.to_string());
                true
            }
            Err(err) => {
                room_log::report(app, err);
                false
            }
        }
    }

    /// The native id one launch's seat holds now (#283): `None` once that
    /// launch no longer holds the seat, `Some(None)` before the id has arrived.
    ///
    /// Keyed on the PTY as well as the seat, so a watcher left over from an
    /// earlier launch of the same account in the same topic reads its own
    /// launch as gone rather than the next one's id.
    pub fn native_id_of(
        &self,
        topic_id: &str,
        account_id: &str,
        pty_id: &str,
    ) -> Option<Option<String>> {
        match self.seats.lock().get(&seat_key(topic_id, account_id)) {
            Some(Seat::Running(session)) if session.pty_id == pty_id => {
                Some(session.native_id.clone())
            }
            _ => None,
        }
    }

    /// The session running on `pty_id` went on in another conversation (#725).
    pub fn follow(&self, topic_id: &str, account_id: &str, pty_id: &str, native_id: &str) {
        if let Some(Seat::Running(session)) = self.seats.lock().get_mut(&seat_key(topic_id, account_id)) {
            if session.pty_id == pty_id {
                session.native_id = Some(native_id.into());
            }
        }
    }

    /// The terminal of the session running in one seat, or `None` when no
    /// session runs there (a launch still in flight included). What a Claude
    /// Code seat's hooks say is kept per launch by this (#331).
    pub fn running_pty(&self, topic_id: &str, account_id: &str) -> Option<String> {
        match self.seats.lock().get(&seat_key(topic_id, account_id)) {
            Some(Seat::Running(session)) => Some(session.pty_id.clone()),
            _ => None,
        }
    }

    pub fn control_binding(&self, topic: &str, account: &str, supplied: &str, ptys: &PtyState) -> bool {
        let seats = self.seats.lock();
        let (expected, live) = match seats.get(&seat_key(topic, account)) {
            Some(Seat::Starting { generation, .. }) => (Some(generation.as_str()), true),
            Some(Seat::Running(session)) => (Some(session.generation.as_str()), ptys.is_running(&session.pty_id)),
            None => (None, false),
        };
        mcp_config::session_control::capability_matches(Some(supplied), expected, live)
    }

    pub fn generation_of(&self, topic: &str, account: &str) -> Option<String> {
        match self.seats.lock().get(&seat_key(topic, account)) {
            Some(Seat::Starting { generation, .. }) => Some(generation.clone()),
            Some(Seat::Running(session)) => Some(session.generation.clone()),
            _ => None,
        }
    }

    pub fn launch_id_of(&self, topic: &str, account: &str, pty: &str) -> Option<String> {
        match self.seats.lock().get(&seat_key(topic, account)) {
            Some(Seat::Running(session)) if session.pty_id == pty => session.launch_id.clone(),
            _ => None,
        }
    }

    pub fn new() -> Self {
        RoomSeats {
            lifecycle: Arc::new(Mutex::new(())),
            seats: Arc::new(Mutex::new(BTreeMap::new())),
        }
    }

    /// The accounts holding a seat right now, with what runs under each.
    ///
    /// Liveness is read off the PTY rather than from a release call anyone has
    /// to remember to make. A seat whose session has exited is a free seat, and
    /// a release that never arrived would otherwise lock an account out of the
    /// room for the rest of the run with no way back short of restarting.
    pub fn seated(&self, ptys: &PtyState) -> Vec<SeatedAccount> {
        let mut seats = self.seats.lock();
        seats.retain(|_, seat| match seat {
            Seat::Starting { .. } => true,
            Seat::Running(session) => ptys.is_running(&session.pty_id),
        });
        seats
            .iter()
            .map(|((topic_id, account_id), seat)| SeatedAccount {
                account_id: account_id.clone(),
                topic_id: topic_id.clone(),
                session: match seat {
                    Seat::Starting { .. } => None,
                    Seat::Running(session) => Some(session.clone()),
                },
            })
            .collect()
    }

    /// Claim the seat for `account_id` in `topic_id`, or fail because it is
    /// taken.
    ///
    /// The sweep and the claim are one acquisition of the lock: checking first
    /// and claiming after would let two launches pass the same empty seat.
    fn claim(&self, topic_id: &str, account_id: &str, ptys: &PtyState, cli: Option<Cli>) -> Result<(), ()> {
        let key = seat_key(topic_id, account_id);
        let mut seats = self.seats.lock();
        let taken = match seats.get(&key) {
            Some(Seat::Starting { .. }) => true,
            Some(Seat::Running(session)) => ptys.is_running(&session.pty_id),
            None => false,
        };
        if taken {
            return Err(());
        }
        seats.insert(key, Seat::Starting { generation: uuid::Uuid::new_v4().to_string(), requires_admission: mcp_config::codex::admission::required_for(cli), sidecar: None });
        Ok(())
    }

    /// The PTY of every seat running in one topic.
    ///
    /// The sweep and the read are one acquisition, like `seated`: a seat whose
    /// session has already exited is not a session to end, and the sweep is
    /// what says so.
    ///
    /// A seat still starting is not here and cannot be: it holds no PTY yet, so
    /// there is nothing to end. That is the window the delete cannot close, and
    /// it is written down rather than papered over (docs/requirements/topics.md,
    /// 適用範囲).
    pub fn running_in_topic(&self, topic_id: &str, ptys: &PtyState) -> Vec<String> {
        let mut seats = self.seats.lock();
        seats.retain(|_, seat| match seat {
            Seat::Starting { .. } => true,
            Seat::Running(session) => ptys.is_running(&session.pty_id),
        });
        seats
            .iter()
            .filter(|((seat_topic, _), _)| seat_topic == topic_id)
            .filter_map(|(_, seat)| match seat {
                Seat::Starting { .. } => None,
                Seat::Running(session) => Some(session.pty_id.clone()),
            })
            .collect()
    }

    /// The launch got a session up; the seat is now held by that session.
    fn hold(&self, account_id: &str, mut session: RunningSession) {
        let key = seat_key(&session.topic_id, account_id);
        let mut seats = self.seats.lock();
        if let Some(Seat::Starting { generation, sidecar, .. }) = seats.remove(&key) {
            session.generation = generation;
            if let Some(starting) = sidecar {
                session.sidecar = mcp_config::codex::admission::Admission::inherit(
                    starting.sidecar, &starting.launch_id, session.launch_id.as_deref());
            }
        }
        seats.insert(key, Seat::Running(session));
    }

    /// The launch failed. Nothing is running, so nothing holds the seat.
    fn release(&self, topic_id: &str, account_id: &str) {
        self.seats.lock().remove(&seat_key(topic_id, account_id));
    }
}

/// The seats held in every room, for the screen to draw against its own list of
/// accounts.
///
/// Account ids, never names. The screen matches these against its accounts by
/// id, so an account renamed while its session runs is still the same account
/// on both sides, and two accounts sharing a name are still two.
///
/// What each one is running rides along (`RunningSession`), because the screen
/// cannot reconstruct it. This map from account to PTY was here from the start
/// and only the keys were ever handed over; a screen that lost its own copy of
/// a pty id was then told an account holds a seat and given no way to reach the
/// session holding it (#84).
#[tauri::command]
pub fn seated_accounts(
    pty_state: tauri::State<PtyState>,
    seats: tauri::State<RoomSeats>,
) -> Vec<SeatedAccount> {
    seats.seated(&pty_state)
}

/// Split a launch-options string into arguments.
///
/// The splitter lives in `mcp-config` so it is covered by tests; this is the
/// door the frontend reaches it through, rather than a second implementation
/// in TypeScript that would drift from the tested one.
#[tauri::command]
pub fn parse_launch_options(text: String) -> Vec<String> {
    mcp_config::split_launch_options(&text)
}

/// What a launch would do with each value the form holds (#154, 決定4).
///
/// Four answers rather than one, because what is at stake differs per field:
/// three of them cost what they name and the fourth costs the launch. The form
/// says which before 決定, and saving is still allowed — the person is the one
/// who can tell whether a name they meant is worth rewriting.
#[derive(serde::Serialize)]
pub struct LaunchFieldReport {
    /// The character will be selected, or the session speaks as the working
    /// directory's own default.
    pub character: bool,
    /// The launch options are on the line, or none of them are.
    pub options: bool,
    /// The account's command can be written onto the line at all.
    pub command: bool,
    /// The resume line can be, or there is none.
    pub resume: bool,
}

/// Answer for the four, through the same functions the launch goes through.
///
/// The judgment stays in Rust for the reason the splitter does
/// (`parse_launch_options`): a second copy in TypeScript is one that drifts
/// from the tested one, and this one is the character set two of these fields
/// are refused by. The sentences are the screen's — they are read in Japanese,
/// and which of them to show is what these four booleans decide.
#[tauri::command]
pub fn launch_field_report(
    character: Option<String>,
    options: String,
    command: String,
    resume: Option<String>,
    kind: Option<AccountKind>,
    codex_app_server: Option<bool>,
) -> LaunchFieldReport {
    let character = character.unwrap_or_default();
    let character = character.trim();
    let options = split_launch_options(&options);
    let resume = split_launch_options(resume.as_deref().unwrap_or_default());
    LaunchFieldReport {
        // Blank declares no character, and declaring none is not a refusal —
        // the working directory's own default is an answer (#99).
        character: kind == Some(AccountKind::CodexCli) || character.is_empty() || declared_character(Some(character)).is_some(),
        // As many as were written, since the set is carried whole or not at all.
        // On an app-server seat the options also have to have a place on one
        // of its two lines (#299).
        options: if kind == Some(AccountKind::CodexCli) {
            mcp_config::codex::transport_options(&options).is_ok_and(|carried| {
                !codex_app_server.unwrap_or_else(crate::config::default_codex_app_server) || mcp_config::codex::app_server::plan(&carried).is_ok()
            })
        } else { carried_launch_options(&options).len() == options.len() },
        command: console_safe(&command),
        // The whole line, because the whole line is what is refused: its
        // arguments are how it goes back, and a resume that lost them is a
        // fresh session (`start_session`).
        resume: resume.iter().all(|word| console_safe(word)),
    }
}

/// The arguments a launch would actually use, for display.
///
/// The app adds what the room needs to what the person wrote — the approval of
/// its own server, the status line — and selects the account's character on
/// top of it, so the line they typed is not the line that runs. This returns
/// the line that runs, through the same function the launch itself goes
/// through (`launch_args`).
///
/// The approval names this account's own server in the topic the launch would
/// go into, which is a function of the account id and the topic id, so the preview
/// changes when a different account is selected and holds still while that
/// account's name is edited. Holding still is the point: the identity being
/// launched is the account, and renaming it does not make it something else
/// (#53). The topic is the one the screen names, or the one it has open when it
/// names none (#141).
///
/// The working directory is read for the same reason the character is: the
/// sibling registrations sitting in it are on the line too (#103), and a
/// directory shared with another account is the case where the person most
/// needs to see that before starting. A directory that does not exist yet, or
/// a room not listening, names nothing — the preview answers for what it can
/// see, and the launch reads the directory again for itself.
///
/// The status line is on the line too (#155), addressed to this seat on the
/// room's port. A room not listening names no port, so the preview shows the
/// line without it — which is also the line a launch could not run at all, since
/// a launch with no port is refused below.
///
/// The kind is read for the same reason all of those are: what its CLI's
/// conventions put on the line is on the line (#156). It comes from the form
/// rather than from the saved account, because the kind is one of the things
/// being edited — and it is the field the person is most likely to be looking
/// at while they wonder what changed.
#[tauri::command]
pub async fn preview_launch_args(
    app: AppHandle,
    room: tauri::State<'_, RoomState>,
    args: Vec<String>,
    account_id: String,
    kind: AccountKind,
    topic_id: Option<String>,
    character: Option<String>,
    cwd: Option<String>,
    command: Option<String>,
    env_text: Option<String>,
    env: Option<Vec<account_env::EnvVar>>,
    codex_app_server: Option<bool>,
    codex_output_style: Option<bool>,
) -> Result<LaunchPreview, String> {
    let topic_id = topic_id.unwrap_or_else(|| room.topic().topic_id);
    let server_name = server_name_for(account_id.trim(), &topic_id);
    let others = room
        .port()
        .zip(cwd.as_deref().map(str::trim).filter(|dir| !dir.is_empty()))
        .and_then(|(port, dir)| {
            // A Codex seat's line names only its own server (#297).
            if kind == AccountKind::CodexCli {
                return None;
            }
            other_room_servers(
                Path::new(dir),
                &format!("ws://127.0.0.1:{port}"),
                &server_name,
            )
            .ok()
        })
        .unwrap_or_default();
    let status = status_command(room.port(), &topic_id, account_id.trim());
    if kind != AccountKind::CodexCli {
        return Ok(LaunchPreview { args: mcp_config::launch_args(
            &args,
            kind.cli(),
            &server_name,
            character.as_deref(),
            &others,
            status.as_ref(),
        ), character_mode: None, character_name: None, server_args: None, room_prompt: None });
    }
    let sidecar = resolve_sidecar()?;
    if codex_app_server.unwrap_or_else(crate::config::default_codex_app_server) {
        let command = command.filter(|value| !value.trim().is_empty()).unwrap_or_else(|| "codex".into());
        let cwd = cwd.filter(|value| !value.trim().is_empty()).map(PathBuf::from)
            .or_else(|| app.path().home_dir().ok()).ok_or("作業フォルダーが見つかりません。")?;
        let previous = env.unwrap_or_default();
        let sealed = if let Some(text) = env_text { crate::config::seal_account_env(text, previous)? } else { previous };
        let env = crate::config::open_account_env(&sealed).map_err(|_| "環境変数を読めません。")?;
        return tauri::async_runtime::spawn_blocking(move || {
            mcp_config::codex::reject_options(&args)?;
            let effective = mcp_config::codex::effective_cwd(&cwd, &args)?;
            let home = mcp_config::codex::style_setup::codex_home(&cwd, &env)?;
            let scoped = if codex_output_style != Some(false) && (codex_output_style == Some(true) || character.as_deref().is_some_and(|c| !c.trim().is_empty())) {
                mcp_config::codex::style_setup::scoped_options(&args, &effective, &home)?
            } else { mcp_config::codex::transport_options(&args)? };
            let plan = mcp_config::codex::app_server::plan(&scoped)?;
            let delivery = codex_delivery(&app, &command, &args, &cwd, &env, &sidecar, character.as_deref(), &server_name, codex_output_style)?;
            // Placeholders where the launch puts its own values: the token's
            // digest, the port the server binds and the thread it starts.
            let server = mcp_config::codex::app_server::server_args(
                &plan, &server_name, &sidecar, &delivery.hook_keys, "<sha256>")?;
            Ok(LaunchPreview {
                args: mcp_config::codex::app_server::tui_args(&plan, "<会話 id>", "ws://127.0.0.1:<port>"),
                character_mode: Some(delivery.mode),
                character_name: delivery.name,
                server_args: Some(server),
                room_prompt: delivery.room_prompt,
            })
        }).await.map_err(|_| "Codex のプレビュー処理を完了できませんでした。".to_string())?;
    }
    let composed = runtime_launch_args(
        &args,
        kind.cli(),
        &server_name,
        character.as_deref(),
        &others,
        status.as_ref(),
        &sidecar,
    )?;
    let command = command.filter(|value| !value.trim().is_empty()).unwrap_or_else(|| "codex".into());
    let cwd = cwd.filter(|value| !value.trim().is_empty()).map(PathBuf::from)
        .or_else(|| app.path().home_dir().ok()).ok_or("作業フォルダーが見つかりません。")?;
    let previous = env.unwrap_or_default();
    let sealed = if let Some(text) = env_text { crate::config::seal_account_env(text, previous)? } else { previous };
    let env = crate::config::open_account_env(&sealed).map_err(|_| "環境変数を読めません。")?;
    tauri::async_runtime::spawn_blocking(move || {
        codex_character_args(&app, &command, &args, &cwd, &env, &sidecar, character.as_deref(), codex_output_style, composed).map(|launch| launch.preview)
    }).await.map_err(|_| "Codex のプレビュー処理を完了できませんでした。".to_string())?
}

/// The line one launch runs, resolved against the topic it is being started
/// into.
///
/// Two lines exist for one account and this picks between them. The account's
/// own command starts a session; its resume line puts it back into one it was
/// already in, and which applies is not a property of the account — it is
/// whether *this topic* holds a session for it (#115, decisions 3 and 4B).
struct LaunchLine {
    command: String,
    /// The arguments of that line, with `{session_id}` still standing where an
    /// id goes.
    ///
    /// Unfilled on purpose. What the CLI's conventions add goes on further
    /// down, inside `launch_args`, and it carries the placeholder too (#156) —
    /// so the substitution runs once over the whole composed line rather than
    /// here over half of it, and neither half can be the one that ships the
    /// placeholder to the CLI as a literal.
    args: Vec<String>,
    /// The session id this launch is handing the CLI, when it is handing one.
    ///
    /// `Some` only on a fresh launch that had somewhere to put it: the id is
    /// decided here and recorded on the topic, so the next opening of that
    /// topic has something to resume. A resume passes an id it was given and
    /// mints nothing, so it is `None` — there is nothing new to record.
    session_id: Option<String>,
    /// The session id this launch is going back into, when it is a resume.
    ///
    /// `Some` is the resume line and `None` is the launch line, so this is
    /// also the answer to which of the two ran. One field rather than a flag
    /// beside an id: the two would have to agree, and the id is what the undo
    /// needs — a resume that could not go back has to name the record it is
    /// dropping (#127).
    resumed_from: Option<String>,
    /// The session id this launch took off the topic on its way past, because
    /// the conversation it named is not on disk (#131, decision 2).
    ///
    /// A resolved line and a dropped record are not alternatives: the drop is
    /// why this line is the fresh one. Carried out so the screen can say it —
    /// the record went without the person asking, and a repair nobody is told
    /// about is a history that quietly stopped being continuous (#127).
    dropped_resume: Option<String>,
}

/// Whether the conversation this id names can be found on disk.
///
/// The check decision 1 adds to the two the resume already had (#131). Both of
/// those are records this app wrote; this one asks the file system, which is
/// the only party that knows whether the conversation was ever made.
///
/// Answers true when the file is there — and also when this app cannot tell,
/// which is a kind that names no CLI, a home directory it could not resolve, or
/// a working directory the CLI spells with a hash
/// (`mcp_config::Cli::transcript_path`). Unknown falls on the side of keeping
/// the record: the launch then goes in on the resume line exactly as it did
/// before this check existed, and #127 still takes the record off if the CLI
/// turns it away. Guessing the other way would drop a record that was fine on
/// the strength of not having looked.
///
/// The kind is the first of those three and the one #156 adds. Where a CLI
/// keeps its conversations is that CLI's own layout, so an account whose kind
/// names none is an account this app cannot look for a transcript of — not one
/// whose transcript is missing.
///
/// Nothing is read out of the file. Whether a transcript is intact is a
/// question about its contents, and this one is about whether there is anything
/// there at all (#131, 制約).
fn transcript_found(
    app: &AppHandle,
    account: &Account,
    cli: Option<Cli>,
    cwd: &Path,
    session_id: &str,
) -> bool {
    let Some(cli) = cli else {
        return true;
    };
    let Ok(home) = app.path().home_dir() else {
        return true;
    };
    if cli == Cli::CodexCli {
        let env = match crate::config::open_account_env(&account.env) {
            Ok(env) => env,
            Err(_) => return true,
        };
        let home = codex_home(&home, &env, cwd);
        return mcp_config::codex::transcript_checked(&home, session_id)
            .map(|p| p.is_some())
            .unwrap_or(true);
    }
    if cli == Cli::ClaudeCode {
        let Ok(env) = crate::config::open_account_env(&account.env) else { return true; };
        let root = mcp_config::claude_limit::projects(&home, cwd, &env);
        // Ambiguous or unreadable scopes are not proof of a missing session.
        return !matches!(mcp_config::claude_limit::search(&root, session_id), mcp_config::claude_limit::Search::Missing);
    }
    match cli.transcript_path(&home, cwd, session_id) {
        Some(path) => path.is_file(),
        None => true,
    }
}

/// The `CODEX_HOME` a Codex seat runs under: the account's own variable, then
/// the app's environment, then `~/.codex`. A relative one is the CLI's, read
/// against the directory it is spawned in.
///
/// One answer for both readers of the CLI's files — whether a conversation is
/// there to resume (`transcript_found`) and where its rollout is tailed from
/// (`codex_status`, #283) — so the two cannot look in different places.
fn codex_home(user_home: &Path, account_env: &[(String, String)], cwd: &Path) -> PathBuf {
    let home = account_env
        .iter()
        .find(|(key, _)| key.eq_ignore_ascii_case("CODEX_HOME"))
        .map(|(_, value)| PathBuf::from(value))
        .or_else(|| std::env::var_os("CODEX_HOME").map(PathBuf::from))
        .unwrap_or_else(|| user_home.join(".codex"));
    if home.is_absolute() {
        home
    } else {
        cwd.join(home)
    }
}

/// Which of the account's two lines this launch is, and with which id.
///
/// Resume needs three things, and the third is the one #131 adds: a session
/// recorded for this account in this topic, a line that knows how to go back
/// into one, and the conversation that id names still being on disk. Missing
/// any of them, the launch is a fresh one — the account then reads back what it
/// needs through the room's own pull instead, which is the second tier of the
/// two-tier answer and the reason a missing resume line is a degraded state
/// rather than a failure (#115, decision 4).
///
/// The third is not the same kind of condition as the other two. They are read
/// off records this app keeps and cost nothing to be wrong about; this one is a
/// record the CLI keeps, and being wrong about it is what #127 had to repair
/// after the fact. Checking it here is what makes the state unbuildable rather
/// than recoverable: a line back into a conversation that is not there is never
/// chosen, so there is nothing to fall back from.
///
/// **A record with no conversation behind it is dropped where it is found**
/// (#131, decision 2), rather than left for the failure to take off. Waiting
/// would mean the next press goes in on the same line again, which is the loop
/// #127 exists at the far end of. What is dropped is named on the way out, so
/// the screen can say it happened.
///
/// A fresh launch mints an id whenever the composed line will have somewhere to
/// put one — the CLI's conventions, or a placeholder in the account's own
/// options — including when the topic already holds one. The old id is replaced
/// rather than kept: without a resume line it can never be used again, and what
/// a topic should hold is the session that is actually in it.
///
/// **Which line resumes is the kind's answer before it is the account's**
/// (#156, 決定6). A kind naming a CLI holds the way back into one of its
/// sessions, so that is the line; a kind naming none has only the field, which
/// is the one the person writes and the one the form shows for that kind.
#[derive(Clone)]
pub(crate) enum LaunchPolicy { Ui, Fresh, Resume(Option<String>) }

fn resolve_launch(
    app: &AppHandle,
    account: &Account,
    topic: &TopicRef,
    cwd: &Path,
    policy: &LaunchPolicy,
) -> Result<LaunchLine, String> {
    let cli = account.kind.cli();
    let recorded = if matches!(policy, LaunchPolicy::Fresh) { None } else { room_log::session_of(app, &topic.topic_id, &account.id) };
    if let LaunchPolicy::Resume(expected) = policy {
        if recorded.is_none() || expected.as_ref().is_some_and(|id| recorded.as_ref() != Some(id)) {
            return Err("No matching recorded conversation to resume; start fresh explicitly if intended".into());
        }
    }
    let resume = match cli {
        Some(cli) => cli.resume_command(),
        None => account
            .resume_command
            .as_deref()
            .map(str::trim)
            .filter(|line| !line.is_empty()),
    };

    if matches!(policy, LaunchPolicy::Resume(_)) && resume.is_none() { return Err("This account has no resume command".into()); }
    if matches!(policy, LaunchPolicy::Resume(_)) && cli.is_none() && !resume.is_some_and(|line| declares_session_id(&split_launch_options(line))) {
        return Err("The configured resume command must carry {session_id}; no fresh conversation started".into());
    }
    let mut dropped_resume = None;
    if let (Some(session_id), Some(line)) = (recorded.as_deref(), resume) {
        if transcript_found(app, account, cli, cwd, session_id) {
            let mut parts = split_launch_options(line);
            // The first token is the command, and a resume line whose first
            // token is empty would spawn nothing under a name the person never
            // chose. The reachable way in is a line of nothing but quotes,
            // which splits into one empty token rather than into none.
            let command = if parts.is_empty() {
                String::new()
            } else {
                parts.remove(0)
            };
            if command.is_empty() {
                return Err(format!(
                    "Account \"{}\" has a resume command with no command in it. Write the whole line, command first.",
                    account.name.trim()
                ));
            }
            return Ok(LaunchLine {
                command: if cli.is_some() {
                    account.command.clone()
                } else {
                    command
                },
                // Still holding the placeholder: the id this line goes back
                // into is `resumed_from`, and one pass fills the composed line
                // with it (`launch`). A line filled here would also be a line
                // that no longer says where its id went, and the CLI's own
                // convention would then be added on top of it (#156).
                //
                // On a kind naming a CLI the account's own options ride behind
                // the way back, as they ride on its fresh line (#167): the line
                // is the kind's and shows no field a person could add a flag
                // to. A kind naming none resumes on the line its field holds,
                // whole, as the person wrote it.
                args: match cli {
                    Some(cli) => resume_launch_args(&parts, &account.args, cli),
                    None => parts,
                },
                session_id: None,
                resumed_from: Some(session_id.to_string()),
                dropped_resume: None,
            });
        }

        if matches!(policy, LaunchPolicy::Resume(_)) {
            return Err(format!("Conversation {session_id} cannot be resumed: transcript is missing; no fresh conversation started"));
        }
        // The id is named, so what goes is this record and not one a relaunch
        // wrote in between (`room_log::forget_session`). Answering false is
        // that check having held, not a failure, and nothing is claimed in that
        // case. A failure to write does not fail the launch either: the record
        // stands and the next press comes back here, which is the same state
        // this arrived in — said on the log's own surface, because a record
        // that quietly stopped being kept still looks like one.
        match room_log::forget_session(app, &topic.topic_id, &account.id, session_id) {
            Ok(true) => dropped_resume = Some(session_id.to_string()),
            Ok(false) => {}
            Err(err) => room_log::report(app, err),
        }
    }

    // Asked of the line as the launch will carry it, not of the options as the
    // person wrote them: on a kind whose CLI hands the id over itself, an
    // account that writes nothing at all still has somewhere to put one (#156).
    // Options the line cannot carry are left off whole (#154), and a placeholder
    // that went with them is not somewhere to put an id — minting one anyway
    // would record on the topic a session the CLI was never handed.
    if declares_session_id(&session_id_launch_args(
        carried_launch_options(&account.args),
        cli,
    )) {
        let session_id = uuid::Uuid::new_v4().to_string();
        return Ok(LaunchLine {
            command: account.command.clone(),
            args: account.args.clone(),
            session_id: Some(session_id),
            resumed_from: None,
            dropped_resume,
        });
    }

    Ok(LaunchLine {
        command: account.command.clone(),
        args: account.args.clone(),
        session_id: None,
        resumed_from: None,
        dropped_resume,
    })
}

/// What the caller gets back after a session joins.
#[derive(Debug, serde::Serialize)]
pub struct StartedSession {
    #[serde(skip)]
    launch_id: Option<String>,
    /// The thread an app-server seat runs, known from `thread/start` or
    /// `thread/resume` before the terminal exists (#299). `None` on the hook
    /// method, whose id arrives later through `/hooks/codex-session`.
    #[serde(skip)]
    native_id: Option<String>,
    pub pty_id: String,
    /// Absolute path of the file this launch registered into, so the UI can say
    /// where: `.mcp.json` for Claude, the seat hook's `.codex/hooks.json` for Codex.
    /// Written without the `\\?\` prefix a canonicalized path carries: it is
    /// read by a person, on the status line (#731).
    pub mcp_config: String,
    /// Why nothing was registered into `mcp_config`, or `null` when it was.
    ///
    /// Set when a Codex CLI seat launched without its session-id hook (#701):
    /// the screen then says the hook is not registered, with this reason, in
    /// place of saying the file was registered (#731).
    pub not_registered: Option<String>,
    /// When the PTY was spawned, RFC 3339.
    ///
    /// Stamped here rather than on the screen because this is the moment the
    /// session began: the screen learns of it after the launch has returned,
    /// and a launch that takes a while would be recorded as having started
    /// late. Same clock as a post's `ts`, so the panel's start time and the
    /// first line of the conversation can be read against each other.
    pub started_at: String,
    /// The topic this launch went into, and the topic the record it may have to
    /// drop is on.
    ///
    /// The launch's own, named by the screen, and not whichever topic the
    /// screen has open later: the screen moves between topics while a session
    /// runs in its own (#141), and a session that ends badly has to reach the
    /// topic it started in (#127). Same fact the seat holds, sent
    /// here as well because the screen acts on the exit and the seat is gone by
    /// then.
    pub topic_id: String,
    /// The session id this went back into, or `null` when it started fresh.
    ///
    /// Handed back so the screen can say which of the two lines ran. Under
    /// decision 6 a topic opens whether or not a seat could be resumed, and a
    /// seat that came back fresh is not a failure — but it is a different thing
    /// from one that came back carrying its own context, and the person is the
    /// one who can tell whether that matters.
    ///
    /// The id itself rides rather than a flag, because the screen has one more
    /// thing to do with it: a resume that ends without the room ever seeing it
    /// is a record with nothing behind it, and dropping that record names it
    /// (#127).
    pub resumed_from: Option<String>,
    /// The session id this launch took off the topic before starting, because
    /// the conversation it named is not on disk, or `null` when it took none.
    ///
    /// Never set together with `resumed_from`: the drop is what made this the
    /// fresh line. The screen says it for the same reason it says the one #127
    /// drops — the way back into a conversation went, and nobody asked for that
    /// (#131, decision 2).
    pub dropped_resume: Option<String>,
}

/// Put one account into the room.
///
/// The account carries who this is: its id is the identity, and its name and
/// hue are what the room lists it under. Both used to be declared per launch,
/// beside a tab that said only which CLI to run — the way to name a session at
/// all before there was anything durable to hang a name on (#40). The account
/// is that durable thing, so the launch no longer declares anything; it starts
/// someone who already exists.
///
/// Its character is on that same list since #99, and is why two accounts can
/// now be started in one working directory and still be two: the one file that
/// had kept them in separate directories is selected per launch instead.
///
/// Sharing the directory also means sharing its `.mcp.json`, which holds one
/// room registration per account. The CLI starts every enabled server it finds
/// there, so this launch has to name the siblings it is not — otherwise it
/// spawns their sidecars too and the room lists them twice (#103).
#[tauri::command]
pub fn start_session(
    app: AppHandle,
    room: tauri::State<RoomState>,
    pty_state: tauri::State<PtyState>,
    seats: tauri::State<RoomSeats>,
    account: Account,
    topic_id: String,
    cols: u16,
    rows: u16,
) -> Result<StartedSession, String> {
    let lifecycle = seats.lifecycle.clone();
    let _guard = lifecycle.lock();
    start_session_with_policy(app, room, pty_state, seats, account, topic_id, cols, rows, LaunchPolicy::Ui)
}

pub(crate) fn preflight_resume(app: &AppHandle, account: &Account, topic: &TopicRef) -> Result<String, String> {
    let cwd = PathBuf::from(account.cwd.as_deref().unwrap_or_default());
    if !cwd.is_dir() { return Err("Account working directory is missing".into()); }
    let line = resolve_launch(app, account, topic, &cwd, &LaunchPolicy::Resume(None))?;
    line.resumed_from.ok_or_else(|| "No conversation to resume".into())
}

/// Before a restart stops the seat on `pty_id`: whether the shared server it
/// would come back to has other settings and another seat on it (#836). What
/// fails here would fail the start the same way, with the seat already gone.
pub(crate) fn preflight_shared(app: &AppHandle, account: &Account, pty_id: &str) -> Result<(), String> {
    if account.kind != AccountKind::CodexCli || !account.codex_app_server || !account.codex_remote_control { return Ok(()); }
    let cwd = PathBuf::from(account.cwd.as_deref().map(str::trim).unwrap_or_default());
    let account_env = crate::config::open_account_env(&account.env)
        .map_err(|err| format!("「{}」は起動できません。{err}", account.address_name()))?;
    let style_home = mcp_config::codex::style_setup::codex_home(&cwd, &account_env)?;
    let Some(identity) = mcp_config::codex::remote::auth_identity(&style_home).ok().flatten() else { return Ok(()) };
    let home = std::fs::canonicalize(&style_home).unwrap_or(style_home.clone());
    let root = app.path().app_data_dir().map_err(|_| "席の保存先が見つかりません。")?;
    let db = mcp_config::codex::remote::shared_sqlite_home(&root, &home, &identity)?;
    let project_cwd = mcp_config::codex::effective_cwd(&cwd, &account.args)?;
    let character = account.character.as_deref().map(str::trim).filter(|value| !value.is_empty());
    let plan = codex_plan(account, character, &project_cwd, &style_home)?;
    let process = shared_process(account, &plan, &home, &db, &account_env, "")?;
    crate::codex_app_server::check_restart(app, pty_id, &home.to_string_lossy(), &identity, &process.key)
}

pub(crate) fn start_session_with_policy(
    app: AppHandle, room: tauri::State<RoomState>, pty_state: tauri::State<PtyState>,
    seats: tauri::State<RoomSeats>, account: Account, topic_id: String, cols: u16, rows: u16,
    policy: LaunchPolicy,
) -> Result<StartedSession, String> {
    if app.state::<crate::session_control::SessionControl>().is_closing() { return Err("Pullcept is closing".into()); }
    let name = account.address_name().to_string();
    if name.is_empty() {
        return Err(
            "This account has no name. Give it one before starting: it is what the room \
             lists it under and what a post is addressed to."
                .to_string(),
        );
    }

    // A person is not launched. Their account exists for the same reasons every
    // account does — a name, a colour, a row in the list whether or not they
    // are in the room — and there is no CLI under it to spawn (#59). Refused
    // here rather than only hidden from the launcher, so the screen is not the
    // only thing standing between an `admin` account and a spawned `claude`.
    if account.kind == AccountKind::Admin {
        return Err(format!(
            "Account \"{name}\" is a person, not a session. There is nothing to launch: a \
             person joins by being at the screen."
        ));
    }
    // Nor is a local MCP server (#193). It is started with the app from its
    // entry in `mcp-servers.json`, and started again from its own window; there
    // is no CLI under it.
    if account.kind == AccountKind::Mcp {
        return Err(format!(
            "Account \"{name}\" is a local MCP server the app runs itself, not a session. \
             It is started with the app, and restarted from its own window."
        ));
    }

    // Which topic this seat is being started into: the one the screen pressed
    // ▶ in, named by it. Not the topic the app has open by the time this runs
    // — the screen made this session's terminal under the topic it had on the
    // glass, and a launch that went wherever the app had moved to since would
    // put a session in one topic and its terminal in another (#141). Resolved
    // against the rooms this run holds, so a topic deleted in between is a
    // refusal rather than a session in nothing.
    let topic = room.topic_of(&topic_id).ok_or_else(|| {
        format!("トピック {topic_id} はこのアプリで開かれていません。削除されたトピックかもしれません。")
    })?;

    // No fallback to the app's own process directory. Under `tauri dev` that
    // is `src-tauri`, and a session silently launched there is a session the
    // person never chose and cannot see they got (#20).
    //
    // Resolved ahead of the line rather than beside the rest of the launch's
    // materials, because the line is now resolved against it: the transcript of
    // a session is filed under the directory it ran in, so there is no reading
    // the topic's record without one. A directory that is missing or unset ends
    // the launch here, which is also what keeps a record from being dropped on
    // the strength of a directory nobody could have launched in (#131).
    let cwd = match account.cwd.as_deref().map(str::trim) {
        Some(dir) if !dir.is_empty() => PathBuf::from(dir),
        _ => {
            return Err(format!(
                "Account \"{name}\" has no working directory. Set one before starting a session."
            ))
        }
    };
    if !cwd.is_dir() {
        return Err(format!(
            "Account \"{name}\" points at a missing directory: {}",
            cwd.display()
        ));
    }

    // Resume or fresh, decided here so every check below runs against the line
    // that will actually be spawned. Checking the account's own options and
    // then spawning the resume line would be checking the wrong line.
    let launch_line = resolve_launch(&app, &account, &topic, &cwd, &policy)?;

    // Whether this seat is being taken in front of posts it does not have.
    //
    // Read off the line that resolved, which is why it is here and not beside
    // the topic: the question is not whether a record was dropped but whether
    // this launch went in on the resume line at all. A seat entering a topic
    // that has been spoken in for the first time is as blind as one whose way
    // back went, and `dropped_resume` is one case of the state rather than the
    // state (#133).
    //
    // Whether, not how much. A count would mean reading the topic on every
    // launch, and the session does not need one to decide whether to look —
    // which is the decision, and stays the session's (#115, decision 4C).
    // Nothing about the posts crosses here: the room pushes no past, and what
    // is handed over is that there is some.
    let unseen_history = launch_line.resumed_from.is_none()
        && room_log::topic_has_posts(&app, &topic.topic_id);

    // The one value on this line with no way of being left off (#154, 決定3).
    // A character the line cannot carry costs the character and launch options
    // it cannot carry cost the options, because in both cases there is a line
    // left to run; a command that cannot be written onto the line leaves none.
    // Said in the language it is read in: this reaches the screen whole, inside
    // a Japanese sentence (`main.ts`, `startSession`).
    if !console_safe(&launch_line.command) {
        return Err(format!(
            "「{name}」の起動コマンド `{}` には、Windows の起動の行に載せられない文字があります（`& | < > ^ ( ) \"`）。この行は `cmd.exe` を通るため、そこでコマンドが途中で切れます。",
            launch_line.command
        ));
    }
    if account.kind == AccountKind::CodexCli && launch_line.command.contains('%') {
        return Err("Codex のコマンド名に % は使えません。環境展開せず起動を止めました。".into());
    }
    // A resume line is one line the person wrote, and its arguments are how it
    // goes back: dropping them the way launch options are dropped would leave
    // the resume command starting a fresh session instead, which is the shape
    // this app refuses everywhere — a launch that quietly did half of what was
    // asked looks like it worked.
    if account.kind != AccountKind::CodexCli && launch_line.resumed_from.is_some() && !launch_line.args.iter().all(|arg| console_safe(arg)) {
        return Err(format!(
            "「{name}」の再開コマンドには、Windows の起動の行に載せられない文字があります（`& | < > ^ ( ) \"`）。載せずに起動すれば戻る先へ戻らないため、この起動は行いません。"
        ));
    }

    if account.kind == AccountKind::CodexCli {
        mcp_config::codex::reject_options(&account.args)?;
        // Every option needs a place on the server's line, the terminal's or
        // the thread's (#299). Refused here, before anything is claimed.
        if account.codex_app_server {
            mcp_config::codex::app_server::plan(&mcp_config::codex::transport_options(&account.args)?)?;
        }
    }
    if let Err(flag) = reject_incompatible_flags(account.kind.cli(), &launch_line.args) {
        return Err(format!(
            "Account \"{name}\" passes {flag}, which stops the session reading what is typed into its terminal, \
             and every room post reaches a session typed there. Remove it from the launch options."
        ));
    }

    let character = if account.kind == AccountKind::CodexCli {
        account.character.as_deref().map(str::trim).filter(|value| !value.is_empty())
    } else { declared_character(account.character.as_deref()) };

    let port = room
        .port()
        .ok_or_else(|| "The room socket is not listening yet.".to_string())?;
    let room_url = format!("ws://127.0.0.1:{port}");

    let server_name = server_name_for(&account.id, &topic.topic_id);
    // Read before anything is written, and answering for the file as the
    // registration below will leave it. The CLI starts every enabled server in
    // the working directory's `.mcp.json`, and a directory shared with another
    // account holds that account's entry by design (#40) — so without this the
    // session would spawn the sibling's sidecar too, and the room would list
    // that sibling twice (#103).
    let project_cwd = if account.kind == AccountKind::CodexCli {
        mcp_config::codex::effective_cwd(&cwd, &account.args)?
    } else {
        cwd.clone()
    };
    // Codex holds no sibling registration to keep from starting: a seat's room
    // server is on its own launch line only (#297).
    let others = if account.kind == AccountKind::CodexCli {
        Vec::new()
    } else {
        other_room_servers(&cwd, &room_url, &server_name)?
    };

    // The character and the sibling registrations both ride in `--settings`,
    // so launch options carrying their own `--settings` are on the same axis as
    // either. Refused rather than resolved: which of two copies of one flag a
    // CLI reads is not something this app has established, and picking one here
    // would be a guess that surfaces as the wrong character speaking (#99) or
    // as the sibling's sidecar started anyway (#103). Refused rather than
    // stripped, for the reason the flag guard above is: a launch that quietly
    // dropped half of what was asked for looks like it worked.
    //
    // The approval of this launch's own server rides in `--settings` too
    // (#143), and does not widen this condition: a line with its own
    // `--settings` and nothing else to declare is left untouched by
    // `launch_args` rather than refused, so a line that ran before still runs.
    if account.kind != AccountKind::CodexCli
        && (character.is_some() || !others.is_empty())
        && declares_settings(&launch_line.args)
    {
        // Two refusals rather than one sentence with a hole in it: what the
        // person can do about it differs. A character is theirs to clear; a
        // sibling registration is another account's, and the way out of that
        // one is a directory of this account's own.
        return Err(if character.is_some() {
            format!(
                "Account \"{name}\" declares a character and also passes --settings in its \
                 launch options. Both name the same setting. Clear one of them."
            )
        } else {
            format!(
                "Account \"{name}\" passes --settings in its launch options, and its working \
                 directory holds another account's room registration that this session has to \
                 keep from starting. Both name the same setting. Remove the --settings, or give \
                 this account a working directory of its own."
            )
        });
    }

    // The account's own environment, opened here and nowhere earlier (#163).
    // Before the seat is claimed, for the reason the checks above are: a value
    // that will not open is a refusal, and a refusal should cost nothing. A
    // launch without it would start a CLI missing a token or a config directory
    // it was declared to have — running as somebody else, and looking fine.
    // The refusal names the variable, never its value.
    let account_env = crate::config::open_account_env(&account.env)
        .map_err(|err| format!("「{name}」は起動できません。{err}"))?;
    if account.kind == AccountKind::CodexCli {
        if account.args.iter().any(|arg| !console_safe(arg)) {
            return Err("Codex の起動オプションに Windows の起動行で保持できない文字があります。診断表示に出るオプションを修正してください。".into());
        }
        ensure_codex_version(&account.command, &account_env, &cwd)?;
    }

    // One account, one seat per room (`RoomSeats`). Claimed before anything is
    // written or spawned, so a refusal costs nothing and leaves nothing behind.
    seats
        .claim(&topic.topic_id, &account.id, &pty_state, account.kind.cli())
        .map_err(|()| {
            format!(
            "Account \"{name}\" already holds a seat in this topic. One account holds one seat \
             per topic: stop its running session here before starting it again."
        )
        })?;

    app.state::<crate::room::UsageBook>().begin_session(&topic.topic_id, &account.id);
    app.state::<crate::room_status::StatusBook>().0.lock().begin(&topic.topic_id, &account.id);

    // Where a Codex seat's rollout lives, and — on a resume — how long the file
    // already was before this launch. That length is where the reading starts,
    // so the panel shows what this run reports and not the last run's values
    // (#283). Taken before the spawn, while nothing of this run is in it yet.
    let rollout = if account.kind == AccountKind::CodexCli {
        app.path().home_dir().ok().map(|user_home| {
            let home = codex_home(&user_home, &account_env, &cwd);
            let resumed = launch_line
                .resumed_from
                .as_deref()
                .and_then(|id| mcp_config::codex::transcript(&home, id))
                .and_then(|path| {
                    let len = std::fs::metadata(&path).ok()?.len();
                    Some((path, len))
                });
            (home, resumed)
        })
    } else {
        None
    };

    // Register before spawn: reporters can arrive while the seat is Starting.
    let claude_nonce = if account.kind == AccountKind::ClaudeCode {
        app.path().home_dir().ok().map(|home| {
            let parent = launch_line.session_id.as_deref().or(launch_line.resumed_from.as_deref()).unwrap_or_default();
            let root = mcp_config::claude_limit::projects(&home, &cwd, &account_env);
            let login = mcp_config::claude_limit::login_file(&home, &root);
            let floor = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis() as i64).unwrap_or_default();
            app.state::<crate::claude_limit::ClaudeLimits>().configure(&app,
                &topic.topic_id, &account.id, parent, &name, root, login, floor)
        })
    } else { None };

    match launch(
        app.clone(),
        &room,
        pty_state,
        &account,
        &launch_line,
        &name,
        character,
        &others,
        &server_name,
        &room_url,
        port,
        &cwd,
        &topic.topic_id,
        unseen_history,
        &account_env,
        claude_nonce.as_deref(),
        cols,
        rows,
    ) {
        Ok(started) => {
            app.state::<crate::room_status::StatusBook>().0.lock().bind(&topic.topic_id, &account.id, &started.pty_id);
            // On the topic, so the next opening of it can resume this session.
            // Recorded after the spawn rather than before: an id written for a
            // launch that failed would be resumed into a session that was never
            // started.
            //
            // A failure here does not fail the launch. The session is running —
            // what is lost is the ability to resume it later, and the room's own
            // pull still stands for that topic (#115, decision 4C). It is said
            // on the same surface a failed append is said on, for the same
            // reason: a record that quietly stopped being kept still looks like
            // one.
            //
            // A launch with no id to record still puts its topic in the index.
            // The session stays in this topic whatever the screen opens next
            // (#141, decision 2), and a topic the list does not carry is a
            // running session nothing on the screen leads back to.
            //
            // An app-server seat's thread is known now (#299): a fresh one is
            // recorded at once, rather than at the first conversation.
            let fresh_thread = started.native_id.as_deref().filter(|_| launch_line.resumed_from.is_none());
            let recorded = match launch_line.session_id.as_deref().or(fresh_thread) {
                Some(session_id) => room_log::record_session(&app, &topic, &account.id, session_id),
                None => room_log::realize_topic(&app, &topic),
            };
            if let Err(err) = recorded {
                room_log::report(&app, err);
            }
            // The Codex seat's usage limit (#294) is put in the table before the
            // seat is held: a seat whose mark was left from a launch that ended
            // stopped (#312) starts stopped and asks at once. It asks the
            // app-server with the seat's own command, environment and
            // `CODEX_HOME`, so the account asked about is the seat's.
            let watched = rollout.map(|(home, resumed)| {
                let limiter = crate::codex_limit::Limiter {
                    app: app.clone(),
                    topic_id: topic.topic_id.clone(),
                    account_id: account.id.clone(),
                    pty_id: started.pty_id.clone(),
                    name: name.clone(),
                    asker: crate::codex_limit::Asker {
                        command: account.command.clone(),
                        env: account_env.clone(),
                        cwd: cwd.clone(),
                        home: home.clone(),
                    },
                };
                limiter.open();
                (limiter, home, resumed)
            });
            // The launch's own values, not the account's. The account may be
            // edited while this runs, and what is running would then be
            // reported as whatever was typed into the form afterwards.
            if let Some(nonce) = &claude_nonce {
                app.state::<crate::claude_limit::ClaudeLimits>().bind(&app,
                    &topic.topic_id, &account.id, nonce, &started.pty_id);
            }
            seats.hold(
                &account.id,
                RunningSession {
                    generation: String::new(),
                    launch_id: started.launch_id.clone(),
                    sidecar: Default::default(),
                    native_id: started.native_id.clone().or_else(|| launch_line.resumed_from.clone())
                        .or_else(|| if matches!(account.kind, AccountKind::ClaudeCode | AccountKind::Cli) { launch_line.session_id.clone() } else { None }),
                    pty_id: started.pty_id.clone(),
                    started_at: started.started_at.clone(),
                    // The line that ran, which on a resume is not the account's
                    // launch command at all.
                    command: launch_line.command.clone(),
                    cwd: project_cwd.to_string_lossy().to_string(),
                    // The topic read at the top of this launch, not the room's
                    // current one: the two are the same here, and reading the
                    // room again would make them the same only by luck.
                    topic_id: topic.topic_id.clone(),
                    // The line that ran, for the same reason the command is:
                    // this is the launch's own fact, and the seat is where it
                    // survives a reload of the screen (#127).
                    resumed_from: launch_line.resumed_from.clone(),
                },
            );
            // After the seat is held, since the seat is what the watcher reads
            // the native id off and what tells it the session has ended. The
            // same watcher drives the seat's usage limit.
            if let Some((limiter, home, resumed)) = watched {
                crate::codex_status::watch(limiter, home, resumed);
            }
            if let Some(nonce) = &claude_nonce {
                let launched = launch_line.session_id.as_deref().or(launch_line.resumed_from.as_deref());
                app.state::<crate::claude_limit::ClaudeLimits>().settle(&app, &topic, &account.id,
                    nonce, &started.pty_id, launched.unwrap_or_default());
                crate::claude_limit::watch(app.clone(), topic.topic_id.clone(),
                    account.id.clone(), nonce.clone(), started.pty_id.clone());
            }
            app.state::<crate::session_control::SessionControl>().seat_activated(
                &app,
                &topic.topic_id,
                &account.id,
                &started.pty_id,
                matches!(policy, LaunchPolicy::Ui)
                    && (claude_nonce.is_some()
                        || crate::codex_app_server::takes_prompt_turns(&app, &started.pty_id)),
            );
            Ok(started)
        }
        Err(err) => {
            // Nothing is running, so nothing holds the seat. Without this the
            // account would stay locked out by a launch that never happened.
            if let Some(nonce) = &claude_nonce {
                app.state::<crate::claude_limit::ClaudeLimits>().forget(&app, &topic.topic_id, &account.id, nonce);
            }
            seats.release(&topic.topic_id, &account.id);
            Err(err)
        }
    }
}

/// Write the registration and spawn the CLI, with the seat already claimed.
///
/// Split out so the seat has exactly one release point: every failure from here
/// down leaves the account seatless, and the caller does not have to remember
/// that at each `?`.
#[allow(clippy::too_many_arguments)]
fn launch(
    app: AppHandle,
    room: &RoomState,
    pty_state: tauri::State<PtyState>,
    account: &Account,
    // Command and arguments as resolved against the topic, so what is spawned
    // is what was checked.
    line: &LaunchLine,
    name: &str,
    character: Option<&str>,
    // The sibling registrations this session must not start, read from the
    // working directory before this function writes into it.
    others: &[String],
    // Keyed on the account id, so two accounts launched into one working
    // directory write two entries instead of overwriting each other's identity
    // (#40), and renaming an account does not move the key out from under the
    // session running on it (#53).
    server_name: &str,
    room_url: &str,
    // The port `room_url` names, as the caller read it. Read again here it
    // could be a different run's, and the status line's address on the line
    // would then point somewhere other than the room this session was
    // registered into.
    room_port: u16,
    cwd: &Path,
    // The topic this launch is going into, carried through so the answer names
    // the topic a failed resume would have to be undone on (#127).
    topic_id: &str,
    // Whether the topic already holds posts this session was not seated with,
    // decided by the caller against the line that resolved (#133).
    unseen_history: bool,
    // The account's environment, already opened by the caller (#163).
    account_env: &[(String, String)],
    claude_nonce: Option<&str>,
    cols: u16,
    rows: u16,
) -> Result<StartedSession, String> {
    let sidecar = resolve_sidecar()?;
    if account.kind == AccountKind::CodexCli && account.codex_app_server {
        return launch_codex_app_server(
            app,
            room,
            pty_state,
            account,
            line,
            name,
            character,
            server_name,
            room_url,
            cwd,
            topic_id,
            unseen_history,
            account_env,
            cols,
            rows,
            &sidecar,
        );
    }
    let registration = RoomRegistration {
        room_url,
        token: &room.token(),
        account_id: &account.id,
        room_id: topic_id,
        agent_name: name,
        agent_hue: account.hue,
        unseen_history,
        sidecar: &sidecar,
    };
    let mut not_registered = None;
    let mcp_config = if account.kind == AccountKind::CodexCli {
        let project_cwd = mcp_config::codex::effective_cwd(cwd, &account.args)?;
        // Before discovery: the project layer the hook is placed through is the
        // `.codex` folder this makes sure of. The room server is not written (#297).
        mcp_config::codex::prepare_project(&project_cwd)?;
        let hook_dir = codex_hook_dir(
            &app,
            &account.command,
            &account.args,
            cwd,
            account_env,
            &sidecar,
            false,
        )?;
        // The hook's command goes through a shell: its Node.js as a line word.
        // With no line word for it (a space or a name outside ASCII, and no 8.3
        // name on the volume) the seat still launches, without the hook (#701),
        // the way `status_command_beside` leaves the status line off.
        let hook_node = line_path(&sidecar.node).unwrap_or_else(|| sidecar.node.clone());
        let hooked = mcp_config::codex::register_session_hook(
            &hook_dir,
            &hook_node,
            &sidecar.beside("codex-session.mjs"),
        )?;
        let path = hook_dir.join(".codex/hooks.json");
        if hooked {
            codex_hook_dir(
                &app,
                &account.command,
                &account.args,
                cwd,
                account_env,
                &sidecar,
                true,
            )?;
        } else {
            // Said by the launch's own notice, in place of 登録済み, rather than
            // by an event the notice would replace a moment later (#731); and
            // kept in the app's log, where it can still be read once the
            // notice has gone.
            let reason = mcp_config::codex::session_hook_skip_reason(&sidecar.node);
            log_session_hook_skip(&app, topic_id, &account.id, &reason);
            not_registered = Some(reason);
        }
        path
    } else {
        register_sidecar(cwd, &registration)?
    };

    let started_at = crate::room::now_iso();
    // What this session reports about itself while it runs, addressed to this
    // seat's own path on the room's port: the address carries the topic and the
    // account, because the JSON the CLI hands its status line carries neither
    // (#155, decision 2). Absent leaves the panel's five values at `—`, and the
    // row's note never says 制限中, because that word is read off two of those
    // five (#161). It stops nothing else. Beside the sidecar this launch
    // resolved, not beside one a second walk found.
    let status = status_command_beside(&sidecar, room_port, topic_id, &account.id);
    // The same function the preview goes through, so what the form showed is
    // what spawns. Nothing is written for the settings: `--settings` takes the
    // JSON inline, and a file per account would grow the very directory this
    // account is sharing (#99).
    let composed = runtime_launch_args(
        &line.args,
        account.kind.cli(),
        server_name,
        character,
        others,
        status.as_ref(),
        &sidecar,
    )?;
    let (composed, output_style) = if account.kind == AccountKind::CodexCli {
        let launch = codex_character_args(&app, &line.command, &line.args, cwd, account_env, &sidecar, character, account.codex_output_style, composed)?;
        (launch.preview.args, launch.output_style)
    } else { (composed, None) };
    // The id goes in last, over the whole line. The account's own options may
    // name where it goes and the CLI's conventions may have put it there too
    // (#156), and one pass over the composed line fills both — filling either
    // half earlier leaves the other half handing the CLI the placeholder as a
    // literal. Exactly one of the two ids is set: a fresh launch mints one, a
    // resume carries the one it is going back into.
    let composed = match line.session_id.as_deref().or(line.resumed_from.as_deref()) {
        Some(session_id) => substitute_session_id(&composed, session_id),
        None => composed,
    };
    // The account's variables first and the app's own last. The app's cannot
    // be overridden by an account in any case — a name it sets is refused when
    // the field is saved (`config::seal_account_env`) — so the order is only
    // what would hold if that refusal were ever bypassed: the app's values win
    // (`APP_LAUNCH_ENV`).
    let mut env: Vec<(&str, String)> = account_env
        .iter()
        .filter(|(key, _)| !key.eq_ignore_ascii_case(mcp_config::codex::OUTPUT_STYLE_ENV))
        .map(|(key, value)| (key.as_str(), value.clone()))
        .collect();
    if let Some(selected) = output_style {
        env.push((mcp_config::codex::OUTPUT_STYLE_ENV, selected));
    }
    // The token the status-line script presents, in the environment rather
    // than on the line: the line is drawn on screen, and the token is what
    // makes the room this room (#155).
    env.push((ROOM_TOKEN_ENV, room.token()));
    env.push((mcp_config::claude_limit::LAUNCH_ENV, claude_nonce.unwrap_or_default().to_string()));
    env.push((mcp_config::claude_notice::OWNER_ENV, mcp_config::claude_notice::owner(claude_nonce, &line.args, status.is_some()).into()));
    // The account this CLI is launched as, on the process and not in the
    // registration (#208). The sidecar holds it against its own entry's
    // account and stays out of the room when they differ: a CLI that read a
    // shared `.mcp.json` after another launch had added an entry its
    // `disabledMcpjsonServers` could not name starts that entry's sidecar too,
    // and without this it would take a seat under the other account's id.
    env.push((mcp_config::session_control::CAPABILITY_ENV, app.state::<RoomSeats>().generation_of(topic_id, &account.id).ok_or("Launch control capability unavailable")?));
    env.push((LAUNCHED_AS_ENV, account.id.clone()));
    env.push(("PULLCEPT_ACCOUNT_NAME", account.name.trim().to_string()));
    // The topic this CLI is launched into, beside the account (#264). The
    // token is the address's and does not tell topics apart, and one account
    // can hold several registrations at once, so something reading only this
    // process's environment needs both to pick its own. The same id the
    // registration above carries under the same name.
    env.push((ROOM_ID_ENV, topic_id.to_string()));
    env.push((mcp_config::codex::LAUNCH_ROOM_ENV, topic_id.to_string()));
    let launch_id =
        (account.kind == AccountKind::CodexCli).then(|| uuid::Uuid::new_v4().to_string());
    if let Some(id) = &launch_id {
        env.push((mcp_config::codex::LAUNCH_ID_ENV, id.clone()));
        env.push((mcp_config::codex::admission::REQUIRED_ENV, "1".into()));
        env.push((
            mcp_config::codex::NATIVE_URL_ENV,
            format!(
                "http://127.0.0.1:{room_port}{}",
                mcp_config::codex::NATIVE_PATH
            ),
        ));
        env.push(("PULLCEPT_ROOM_URL", room_url.to_string()));
        env.push(("PULLCEPT_AGENT_NAME", name.to_string()));
        env.push(("PULLCEPT_ACCOUNT_ID", account.id.clone()));
        env.push((
            "PULLCEPT_AGENT_HUE",
            account.hue.map(|h| format!("{h:.1}")).unwrap_or_default(),
        ));
        env.push((
            "PULLCEPT_UNSEEN_HISTORY",
            if unseen_history { "1" } else { "0" }.into(),
        ));
    }
    if launch_id.is_none() {
        // A Claude launch must not inherit a host shell's Codex admission.
        env.push((mcp_config::codex::LAUNCH_ID_ENV, String::new()));
        env.push((mcp_config::codex::admission::REQUIRED_ENV, "0".into()));
    }
    let pty_id = pty::spawn_pty_with_env(
        app,
        pty_state,
        line.command.clone(),
        composed,
        &env,
        cols,
        rows,
        Some(cwd.to_string_lossy().to_string()),
        account.kind == AccountKind::CodexCli,
    )?;

    Ok(StartedSession {
        launch_id,
        native_id: None,
        pty_id,
        mcp_config: mcp_config::plain_path(&mcp_config).to_string_lossy().to_string(),
        not_registered,
        started_at,
        topic_id: topic_id.to_string(),
        resumed_from: line.resumed_from.clone(),
        dropped_resume: line.dropped_resume.clone(),
    })
}

/// One line of `logs/codex-session-hook.log` (#731), written whole in one
/// call. A failure to open or write is dropped, as the probe's is
/// (`room_log::open_probe`): the log observes.
fn log_session_hook_skip(app: &AppHandle, topic_id: &str, account_id: &str, reason: &str) {
    use std::io::Write;
    if let Some(mut file) = room_log::open_probe(app, mcp_config::codex::SESSION_HOOK_LOG_FILE) {
        let line = mcp_config::codex::session_hook_log_line(topic_id, account_id, &crate::room::now_iso(), reason);
        let _ = file.write_all(format!("{line}\n").as_bytes());
    }
}

/// The account's options, each in its place (#299).
fn codex_plan(account: &Account, character: Option<&str>, project_cwd: &Path, style_home: &Path) -> Result<mcp_config::codex::app_server::Plan, String> {
    let options = if account.codex_output_style != Some(false) && (account.codex_output_style == Some(true) || character.is_some_and(|c| !c.trim().is_empty())) {
        mcp_config::codex::style_setup::scoped_options(&account.args, project_cwd, style_home)?
    } else { mcp_config::codex::transport_options(&account.args)? };
    mcp_config::codex::app_server::plan(&options)
}

/// What a shared server is started with, and the key two seats share it by.
struct SharedProcess {
    args: Vec<String>,
    env: Vec<(String, String)>,
    key: String,
    /// The options that go to the thread instead of the server.
    thread_config: serde_json::Value,
}

/// One composition for the launch and for the look before a restart (#836):
/// the two must never disagree about whether the settings match.
fn shared_process(account: &Account, plan: &mcp_config::codex::app_server::Plan, home: &Path, db: &Path, account_env: &[(String, String)], digest: &str) -> Result<SharedProcess, String> {
    use mcp_config::codex::app_server;
    let (process, thread_config) = app_server::shared_options(plan)?;
    let mut args = app_server::shared_server_args(process, digest);
    mcp_config::codex::remote::isolate(&mut args, db)?;
    let mut effective: std::collections::BTreeMap<String,String> = std::env::vars().map(|(k,v)|(k.to_ascii_uppercase(),v)).collect();
    for (k,v) in account_env { effective.insert(k.to_ascii_uppercase(),v.clone()); }
    effective.retain(|k,_| !k.starts_with("PULLCEPT_") && k != mcp_config::codex::OUTPUT_STYLE_ENV);
    effective.insert("CODEX_HOME".into(),home.to_string_lossy().into_owned());
    let env: Vec<_> = effective.into_iter().collect();
    // Hash in memory; neither env values nor auth contents are logged.
    let key = mcp_config::codex::remote::process_key(&account.command,&args,&env)?;
    Ok(SharedProcess { args, env, key, thread_config })
}

/// A Codex seat through its own app-server (#299): the server first, with the
/// room on its line and the thread ready, then the real TUI attached to it.
///
/// Nothing is registered in the project: no room entry (#297) and no
/// `codex-session.mjs` hook — the thread id comes from `thread/start`, and
/// the server's environment carries no `PULLCEPT_NATIVE_URL`, so a
/// registration an earlier launch left in `hooks.json` exits without a post.
/// One whose files are gone would fail instead, and is taken out (#795).
#[allow(clippy::too_many_arguments)]
fn launch_codex_app_server(
    app: AppHandle,
    room: &RoomState,
    pty_state: tauri::State<PtyState>,
    account: &Account,
    line: &LaunchLine,
    name: &str,
    character: Option<&str>,
    server_name: &str,
    room_url: &str,
    cwd: &Path,
    topic_id: &str,
    unseen_history: bool,
    account_env: &[(String, String)],
    cols: u16,
    rows: u16,
    sidecar: &Sidecar,
) -> Result<StartedSession, String> {
    use mcp_config::codex::app_server;
    let style_home = mcp_config::codex::style_setup::codex_home(cwd, account_env)?;
    let shared_identity = if account.codex_remote_control { mcp_config::codex::remote::auth_identity(&style_home).ok().flatten() } else { None };
    let auth_home=std::fs::canonicalize(&style_home).unwrap_or(style_home.clone());
    // Preserve #426's failure boundary: validate DB/journal length before
    // project discovery or launching any native helper.
    let remote_sqlite_home=if account.codex_remote_control {
        let root=app.path().app_data_dir().map_err(|_| "席の保存先が見つかりません。")?;
        Some(if let Some(identity)=shared_identity.as_deref() { mcp_config::codex::remote::shared_sqlite_home(&root,&auth_home,identity)? } else { mcp_config::codex::remote::sqlite_home(&root,topic_id,&account.id)? })
    } else {None};
    let project_cwd = mcp_config::codex::effective_cwd(cwd, &account.args)?;
    // The `.codex` folder native discovery lists a project layer for, and the
    // removal of what builds before #297 left in it.
    mcp_config::codex::prepare_project(&project_cwd)?;
    // Before `codex_delivery` lists the hooks. The hook is not this seat's, so
    // failing to take it out does not stop the launch (#795).
    let _ = mcp_config::codex::remove_stale_session_hook(&project_cwd, &style_home);
    let plan = codex_plan(account, character, &project_cwd, &style_home)?;
    let delivery = codex_delivery(&app, &account.command, &account.args, cwd, account_env, sidecar, character, server_name, account.codex_output_style)?;
    let launch_id = uuid::Uuid::new_v4().to_string();
    let token = crate::codex_app_server::new_token();
    let mut server_args = app_server::server_args(
        &plan,
        server_name,
        sidecar,
        &delivery.hook_keys,
        &crate::codex_app_server::token_sha256(&token),
    )?;
    mcp_config::codex::check_command_length(&account.command, &server_args)?;

    // The server is the process that starts MCP servers and runs hooks, so
    // the room's variables are its, the way they were the CLI's. The account's
    // first and the app's last (`APP_LAUNCH_ENV`).
    let mut server_env: Vec<(String, String)> = account_env
        .iter()
        .filter(|(key, _)| !key.eq_ignore_ascii_case(mcp_config::codex::OUTPUT_STYLE_ENV))
        .cloned()
        .collect();
    server_env.extend(
        [
            (mcp_config::session_control::CAPABILITY_ENV, app.state::<RoomSeats>().generation_of(topic_id, &account.id).ok_or("Launch control capability unavailable")?),
            (mcp_config::codex::LAUNCH_ID_ENV, launch_id.clone()),
            (mcp_config::codex::admission::REQUIRED_ENV, "1".into()),
            (ROOM_TOKEN_ENV, room.token()),
            (LAUNCHED_AS_ENV, account.id.clone()),
            (ROOM_ID_ENV, topic_id.to_string()),
            (mcp_config::codex::LAUNCH_ROOM_ENV, topic_id.to_string()),
            ("PULLCEPT_ROOM_URL", room_url.to_string()),
            ("PULLCEPT_AGENT_NAME", name.to_string()),
            ("PULLCEPT_ACCOUNT_NAME", account.name.trim().to_string()),
            ("PULLCEPT_ACCOUNT_ID", account.id.clone()),
            ("PULLCEPT_AGENT_HUE", account.hue.map(|h| format!("{h:.1}")).unwrap_or_default()),
            ("PULLCEPT_UNSEEN_HISTORY", if unseen_history { "1" } else { "0" }.into()),
        ]
        .map(|(key, value)| (key.to_string(), value)),
    );

    let mut shared_key = None;
    let mut shared_home = None;
    let mut remote_notice = None;
    let mut thread_config = serde_json::json!({});
    let mut credential = None;
    let mut process_cwd = cwd.to_path_buf();
    if account.codex_remote_control && shared_identity.is_some() {
        use std::collections::BTreeMap;
        let root = app.path().app_data_dir().map_err(|_| "共通接続の保存先が見つかりません。")?;
        let home = auth_home.clone();
        shared_home = Some(home.to_string_lossy().into_owned());
        let db = remote_sqlite_home.as_ref().ok_or("共通接続の保存先がありません。")?;
        std::fs::create_dir_all(&db).map_err(|_| "共通接続の保存先を作れません。")?;
        process_cwd = root.join("codex-shared-runtime");
        std::fs::create_dir_all(&process_cwd).map_err(|_| "共通接続の作業先を作れません。")?;
        let process = shared_process(account, &plan, &home, db, account_env, &crate::codex_app_server::token_sha256(&token))?;
        thread_config = process.thread_config;
        server_args = process.args;
        // Only room identity enters this disposable, single-use bootstrap.
        // Native records its path in config, never the room credentials.
        let secrets: BTreeMap<_,_> = server_env.iter().filter(|(key,_)| mcp_config::codex::SIDECAR_ENV.iter().any(|k| key.eq_ignore_ascii_case(k))).cloned().collect();
        let path = process_cwd.join(format!("seat-{}.json",uuid::Uuid::new_v4()));
        credential=Some(std::sync::Arc::new(crate::codex_app_server::CredentialFile::create(path.clone(),&serde_json::json!(secrets))?));
        let bootstrap = sidecar.beside("shared-seat.mjs");
        if !bootstrap.is_file() { return Err("共有接続の起動補助がありません。Pullcept を更新してください。".into()); }
        app_server::shared_room_config(&mut thread_config, server_name, &bootstrap, &path, sidecar, &delivery.hook_keys);
        server_env = process.env;
        shared_key = Some(process.key);
        mcp_config::codex::check_command_length(&account.command, &server_args)?;
    }
    if account.codex_remote_control && shared_key.is_none() {
        let db=remote_sqlite_home.as_ref().ok_or("席の保存先がありません。")?;
        std::fs::create_dir_all(&db).map_err(|_| "席の保存先を作れません。")?;
        mcp_config::codex::remote::isolate(&mut server_args,&db)?;
        remote_notice=Some("共通接続を利用できるログイン識別子を確認できないため、従来の席別接続を使っています。keyring のみのログインなどは共通接続の対象外です。");
    }

    let on_spawn = |child| app.state::<RoomSeats>().starting_sidecar(topic_id, &account.id, &launch_id, child);
    let started = crate::codex_app_server::start(&app, crate::codex_app_server::Request {
        shared_key, shared_home, shared_identity, thread_config, credential, remote_notice,
        on_spawn: Some(&on_spawn),
        command: &account.command,
        server_args,
        cwd: &process_cwd,
        thread_cwd: &project_cwd,
        env: server_env,
        instructions: delivery.instructions.as_deref(),
        hook_keys: &delivery.hook_keys,
        settings: &plan.thread,
        resume: line.resumed_from.as_deref(),
        token: &token,
        remote_enabled: account.codex_remote_control,
    })?;

    let started_at = crate::room::now_iso();
    let tui = app_server::tui_args(&plan, &started.thread_id, &started.url);
    // The terminal holds the token, by name on its line and by value only in
    // its environment.
    let mut env: Vec<(&str, String)> = account_env
        .iter()
        .filter(|(key, _)| !key.eq_ignore_ascii_case(mcp_config::codex::OUTPUT_STYLE_ENV))
        .map(|(key, value)| (key.as_str(), value.clone()))
        .collect();
    env.push((app_server::REMOTE_TOKEN_ENV, token));
    let spawned = pty::spawn_pty_with_env(
        app.clone(),
        pty_state,
        line.command.clone(),
        tui,
        &env,
        cols,
        rows,
        Some(cwd.to_string_lossy().to_string()),
        true,
    );
    let pty_id = match spawned {
        Ok(pty_id) => pty_id,
        Err(err) => {
            started.abandon();
            return Err(err);
        }
    };
    let thread_id = started.thread_id.clone();
    let url = started.url.clone();
    app.state::<crate::room_status::StatusBook>().0.lock().bind(topic_id, &account.id, &pty_id);
    started.adopt(&app, &pty_id, topic_id, &account.id);
    Ok(StartedSession {
        launch_id: Some(launch_id),
        native_id: Some(thread_id),
        pty_id,
        mcp_config: format!("Codex app-server {url}"),
        not_registered: None,
        started_at,
        topic_id: topic_id.to_string(),
        resumed_from: line.resumed_from.clone(),
        dropped_resume: line.dropped_resume.clone(),
    })
}

#[cfg(all(test, windows))]
mod sibling_requirements_tests {
    use super::*;
    use crate::codex_requirement_tests::{Scratch, TestApp};
    use serde_json::{json, Value};

    /// Another account's room registration, as a shared directory holds it.
    const SIBLING: &str = "pullcept-room-other-0badc0de";

    fn shared_dir(scratch: &Scratch) -> PathBuf {
        let dir = scratch.path().join("shared");
        std::fs::create_dir_all(&dir).unwrap();
        let config = json!({"mcpServers": {SIBLING: {"command": "node", "args": [], "env": {}}}});
        std::fs::write(dir.join(".mcp.json"), config.to_string()).unwrap();
        dir
    }

    fn account(dir: &Path, args: &[&str], character: Option<&str>) -> Account {
        serde_json::from_value(json!({
            "id": "seat", "name": "Seat", "command": "unused-fixture-cli", "args": args,
            "kind": "claude_code", "cwd": dir, "character": character,
        }))
        .unwrap()
    }

    fn settings(args: &[String]) -> Option<Value> {
        let at = args.iter().position(|arg| arg == "--settings")?;
        Some(serde_json::from_str(&args[at + 1]).unwrap())
    }

    fn started(app: &AppHandle, account: Account, topic: &str) -> Result<StartedSession, String> {
        start_session_with_policy(
            app.clone(), app.state::<RoomState>(), app.state::<PtyState>(),
            app.state::<RoomSeats>(), account, topic.into(), 80, 24, LaunchPolicy::Ui,
        )
    }

    /// sibling-registrations R-5: options with their own `--settings` are
    /// refused, never doubled, when a character or a sibling registration needs
    /// the flag, and the refusal says which of the two it is.
    #[test]
    fn a_launch_with_its_own_settings_is_refused_for_the_reason_that_needs_the_flag() {
        let scratch = Scratch::new();
        let app = TestApp::new();
        let app = app.handle();
        let room = app.state::<RoomState>().inner().clone();
        let topic = room.topic().topic_id;
        tauri::async_runtime::block_on(crate::room::start(app.clone(), room)).unwrap();
        let dir = shared_dir(&scratch);
        let written = std::fs::read(dir.join(".mcp.json")).unwrap();
        let own = ["--settings", r#"{"model":"x"}"#];

        let Err(sibling) = started(app, account(&dir, &own, None), &topic) else {
            panic!("a sibling registration with --settings must be refused");
        };
        assert_eq!(
            sibling,
            "Account \"Seat\" passes --settings in its launch options, and its working \
             directory holds another account's room registration that this session has to \
             keep from starting. Both name the same setting. Remove the --settings, or give \
             this account a working directory of its own."
        );
        let Err(character) = started(app, account(&dir, &own, Some("style")), &topic) else {
            panic!("a character with --settings must be refused");
        };
        assert_eq!(
            character,
            "Account \"Seat\" declares a character and also passes --settings in its \
             launch options. Both name the same setting. Clear one of them."
        );
        assert_eq!(std::fs::read(dir.join(".mcp.json")).unwrap(), written);
        assert!(app.state::<RoomSeats>().seated(&app.state::<PtyState>()).is_empty());
    }

    /// sibling-registrations R-6: the line the account form shows names the
    /// same siblings the launch does, read from the directory the form's
    /// working directory points at, and names none where no `.mcp.json` reads.
    #[test]
    fn the_shown_line_names_the_siblings_of_the_directory_in_the_form() {
        let scratch = Scratch::new();
        let app = TestApp::new();
        let app = app.handle();
        let room = app.state::<RoomState>().inner().clone();
        let topic = room.topic().topic_id;
        tauri::async_runtime::block_on(crate::room::start(app.clone(), room)).unwrap();
        let shown = |cwd: &Path| {
            tauri::async_runtime::block_on(preview_launch_args(
                app.clone(), app.state::<RoomState>(), Vec::new(), "seat".into(),
                AccountKind::ClaudeCode, Some(topic.clone()), None,
                Some(cwd.to_string_lossy().into()), None, None, None, None, None,
            ))
            .unwrap()
            .args
        };
        let shared = shared_dir(&scratch);
        let named = settings(&shown(&shared)).expect("the shown line carries settings");
        assert_eq!(named["disabledMcpjsonServers"], json!([SIBLING]));
        assert_eq!(named["enabledMcpjsonServers"], json!([server_name_for("seat", &topic)]));

        let empty = scratch.path().join("empty");
        std::fs::create_dir_all(&empty).unwrap();
        let broken = scratch.path().join("broken");
        std::fs::create_dir_all(&broken).unwrap();
        std::fs::write(broken.join(".mcp.json"), "{ not json").unwrap();
        for dir in [empty, broken] {
            let line = settings(&shown(&dir)).expect("the shown line carries settings");
            assert!(line.get("disabledMcpjsonServers").is_none(), "{dir:?}: {line}");
        }
    }
}

#[cfg(all(test, windows))]
mod resume_requirements_tests {
    use super::*;
    use crate::codex_requirement_tests::{Scratch, TestApp};
    use serde_json::json;

    fn codex(home: &Path, cwd: &Path) -> Account {
        let sealed = account_env::seal(home.to_str().unwrap()).unwrap();
        serde_json::from_value(json!({
            "id": "luna", "name": "Luna", "command": "codex", "args": [], "kind": "codex_cli",
            "cwd": cwd, "env": [{"name": "CODEX_HOME", "sealed": sealed}],
        }))
        .unwrap()
    }

    /// topics R-3 (#673): a recorded session is resumed only when its
    /// conversation file is where the CLI keeps it. A record whose file is
    /// missing is taken off at the launch, which starts the usual way; a kind
    /// that cannot say where its files are keeps the record and resumes.
    #[test]
    fn a_launch_resumes_only_a_conversation_that_is_there_and_drops_a_record_that_is_not() {
        let scratch = Scratch::new();
        let app = TestApp::new();
        let app = app.handle();
        let topic = app.state::<RoomState>().topic();
        let home = scratch.path().join("codex-home");
        let cwd = scratch.path();
        let account = codex(&home, cwd);

        // The file is there: the resume line, and the record stands.
        let there = uuid::Uuid::new_v4().to_string();
        let day = home.join("sessions").join("2026").join("12").join("10");
        std::fs::create_dir_all(&day).unwrap();
        std::fs::write(day.join(format!("rollout-2026-12-10T00-00-00-{there}.jsonl")), "{}\n").unwrap();
        room_log::record_session(app, &topic, "luna", &there).unwrap();
        let line = resolve_launch(app, &account, &topic, cwd, &LaunchPolicy::Ui).unwrap();
        assert_eq!(line.resumed_from.as_deref(), Some(there.as_str()));
        assert_eq!(line.dropped_resume, None);
        assert_eq!(room_log::session_of(app, &topic.topic_id, "luna").as_deref(), Some(there.as_str()));

        // The file is gone: a usual launch, and the record is taken off then.
        let gone = uuid::Uuid::new_v4().to_string();
        room_log::record_session(app, &topic, "luna", &gone).unwrap();
        let line = resolve_launch(app, &account, &topic, cwd, &LaunchPolicy::Ui).unwrap();
        assert_eq!(line.resumed_from, None);
        assert_eq!(line.dropped_resume.as_deref(), Some(gone.as_str()));
        assert_eq!(room_log::session_of(app, &topic.topic_id, "luna"), None);

        // A generic CLI cannot say where its conversations are: kept, and resumed.
        let generic: Account = serde_json::from_value(json!({
            "id": "tool", "name": "Tool", "command": "tool", "args": [], "kind": "cli", "cwd": cwd,
            "resume_command": "tool --resume {session_id}",
        }))
        .unwrap();
        let kept = uuid::Uuid::new_v4().to_string();
        room_log::record_session(app, &topic, "tool", &kept).unwrap();
        let line = resolve_launch(app, &generic, &topic, cwd, &LaunchPolicy::Ui).unwrap();
        assert_eq!(line.resumed_from.as_deref(), Some(kept.as_str()));
        assert_eq!(line.dropped_resume, None);
        assert_eq!(room_log::session_of(app, &topic.topic_id, "tool").as_deref(), Some(kept.as_str()));
    }
}

#[cfg(all(test, windows))]
mod seat_requirements_tests {
    use super::*;

    /// account-seats R-2 and R-4: the check and the claim are one step, so of
    /// launches arriving together one alone gets the seat, and a seat whose
    /// terminal is not up yet is listed as a seat with no terminal.
    #[test]
    fn launches_arriving_together_get_one_seat_and_a_starting_seat_is_listed() {
        for _ in 0..200 {
            let seats = RoomSeats::new();
            let ptys = PtyState::new();
            let gate = std::sync::Barrier::new(8);
            let won = std::thread::scope(|scope| {
                let launches: Vec<_> = (0..8)
                    .map(|_| scope.spawn(|| {
                        gate.wait();
                        seats.claim("topic", "seat", &ptys, None).is_ok()
                    }))
                    .collect();
                launches.into_iter().map(|one| one.join().unwrap()).filter(|won| *won).count()
            });
            assert_eq!(won, 1);
            let listed = seats.seated(&ptys);
            assert_eq!(listed.len(), 1);
            assert_eq!((listed[0].topic_id.as_str(), listed[0].account_id.as_str()), ("topic", "seat"));
            assert!(listed[0].session.is_none());
            assert!(seats.claim("another-topic", "seat", &ptys, None).is_ok());
        }
    }

    /// launch-field-check R-5: what the form is told of each field is what the
    /// launch does with it, one field at a time.
    #[test]
    fn the_form_is_told_of_the_one_field_the_line_cannot_carry() {
        let report = |fields: [&str; 4]| {
            let [character, options, command, resume] = fields.map(str::to_string);
            let said = launch_field_report(Some(character), options, command, Some(resume), Some(AccountKind::Cli), None);
            [said.character, said.options, said.command, said.resume]
        };
        let plain = ["character_Lin", "--model opus", "C:/Program Files/cli.exe", "cli --resume {session_id}"];
        assert_eq!(report(plain), [true; 4]);
        assert_eq!(report(["", "", "cli", ""]), [true; 4]);
        for at in 0..4 {
            for hazard in ["&", "|", "<", ">", "^", "(", ")"] {
                let mut fields = plain;
                let written = format!("{}{hazard}x", plain[at]);
                fields[at] = &written;
                let mut expected = [true; 4];
                expected[at] = false;
                assert_eq!(report(fields), expected, "{fields:?}");
            }
        }
    }

    /// claude-status-line R-3: a path no line word can be made of goes on the
    /// line as its Windows short name, which is the same file.
    #[test]
    fn a_path_with_a_space_goes_on_the_line_as_its_short_name() {
        let long = PathBuf::from(std::env::var_os("ProgramFiles").unwrap());
        assert!(mcp_config::line_word(&long).is_none(), "{long:?}");
        let short = line_path(&long).expect("the system drive keeps 8.3 names");
        let word = mcp_config::line_word(&short).unwrap();
        assert!(word.contains('~') && !word.contains(' '), "{word}");
        assert_eq!(std::fs::canonicalize(&short).unwrap(), std::fs::canonicalize(&long).unwrap());
        let plain = PathBuf::from("C:/Windows/System32");
        assert_eq!(line_path(&plain), Some(plain));
    }
}
