//! Agents come back after a reboot. Core restarts a lost terminal's program
//! when that program said how to resume it (OSC 7577). Some agents don't say,
//! so this module says it for them.
//!
//! A session-start hook in the agent's own settings runs `herdr-app agent-hook`,
//! which reports the agent's resume command on its terminal, in its name. Core
//! drops the report by itself when that process ends while the terminal lives,
//! so quitting the agent needs no hook. An agent that starts to report by
//! itself keeps the token from its hooks: ours then does nothing.

use base64::Engine as _;
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};
use std::path::PathBuf;

/// The hook's first argument; also how our entries are told from the person's.
pub const COMMAND: &str = "agent-hook";
/// The name of what we own in files shared with others.
const OWNER: &str = "herdr-portable";

/// The agents that need our hook.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hook {
    Claude,
    Cursor,
    Gemini,
    Antigravity,
    Grok,
}

/// The program resume report for the agent's process `pid` (OSC 7577: pairs
/// joined by `:`, ending in a SHA-256 over the rest and the terminal's token).
fn report(hook: Hook, event: &Value, pid: u32, time: u64, token: &str) -> Option<String> {
    let ids = ["session_id", "sessionId", "conversation_id", "conversationId"];
    let id = ids.iter().find_map(|k| event[k].as_str()).filter(|id| !id.is_empty() && !id.starts_with('-'))?;
    let (program, option) = match hook {
        Hook::Claude => ("claude", "--resume"),
        Hook::Cursor => ("cursor-agent", "--resume"),
        Hook::Gemini => ("gemini", "--resume"),
        Hook::Antigravity => ("agy", "--conversation"),
        Hook::Grok => ("grok", "--resume"),
    };
    let encode = |s: &str| base64::engine::general_purpose::STANDARD.encode(s);
    let argv = [program, option, id].map(encode).join(",");
    let cwd = event["cwd"].as_str().map(|cwd| format!(":cwd={}", encode(cwd))).unwrap_or_default();
    let body = format!("pid={pid}:time={time}:argv={argv}{cwd}");
    let mac = Sha256::digest(format!("{body}:{token}")).iter().map(|b| format!("{b:02x}")).collect::<String>();
    Some(format!("\x1b]7577;{body}:mac={mac}\x1b\\"))
}

/// `herdr-app agent-hook [agent]`: an agent tells us about its session on stdin.
/// Never fails the session: outside a Herdr terminal there is nothing to do.
pub fn hook(agent: Option<&str>) {
    let env = |name| std::env::var(name).ok();
    let hook = match agent {
        None => Hook::Claude,
        Some(id) => match [Hook::Cursor, Hook::Gemini, Hook::Antigravity, Hook::Grok].into_iter().find(|h| h.id() == id) {
            Some(hook) => hook,
            None => return,
        },
    };
    let Some(token) = env("OSC7577_TOKEN") else { return };
    let pid = if hook == Hook::Claude {
        // `claude -p` and SDK runs are not the agent the person sees in the terminal.
        if env("CLAUDE_CODE_ENTRYPOINT").is_some_and(|e| e != "cli") {
            return;
        }
        env("CLAUDE_PID").and_then(|p| p.parse().ok())
    } else {
        agent_process()
    };
    let (Some(pid), Ok(event)) = (pid, serde_json::from_reader::<_, Value>(std::io::stdin())) else { return };
    if event["is_background_agent"] == true {
        return;
    }
    let time = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs();
    if let Some(report) = report(hook, &event, pid, time, &token) {
        let _ = write_to_terminal_of(pid, report.as_bytes());
    }
}

/// The program that ran this hook: the nearest parent that isn't the shell in between.
fn agent_process() -> Option<u32> {
    const SHELLS: [&str; 9] = ["sh", "bash", "dash", "zsh", "fish", "ksh", "cmd", "powershell", "pwsh"];
    let mut pid = std::process::id();
    for _ in 0..8 {
        pid = parent(pid)?.0;
        let name = parent(pid)?.1.to_lowercase();
        let name = name.rsplit('/').next().unwrap_or_default().trim_start_matches('-').trim_end_matches(".exe");
        if !SHELLS.contains(&name) {
            return Some(pid);
        }
    }
    None
}

/// A process's parent, and its own name.
#[cfg(unix)]
fn parent(pid: u32) -> Option<(u32, String)> {
    let ps = std::process::Command::new("ps").args(["-o", "ppid=,comm=", "-p", &pid.to_string()]).output().ok()?;
    let text = String::from_utf8_lossy(&ps.stdout);
    let (parent, name) = text.trim().split_once(' ')?;
    Some((parent.parse().ok()?, name.trim().to_owned()))
}

#[cfg(windows)]
fn parent(pid: u32) -> Option<(u32, String)> {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS};
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot == INVALID_HANDLE_VALUE {
            return None;
        }
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;
        let mut found = None;
        let mut more = Process32FirstW(snapshot, &mut entry);
        while more != 0 && found.is_none() {
            if entry.th32ProcessID == pid {
                let end = entry.szExeFile.iter().position(|c| *c == 0).unwrap_or(entry.szExeFile.len());
                found = Some((entry.th32ParentProcessID, String::from_utf16_lossy(&entry.szExeFile[..end])));
            }
            more = Process32NextW(snapshot, &mut entry);
        }
        CloseHandle(snapshot);
        found
    }
}

/// Hooks get no terminal of their own: find the one the agent has.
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
    // Escape sequences pass through only in this mode; agents normally have it on.
    let mut mode = 0;
    unsafe {
        if GetConsoleMode(handle, &mut mode) != 0 {
            SetConsoleMode(handle, mode | ENABLE_PROCESSED_OUTPUT | ENABLE_VIRTUAL_TERMINAL_PROCESSING);
        }
    }
    std::io::Write::write_all(&mut console, bytes)
}

impl Hook {
    fn id(self) -> &'static str {
        match self {
            Hook::Claude => "claude",
            Hook::Cursor => "cursor",
            Hook::Gemini => "gemini",
            Hook::Antigravity => "antigravity",
            Hook::Grok => "grok",
        }
    }

    /// The agent's own settings folder; there once it has been used.
    pub fn folder(self) -> PathBuf {
        let home = crate::mods::home();
        let set = |name| std::env::var_os(name).filter(|d| !d.is_empty()).map(PathBuf::from);
        match self {
            Hook::Claude => set("CLAUDE_CONFIG_DIR").unwrap_or_else(|| home.join(".claude")),
            Hook::Cursor => set("CURSOR_CONFIG_DIR").unwrap_or_else(|| home.join(".cursor")),
            Hook::Gemini => set("GEMINI_CLI_HOME").unwrap_or(home).join(".gemini"),
            Hook::Antigravity => home.join(".gemini/config"),
            Hook::Grok => set("GROK_HOME").unwrap_or_else(|| home.join(".grok")),
        }
    }

    pub fn file(self) -> PathBuf {
        self.folder().join(match self {
            Hook::Claude | Hook::Gemini => "settings.json",
            Hook::Cursor | Hook::Antigravity => "hooks.json",
            // Grok reads every file in this folder, so this one is ours alone.
            Hook::Grok => "hooks/herdr-portable.json",
        })
    }

    /// Where the list of hooks is: two keys deep in every agent.
    fn place(self) -> [&'static str; 2] {
        match self {
            Hook::Claude | Hook::Gemini | Hook::Grok => ["hooks", "SessionStart"],
            Hook::Cursor => ["hooks", "sessionStart"],
            // Named by owner. Its session start doesn't come for a resumed one; this comes with each prompt.
            Hook::Antigravity => [OWNER, "PreInvocation"],
        }
    }

    fn entry(self, exe: &str) -> Value {
        let command = if cfg!(windows) {
            // The same words in cmd and in PowerShell: agents differ in which one they use.
            // PowerShell waits for a windowed program only when it reads its output; else it is
            // gone before the hook can look up who ran it.
            format!("powershell -NoProfile -Command \"& '{}' {COMMAND} {} | Out-Null\"", exe.replace('\'', "''"), self.id())
        } else {
            format!("'{}' {COMMAND} {}", exe.replace('\'', r"'\''"), self.id())
        };
        match self {
            Hook::Claude => json!({"hooks": [{"type": "command", "command": exe, "args": [COMMAND], "timeout": 10}]}),
            // Gemini counts in milliseconds.
            Hook::Gemini => json!({"hooks": [{"name": OWNER, "type": "command", "command": command, "timeout": 10000}]}),
            Hook::Grok => json!({"hooks": [{"type": "command", "command": command, "timeout": 10}]}),
            Hook::Antigravity => json!({"type": "command", "command": command, "timeout": 10}),
            Hook::Cursor => json!({"command": command}),
        }
    }

    /// Is this entry ours alone, whichever copy of the app it names?
    fn owns(self, entry: &Value) -> bool {
        let ours = |h: &Value| match self {
            Hook::Claude => h["args"] == json!([COMMAND]),
            _ => h["command"].as_str().is_some_and(|c| c.contains(&format!(" {COMMAND} {}", self.id()))),
        };
        match entry["hooks"].as_array() {
            Some(hooks) => !hooks.is_empty() && hooks.iter().all(ours),
            None => ours(entry),
        }
    }

    /// The agent's settings with exactly our hook for `exe`, or without it.
    fn with(self, settings: &Value, exe: Option<&str>) -> Result<Value, String> {
        let [outer, inner] = self.place();
        let mut out = settings.clone();
        let root = out.as_object_mut().ok_or("not a JSON object")?;
        if exe.is_none() && root.get(outer).and_then(|h| h.get(inner)).is_none() {
            return Ok(out);
        }
        if self == Hook::Cursor && exe.is_some() {
            root.entry("version").or_insert_with(|| json!(1));
        }
        let hooks = root.entry(outer).or_insert_with(|| json!({})).as_object_mut().ok_or_else(|| format!("{outer} is not an object"))?;
        let entries = hooks.entry(inner).or_insert_with(|| json!([])).as_array_mut().ok_or_else(|| format!("{inner} is not a list"))?;
        let want = exe.map(|exe| self.entry(exe));
        if want.as_ref().is_none_or(|w| !entries.contains(w)) {
            entries.retain(|e| !self.owns(e));
            entries.extend(want);
        }
        if entries.is_empty() {
            hooks.shift_remove(inner);
        }
        if hooks.is_empty() {
            root.shift_remove(outer);
        }
        Ok(out)
    }

    fn read(self) -> Result<Value, String> {
        match std::fs::read_to_string(self.file()) {
            Ok(text) if text.trim().is_empty() => Ok(json!({})),
            Ok(text) => serde_json::from_str(&text).map_err(|e| format!("{}: {e}", self.file().display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(json!({})),
            Err(e) => Err(format!("{}: {e}", self.file().display())),
        }
    }

    /// installed, outdated (another copy of the app) or missing.
    pub fn state(self) -> Result<&'static str, String> {
        let [outer, inner] = self.place();
        let settings = self.read()?;
        let want = self.entry(&crate::portable::exe().to_string_lossy());
        let entries = settings[outer][inner].as_array().map(Vec::as_slice).unwrap_or_default();
        Ok(if entries.contains(&want) {
            "installed"
        } else if entries.iter().any(|e| self.owns(e)) {
            "outdated"
        } else {
            "missing"
        })
    }

    /// Installs the hook, points it at this copy of the app, or (off) removes it.
    pub fn set(self, on: bool) -> Result<(), String> {
        let exe = crate::portable::exe();
        // macOS runs a quarantined app from a random path that is gone next time.
        if on && exe.components().any(|c| c.as_os_str() == "AppTranslocation") {
            return Err("macOS runs Herdr from a temporary place; clear its quarantine first".into());
        }
        let file = self.file();
        let before = self.read()?;
        let after = self.with(&before, on.then(|| exe.to_string_lossy().into_owned()).as_deref()).map_err(|e| format!("{}: {e}", file.display()))?;
        if after == before {
            return Ok(());
        }
        let write = || {
            if self == Hook::Grok && !on {
                return std::fs::remove_file(&file);
            }
            std::fs::create_dir_all(file.parent().expect("has a parent"))?;
            crate::persist::write_atomic(&file, serde_json::to_string_pretty(&after)? + "\n")
        };
        write().map_err(|e| format!("{}: {e}", file.display()))
    }
}

/// At every start. Leaves an agent alone that isn't used here. Claude Code gets
/// the hook by itself; the others only follow the app once the person installed theirs.
pub fn sync(hook: Hook, on: bool) -> Result<(), String> {
    let wanted = on && (hook == Hook::Claude || hook.state()? != "missing");
    if !hook.folder().is_dir() || (on && !wanted) {
        return Ok(());
    }
    hook.set(on)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_report_is_the_published_format() {
        // The specification's own token and clock; core checks reports with the same rule.
        let event = json!({"session_id": "53231f3f-316b", "cwd": "/home/user"});
        let report = report(Hook::Claude, &event, 74877, 1795543200, "dummy-token-replace-me").unwrap();
        let body = report.strip_prefix("\x1b]7577;").unwrap().strip_suffix("\x1b\\").unwrap();
        let (fields, mac) = body.split_once(":mac=").unwrap();
        assert_eq!(fields, "pid=74877:time=1795543200:argv=Y2xhdWRl,LS1yZXN1bWU=,NTMyMzFmM2YtMzE2Yg==:cwd=L2hvbWUvdXNlcg==");
        assert_eq!(mac.len(), 64);
    }

    #[test]
    fn a_session_id_that_reads_as_an_option_is_not_reported() {
        for bad in ["", "--help"] {
            assert_eq!(report(Hook::Claude, &json!({"session_id": bad}), 1, 1, "t"), None, "{bad:?}");
        }
        assert_eq!(report(Hook::Claude, &json!({}), 1, 1, "t"), None);
    }

    #[test]
    fn the_hook_goes_in_once_follows_the_app_and_comes_out_clean() {
        let person = json!({"model": "opus", "hooks": {"SessionStart": [{"matcher": "startup", "hooks": [{"type": "command", "command": "mine"}]}]}, "z": 1});
        let first = Hook::Claude.with(&person, Some("/a/herdr-app")).unwrap();
        assert_eq!(first["hooks"]["SessionStart"][0], person["hooks"]["SessionStart"][0], "theirs is untouched");
        assert_eq!(first["hooks"]["SessionStart"][1]["hooks"][0]["command"], "/a/herdr-app");
        assert_eq!(Hook::Claude.with(&first, Some("/a/herdr-app")).unwrap(), first);
        let moved = Hook::Claude.with(&first, Some("/b/herdr-app")).unwrap();
        assert_eq!(moved["hooks"]["SessionStart"].as_array().unwrap().len(), 2);
        assert!(!moved.to_string().contains("/a/herdr-app"));
        assert_eq!(Hook::Claude.with(&moved, None).unwrap(), person);
        assert_eq!(Hook::Claude.with(&json!({}), None).unwrap(), json!({}));
        assert!(Hook::Claude.with(&json!({"hooks": []}), Some("/a")).is_err(), "a shape we don't know is left alone");
    }

    #[test]
    fn every_agent_keeps_what_the_person_has() {
        for hook in [Hook::Claude, Hook::Cursor, Hook::Gemini, Hook::Antigravity, Hook::Grok] {
            let [outer, inner] = hook.place();
            let person = json!({"version": 1, "theirs": {"PreInvocation": [{"command": "mine"}]}, outer: {inner: [{"command": "mine"}], "Stop": []}});
            let first = hook.with(&person, Some("/a b/herdr-app")).unwrap();
            assert_eq!(first[outer][inner][0], person[outer][inner][0], "{hook:?}");
            let moved = hook.with(&first, Some("/c/herdr-app")).unwrap();
            assert_eq!(moved[outer][inner].as_array().unwrap().len(), 2, "{hook:?}");
            assert_eq!(hook.with(&moved, None).unwrap(), person, "{hook:?}");
        }
    }

    #[test]
    fn each_agent_resumes_its_own_way() {
        let event = json!({"conversationId": "abc"});
        let argv = |hook| {
            let report = report(hook, &event, 1, 1, "t").unwrap();
            let argv = report.split_once("argv=").unwrap().1.split_once(":mac").unwrap().0;
            argv.split(',').map(|w| String::from_utf8(base64::engine::general_purpose::STANDARD.decode(w).unwrap()).unwrap()).collect::<Vec<_>>().join(" ")
        };
        assert_eq!(argv(Hook::Antigravity), "agy --conversation abc");
        assert_eq!(argv(Hook::Cursor), "cursor-agent --resume abc");
    }
}
