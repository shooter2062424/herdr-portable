//! What Herdr adds to each coding agent, and whether it is in place: the skill
//! that teaches it to drive this window, and coming back after a reboot. The
//! portable folder is not on PATH and may move, so both name the programs by
//! their full path and are written again at every start.
//!
//! Settings turn each half off for every agent (`agent_control`, `resume_agents`).

use super::exe;
use crate::agent_resume::{self, Hook};
use crate::settings::Person;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

const NAME: &str = "herdr-portable";
const SKILL: &str = include_str!("SKILL.md");

enum Resume {
    /// The agent says itself how to resume it (OSC 7577), from this version on ("": not known).
    Own(&'static str),
    /// It says so through our hook.
    Hook(Hook),
    No,
}

struct Harness {
    /// Its key in defaults/programs.json: the name and icon people see.
    id: &'static str,
    /// The agent has been used here if one of these exists.
    signs: Vec<PathBuf>,
    /// Where it reads the person's skills from.
    skills: PathBuf,
    resume: Resume,
}

fn harnesses() -> Vec<Harness> {
    let home = crate::mods::home();
    let shared = home.join(".agents/skills");
    let agent = |id, signs: &[&str], resume| Harness { id, signs: signs.iter().map(|s| home.join(s)).collect(), skills: shared.clone(), resume };
    let hooked = |id, hook: Hook| Harness { id, signs: vec![hook.folder()], skills: shared.clone(), resume: Resume::Hook(hook) };
    let claude = Hook::Claude.folder();
    vec![
        Harness { id: "claude", skills: claude.join("skills"), signs: vec![claude], resume: Resume::Hook(Hook::Claude) },
        // Codex leaves it out on Windows.
        agent("codex", &[".codex"], if cfg!(windows) { Resume::No } else { Resume::Own("0.176") }),
        agent("opencode", &[".config/opencode", ".opencode"], Resume::No),
        agent("pi", &[".pi"], Resume::Own("1.7")),
        agent("omp", &[".omp"], Resume::Own("")),
        agent("copilot", &[".copilot"], Resume::Own("")),
        hooked("cursor", Hook::Cursor),
        hooked("gemini", Hook::Gemini),
        hooked("antigravity", Hook::Antigravity),
        hooked("grok", Hook::Grok),
        agent("qoder", &[".qoder"], Resume::Own("")),
        agent("kimi", &[".kimi-code", ".kimi"], Resume::No),
        agent("amp", &[".config/amp"], Resume::No),
        agent("goose", &[".config/goose"], Resume::No),
    ]
}

impl Harness {
    fn used(&self) -> bool {
        self.signs.iter().any(|s| s.is_dir())
    }

    fn skill(&self) -> PathBuf {
        self.skills.join(NAME).join("SKILL.md")
    }

    fn status(&self, person: &Person, want: &str) -> Value {
        let file = self.skill();
        let have = std::fs::read_to_string(&file).ok();
        let state = if !person.agent_control { "off" } else { state(have.as_deref(), want) };
        let skill = json!({ "state": state, "file": file });
        let resume = match &self.resume {
            Resume::No => json!({ "by": null }),
            Resume::Own(since) => json!({ "by": "agent", "since": since }),
            Resume::Hook(hook) => {
                let (state, error) = match hook.state() {
                    _ if !person.resume_agents => ("off", None),
                    Ok(state) => (state, None),
                    Err(e) => ("unreadable", Some(e)),
                };
                json!({ "by": "hook", "state": state, "file": hook.file(), "error": error })
            }
        };
        json!({ "id": self.id, "used": self.used(), "skill": skill, "resume": resume })
    }
}

fn state(have: Option<&str>, want: &str) -> &'static str {
    match have {
        Some(have) if have == want => "installed",
        Some(_) => "outdated",
        None => "missing",
    }
}

fn text() -> String {
    let app = exe();
    let core = app.with_file_name(format!("hc{}", std::env::consts::EXE_SUFFIX));
    // Forward slashes work in every shell on Windows, Git Bash included.
    let shown = |path: &Path| path.to_string_lossy().replace('\\', "/");
    SKILL.replace("{{HERDR_APP}}", &shown(&app)).replace("{{HC}}", &if core.is_file() { shown(&core) } else { "hc".into() })
}

fn write_skill(file: &Path, want: &str) -> Result<(), String> {
    if std::fs::read_to_string(file).is_ok_and(|have| have == want) {
        return Ok(());
    }
    std::fs::create_dir_all(file.parent().expect("has a parent"))
        .and_then(|()| crate::persist::write_atomic(file, want))
        .map_err(|e| format!("{}: {e}", file.display()))
}

pub fn status() -> Result<Value, String> {
    let (person, want) = (crate::settings::person_or_default()?, text());
    Ok(json!({ "harnesses": harnesses().iter().map(|h| h.status(&person, &want)).collect::<Vec<_>>() }))
}

/// Installs, or installs again, everything one agent can have.
pub fn install(id: &str) -> Result<Value, String> {
    let person = crate::settings::person_or_default()?;
    let harness = harnesses().into_iter().find(|h| h.id == id).ok_or_else(|| format!("no such agent: {id}"))?;
    if person.agent_control {
        write_skill(&harness.skill(), &text())?;
    }
    if person.resume_agents && let Resume::Hook(hook) = &harness.resume {
        hook.set(true)?;
    }
    status()
}

/// Follows the settings, for the agents used on this machine.
pub fn sync(person: &Person) {
    let want = text();
    for harness in harnesses() {
        let skill = if !person.agent_control {
            remove_skill(&harness.skills.join(NAME))
        } else if harness.used() {
            write_skill(&harness.skill(), &want)
        } else {
            Ok(())
        };
        let hook = match &harness.resume {
            Resume::Hook(hook) => agent_resume::sync(*hook, person.resume_agents),
            _ => Ok(()),
        };
        for e in [skill, hook].into_iter().filter_map(Result::err) {
            tracing::warn!("cannot set up {} for Herdr: {e}", harness.id);
        }
    }
}

fn remove_skill(dir: &Path) -> Result<(), String> {
    match std::fs::remove_dir_all(dir) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(format!("{}: {e}", dir.display())),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_skill_names_real_programs() {
        let text = super::text();
        assert!(!text.contains("{{"), "{text}");
        assert!(text.starts_with("---\nname: herdr-portable\n"));
    }

    #[test]
    fn every_agent_has_a_name_and_an_icon() {
        let known = crate::programs::startable();
        for h in super::harnesses() {
            assert!(known.iter().any(|a| a["key"] == h.id), "{}", h.id);
        }
    }
}
