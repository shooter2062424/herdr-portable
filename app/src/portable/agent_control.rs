//! Teaches coding agents to control Herdr: a skill in the folders agents read
//! their skills from. The portable folder is not on PATH and may move, so the
//! skill names the programs by their full path and is written again at start.

use super::exe;
use serde_json::{Value, json};
use std::path::PathBuf;

const NAME: &str = "herdr-portable";
const SKILL: &str = include_str!("SKILL.md");

struct Target {
    agents: &'static str,
    /// The agent is used here if one of these exists.
    signs: Vec<PathBuf>,
    skills: PathBuf,
}

fn targets() -> Vec<Target> {
    let home = crate::mods::home();
    let claude = std::env::var_os("CLAUDE_CONFIG_DIR").filter(|d| !d.is_empty()).map_or_else(|| home.join(".claude"), PathBuf::from);
    let others = [".agents", ".codex", ".config/opencode", ".pi", ".gemini", ".cursor"];
    vec![
        Target { agents: "Claude Code", skills: claude.join("skills"), signs: vec![claude] },
        Target { agents: "Codex, OpenCode, Pi and others", signs: others.map(|d| home.join(d)).into(), skills: home.join(".agents/skills") },
    ]
}

fn text() -> String {
    let app = exe();
    let core = app.with_file_name(format!("hc{}", std::env::consts::EXE_SUFFIX));
    // Forward slashes work in every shell on Windows, Git Bash included.
    let shown = |path: &std::path::Path| path.to_string_lossy().replace('\\', "/");
    SKILL.replace("{{HERDR_APP}}", &shown(&app)).replace("{{HC}}", &if core.is_file() { shown(&core) } else { "hc".into() })
}

pub fn status() -> Result<Value, String> {
    let want = text();
    let rows = targets().into_iter().map(|t| {
        let file = t.skills.join(NAME).join("SKILL.md");
        let have = std::fs::read_to_string(&file).ok();
        let state = if have.as_ref() == Some(&want) { "installed" } else if have.is_some() { "outdated" } else { "missing" };
        json!({ "agents": t.agents, "used": t.signs.iter().any(|s| s.is_dir()), "state": state, "file": file })
    });
    Ok(json!({ "targets": rows.collect::<Vec<_>>() }))
}

/// Writes the skill for every agent used on this machine.
pub fn install() -> Result<Value, String> {
    let want = text();
    for t in targets().into_iter().filter(|t| t.signs.iter().any(|s| s.is_dir())) {
        let file = t.skills.join(NAME).join("SKILL.md");
        if std::fs::read_to_string(&file).is_ok_and(|have| have == want) {
            continue;
        }
        let write = || {
            std::fs::create_dir_all(file.parent().expect("has a parent"))?;
            crate::persist::write_atomic(&file, &want)
        };
        write().map_err(|e| format!("{}: {e}", file.display()))?;
    }
    status()
}

pub fn remove() -> Result<Value, String> {
    for t in targets() {
        let dir = t.skills.join(NAME);
        if dir.is_dir() {
            std::fs::remove_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
    }
    status()
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_skill_names_real_programs() {
        let text = super::text();
        assert!(!text.contains("{{"), "{text}");
        assert!(text.starts_with("---\nname: herdr-portable\n"));
    }
}
