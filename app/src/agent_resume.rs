//! Claude Code sessions come back after a reboot. Core restarts a lost
//! terminal's program when that program said how to resume it (OSC 7577).
//! Claude Code doesn't say, so this module says it for Claude.
//!
//! At start the app puts a SessionStart hook into Claude Code's own
//! settings.json. The hook runs `herdr-app agent-hook`, which reports
//! `claude --resume <session>` on Claude's terminal, in Claude's name. Core
//! drops the report by itself when that Claude process ends while the
//! terminal lives, so quitting Claude needs no hook.

use base64::Engine as _;
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};
use std::path::PathBuf;

/// The hook's one argument; also how our entries are told from the person's.
pub const COMMAND: &str = "agent-hook";
const EVENT: &str = "SessionStart";

/// The program resume report for the Claude process `pid` (OSC 7577: pairs
/// joined by `:`, ending in a SHA-256 over the rest and the terminal's token).
fn report(event: &Value, pid: u32, time: u64, token: &str) -> Option<String> {
    let id = event["session_id"].as_str().filter(|id| !id.is_empty() && !id.starts_with('-'))?;
    let encode = |s: &str| base64::engine::general_purpose::STANDARD.encode(s);
    let argv = ["claude", "--resume", id].map(encode).join(",");
    let cwd = event["cwd"].as_str().map(|cwd| format!(":cwd={}", encode(cwd))).unwrap_or_default();
    let body = format!("pid={pid}:time={time}:argv={argv}{cwd}");
    let mac = Sha256::digest(format!("{body}:{token}")).iter().map(|b| format!("{b:02x}")).collect::<String>();
    Some(format!("\x1b]7577;{body}:mac={mac}\x1b\\"))
}

/// `herdr-app agent-hook`: Claude Code tells us about a session on stdin.
/// Never fails the session: outside a Herdr terminal there is nothing to do.
pub fn hook() {
    let env = |name| std::env::var(name).ok();
    // `claude -p` and SDK runs are not the agent the person sees in the terminal.
    if env("CLAUDE_CODE_ENTRYPOINT").is_some_and(|e| e != "cli") {
        return;
    }
    let (Some(token), Some(pid)) = (env("OSC7577_TOKEN"), env("CLAUDE_PID").and_then(|p| p.parse().ok())) else { return };
    let Ok(event) = serde_json::from_reader::<_, Value>(std::io::stdin()) else { return };
    let time = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs();
    if let Some(report) = report(&event, pid, time, &token) {
        let _ = write_to_terminal_of(pid, report.as_bytes());
    }
}

/// Claude Code gives hooks no terminal of their own: find the one Claude has.
#[cfg(unix)]
fn write_to_terminal_of(pid: u32, bytes: &[u8]) -> std::io::Result<()> {
    let ps = std::process::Command::new("ps").args(["-o", "tty=", "-p", &pid.to_string()]).output()?;
    let tty = String::from_utf8_lossy(&ps.stdout).trim().to_owned();
    std::io::Write::write_all(&mut std::fs::OpenOptions::new().write(true).open(PathBuf::from("/dev").join(tty))?, bytes)
}

#[cfg(windows)]
fn write_to_terminal_of(pid: u32, bytes: &[u8]) -> std::io::Result<()> {
    use windows_sys::Win32::System::Console::{AttachConsole, ENABLE_PROCESSED_OUTPUT, ENABLE_VIRTUAL_TERMINAL_PROCESSING, FreeConsole, GetConsoleMode, SetConsoleMode};
    use std::os::windows::io::AsRawHandle as _;
    unsafe { FreeConsole() };
    if unsafe { AttachConsole(pid) } == 0 {
        return Err(std::io::Error::last_os_error());
    }
    let mut console = std::fs::OpenOptions::new().read(true).write(true).open("CONOUT$")?;
    let handle = console.as_raw_handle();
    // Escape sequences pass through only in this mode; Claude normally has it on.
    let mut mode = 0;
    unsafe {
        if GetConsoleMode(handle, &mut mode) != 0 {
            SetConsoleMode(handle, mode | ENABLE_PROCESSED_OUTPUT | ENABLE_VIRTUAL_TERMINAL_PROCESSING);
        }
    }
    std::io::Write::write_all(&mut console, bytes)
}

fn claude_settings() -> PathBuf {
    let dir = std::env::var_os("CLAUDE_CONFIG_DIR").filter(|d| !d.is_empty()).map(PathBuf::from);
    dir.unwrap_or_else(|| crate::mods::home().join(".claude")).join("settings.json")
}

/// Installs the hook, points it at this copy of the app, or (off) removes it.
/// Leaves Claude Code's settings alone when it isn't installed or they can't be read.
pub fn sync(on: bool) {
    let path = claude_settings();
    let result = (|| -> Result<(), String> {
        if !path.parent().is_some_and(|dir| dir.is_dir()) {
            return Ok(());
        }
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => "{}".into(),
            Err(e) => return Err(e.to_string()),
        };
        let before: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        // macOS runs a quarantined app from a random path that is gone next time.
        if exe.components().any(|c| c.as_os_str() == "AppTranslocation") {
            return Err("macOS runs Herdr from a temporary place; clear its quarantine first".into());
        }
        let after = with_hook(&before, on.then(|| exe.to_string_lossy().into_owned()).as_deref())?;
        if after == before {
            return Ok(());
        }
        let text = serde_json::to_string_pretty(&after).map_err(|e| e.to_string())? + "\n";
        crate::persist::write_atomic(&path, text).map_err(|e| e.to_string())
    })();
    if let Err(e) = result {
        tracing::warn!("cannot set up agent resume in {}: {e}", path.display());
    }
}

/// Claude Code's settings with exactly our hook for `exe`, or without it.
fn with_hook(settings: &Value, exe: Option<&str>) -> Result<Value, String> {
    let mut out = settings.clone();
    let root = out.as_object_mut().ok_or("not a JSON object")?;
    if exe.is_none() && root.get("hooks").and_then(|h| h.get(EVENT)).is_none() {
        return Ok(out);
    }
    let hooks = root.entry("hooks").or_insert_with(|| json!({})).as_object_mut().ok_or("hooks is not an object")?;
    let groups = hooks.entry(EVENT).or_insert_with(|| json!([])).as_array_mut().ok_or("a hook event is not a list")?;
    let ours = |h: &Value| h["args"] == json!([COMMAND]);
    let want = exe.map(|exe| json!({"hooks": [{"type": "command", "command": exe, "args": [COMMAND], "timeout": 10}]}));
    if want.as_ref().is_none_or(|w| !groups.contains(w)) {
        groups.retain(|g| !g["hooks"].as_array().is_some_and(|hs| !hs.is_empty() && hs.iter().all(ours)));
        groups.extend(want);
    }
    if groups.is_empty() {
        hooks.shift_remove(EVENT);
    }
    if hooks.is_empty() {
        root.shift_remove("hooks");
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_report_is_the_published_format() {
        // The specification's own token and clock; core checks reports with the same rule.
        let event = json!({"session_id": "53231f3f-316b", "cwd": "/home/user"});
        let report = report(&event, 74877, 1795543200, "dummy-token-replace-me").unwrap();
        let body = report.strip_prefix("\x1b]7577;").unwrap().strip_suffix("\x1b\\").unwrap();
        let (fields, mac) = body.split_once(":mac=").unwrap();
        assert_eq!(fields, "pid=74877:time=1795543200:argv=Y2xhdWRl,LS1yZXN1bWU=,NTMyMzFmM2YtMzE2Yg==:cwd=L2hvbWUvdXNlcg==");
        assert_eq!(mac.len(), 64);
    }

    #[test]
    fn a_session_id_that_reads_as_an_option_is_not_reported() {
        for bad in ["", "--help"] {
            assert_eq!(report(&json!({"session_id": bad}), 1, 1, "t"), None, "{bad:?}");
        }
        assert_eq!(report(&json!({}), 1, 1, "t"), None);
    }

    #[test]
    fn the_hook_goes_in_once_follows_the_app_and_comes_out_clean() {
        let person = json!({"model": "opus", "hooks": {"SessionStart": [{"matcher": "startup", "hooks": [{"type": "command", "command": "mine"}]}]}, "z": 1});
        let first = with_hook(&person, Some("/a/herdr-app")).unwrap();
        assert_eq!(first["hooks"]["SessionStart"][0], person["hooks"]["SessionStart"][0], "theirs is untouched");
        assert_eq!(first["hooks"]["SessionStart"][1]["hooks"][0]["command"], "/a/herdr-app");
        assert_eq!(with_hook(&first, Some("/a/herdr-app")).unwrap(), first);
        let moved = with_hook(&first, Some("/b/herdr-app")).unwrap();
        assert_eq!(moved["hooks"]["SessionStart"].as_array().unwrap().len(), 2);
        assert!(!moved.to_string().contains("/a/herdr-app"));
        assert_eq!(with_hook(&moved, None).unwrap(), person);
        assert_eq!(with_hook(&json!({}), None).unwrap(), json!({}));
        assert!(with_hook(&json!({"hooks": []}), Some("/a")).is_err(), "a shape we don't know is left alone");
    }
}
