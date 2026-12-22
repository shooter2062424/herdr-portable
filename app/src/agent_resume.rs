//! Agents come back after a reboot. Core gives a kept terminal a fresh shell
//! in its last folder and types its `hc.resume` label into it; this module
//! keeps that label right for Claude Code.
//!
//! At start the app puts a hook for SessionStart and SessionEnd into Claude
//! Code's own settings.json. The hook runs `herdr-app agent-hook`, which labels
//! the terminal it runs in with `claude --resume <session>`, and takes the
//! label off when the person quits Claude. A shutdown is not a quit, so the
//! label is still there when the machine is back.

use serde_json::{Value, json};
use std::path::PathBuf;

const RESUME: &str = "hc.resume";
/// The hook's one argument; also how our entries are told from the person's.
pub const COMMAND: &str = "agent-hook";
const EVENTS: [&str; 2] = ["SessionStart", "SessionEnd"];

/// What a hook event means for the terminal's resume label: set, clear (empty) or leave.
fn label(event: &Value) -> Option<String> {
    match event["hook_event_name"].as_str()? {
        "SessionStart" => {
            let id = event["session_id"].as_str()?;
            // Typed into a shell later: only what every shell reads as one plain word.
            let plain = !id.starts_with('-') && !id.is_empty() && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
            plain.then(|| format!("claude --resume {id}"))
        }
        // Not `other` (the machine or terminal went away), nor `clear` and
        // `resume` (the next session starts right after).
        "SessionEnd" => matches!(event["reason"].as_str()?, "prompt_input_exit" | "logout").then(String::new),
        _ => None,
    }
}

/// `herdr-app agent-hook`: Claude Code tells us about a session on stdin.
/// Never fails the session: outside a Herdr terminal there is nothing to do.
pub fn hook() {
    let Ok(terminal) = std::env::var("HC_TERMINAL_ID") else { return };
    // `claude -p` and SDK runs inside a terminal are not the agent the person sees there.
    if std::env::var("CLAUDE_CODE_ENTRYPOINT").is_ok_and(|e| e != "cli") {
        return;
    }
    let Ok(event) = serde_json::from_reader::<_, Value>(std::io::stdin()) else { return };
    let Some(value) = label(&event) else { return };
    let configured = crate::settings::load_person().ok().and_then(|p| p.core);
    let Some(core) = crate::core_bin::find(configured.as_deref()) else { return };
    let mut cmd = crate::spawn::command(core);
    cmd.args(["label", &terminal, &format!("{RESUME}={value}")]).stdout(std::process::Stdio::null());
    // The core this terminal belongs to, wherever it listens.
    if let Some(socket) = std::env::var_os("HC_TERMINAL_SOCKET") {
        cmd.env("HC_SOCKET", socket);
    }
    let _ = cmd.status();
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
    if exe.is_none() && !root.contains_key("hooks") {
        return Ok(out);
    }
    let hooks = root.entry("hooks").or_insert_with(|| json!({})).as_object_mut().ok_or("hooks is not an object")?;
    for event in EVENTS {
        if exe.is_none() && !hooks.contains_key(event) {
            continue;
        }
        let groups = hooks.entry(event).or_insert_with(|| json!([])).as_array_mut().ok_or("a hook event is not a list")?;
        let ours = |h: &Value| h["args"] == json!([COMMAND]);
        let want = exe.map(|exe| json!({"hooks": [{"type": "command", "command": exe, "args": [COMMAND], "timeout": 10}]}));
        if want.as_ref().is_some_and(|w| groups.contains(w)) {
            continue;
        }
        groups.retain(|g| !g["hooks"].as_array().is_some_and(|hs| !hs.is_empty() && hs.iter().all(ours)));
        groups.extend(want);
        if groups.is_empty() {
            hooks.shift_remove(event);
        }
    }
    if hooks.is_empty() {
        root.shift_remove("hooks");
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(name: &str, key: &str, value: &str) -> Option<String> {
        label(&json!({"hook_event_name": name, key: value}))
    }

    #[test]
    fn a_session_is_resumed_unless_the_person_quit_it() {
        assert_eq!(event("SessionStart", "session_id", "53231f3f-316b").as_deref(), Some("claude --resume 53231f3f-316b"));
        for quit in ["prompt_input_exit", "logout"] {
            assert_eq!(event("SessionEnd", "reason", quit).as_deref(), Some(""));
        }
        for goes_on in ["other", "clear", "resume"] {
            assert_eq!(event("SessionEnd", "reason", goes_on), None);
        }
    }

    #[test]
    fn a_session_id_that_is_not_one_plain_word_is_never_typed() {
        for bad in ["", "a; rm -rf ~", "a b", "$(x)", "a\nb", "--help"] {
            assert_eq!(event("SessionStart", "session_id", bad), None, "{bad:?}");
        }
    }

    #[test]
    fn the_hook_goes_in_once_follows_the_app_and_comes_out_clean() {
        let person = json!({"model": "opus", "hooks": {"SessionStart": [{"matcher": "startup", "hooks": [{"type": "command", "command": "mine"}]}]}, "z": 1});
        let first = with_hook(&person, Some("/a/herdr-app")).unwrap();
        assert_eq!(first["hooks"]["SessionStart"][0], person["hooks"]["SessionStart"][0], "theirs is untouched");
        assert_eq!(first["hooks"]["SessionEnd"][0]["hooks"][0]["command"], "/a/herdr-app");
        assert_eq!(with_hook(&first, Some("/a/herdr-app")).unwrap(), first);
        let moved = with_hook(&first, Some("/b/herdr-app")).unwrap();
        assert_eq!(moved["hooks"]["SessionStart"].as_array().unwrap().len(), 2);
        assert!(!moved.to_string().contains("/a/herdr-app"));
        assert_eq!(with_hook(&moved, None).unwrap(), person);
        assert_eq!(with_hook(&json!({}), None).unwrap(), json!({}));
        assert!(with_hook(&json!({"hooks": []}), Some("/a")).is_err(), "a shape we don't know is left alone");
    }
}
