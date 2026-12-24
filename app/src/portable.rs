//! What the portable release adds to Herdr: updates from its own GitHub
//! releases, installing and sharing mods, and teaching agents to drive Herdr.
//!
//! One entry point, `run`, answers with JSON. People and scripts reach it as
//! `herdr-app portable <command> ...`, the `studio` mod as `portable([...])`.

use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

mod integrations;
mod packages;
mod self_update;

pub const USAGE: &str = "\
herdr-app portable: commands of the portable release. Answers are JSON.

  update check                     is there a newer portable release?
  update apply                     download, check and put it in place; then restart Herdr
  mods list                        installed mods and where they came from
  mods search <words>              mods on GitHub (topic herdr-mod)
  mods review <owner/repo>         fetch a repository and say what its mods can do
  mods install <owner/repo> <folder>   install what `review` fetched (folder: \"\" for the root)
  mods remove <id>                 remove an installed package
  mods share <mod>                 make a folder ready to publish from one of your mods
  agents status                    what each coding agent has from Herdr
  agents install <agent>           (re)install it for one agent, by its id in `status`
  agents sync                      follow settings.json now (agent_control, resume_agents)
";

pub fn run(args: &[String]) -> Result<Value, String> {
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    match words.as_slice() {
        ["update", "check"] => self_update::check(),
        ["update", "apply"] => self_update::apply(),
        ["update", "progress"] => self_update::progress(),
        ["mods", "list"] => packages::list(),
        ["mods", "search", words @ ..] => packages::search(&words.join(" ")),
        ["mods", "review", source] => packages::review(source),
        ["mods", "install", source, folder] => packages::install(source, folder),
        ["mods", "remove", id] => packages::remove(id),
        ["mods", "share", name] => packages::share(name),
        ["agents", "status"] => integrations::status(),
        ["agents", "install", id] => integrations::install(id),
        ["agents", "sync"] => {
            integrations::sync(&crate::settings::person_or_default()?);
            integrations::status()
        }
        _ => Err(format!("unknown command\n\n{USAGE}")),
    }
}

/// `herdr-app portable ...`: the exit code.
pub fn client(args: &[String]) -> i32 {
    match run(args) {
        Ok(value) => {
            println!("{}", serde_json::to_string_pretty(&value).unwrap_or_default());
            0
        }
        Err(message) => {
            eprintln!("{}", json!({ "error": message }));
            1
        }
    }
}

/// At every start of the window, off the UI thread.
pub fn start(person: crate::settings::Person) {
    exe();
    std::thread::spawn(move || {
        self_update::clean();
        integrations::sync(&person);
    });
}

/// This program's path as it was at start: on Linux the system's answer
/// follows the file when an update moves it aside.
pub fn exe() -> PathBuf {
    static EXE: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    EXE.get_or_init(|| std::env::current_exe().unwrap_or_else(|_| "herdr-app".into())).clone()
}

fn output(cmd: &mut Command) -> Result<String, String> {
    let name = cmd.get_program().to_string_lossy().into_owned();
    let out = cmd.stdin(Stdio::null()).output().map_err(|e| format!("cannot run {name}: {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        Err(format!("{name}: {}", String::from_utf8_lossy(&out.stderr).trim()))
    }
}

/// GETs a URL over HTTPS (or from a `file:` test server); `to` saves it.
fn fetch(url: &str, to: Option<&Path>) -> Result<String, String> {
    let mut cmd = crate::spawn::command(crate::update::system("curl"));
    cmd.args(["-fsSL", "--proto", "=https,file", "--retry", "2", "--connect-timeout", "20", "-A", "herdr-portable"]);
    match to {
        Some(file) => cmd.args(["--max-time", "1800", "-o"]).arg(file),
        None => cmd.args(["--max-time", "30"]),
    };
    output(cmd.arg("--").arg(url))
}

fn read_json(path: &Path) -> Option<Value> {
    serde_json::from_slice(&std::fs::read(path).ok()?).ok()
}

/// Files under `root`, relative to it. Links are left out: nothing we unpack
/// or copy may point outside its folder.
fn files(root: &Path) -> std::io::Result<Vec<PathBuf>> {
    let mut found = Vec::new();
    let mut folders = vec![root.to_path_buf()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder)? {
            let entry = entry?;
            let kind = entry.file_type()?;
            if kind.is_dir() {
                folders.push(entry.path());
            } else if kind.is_file() {
                found.push(entry.path().strip_prefix(root).expect("under root").to_path_buf());
            }
        }
    }
    found.sort();
    Ok(found)
}

fn copy_tree(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for file in files(from)? {
        let target = to.join(&file);
        std::fs::create_dir_all(target.parent().expect("has a parent"))?;
        std::fs::copy(from.join(&file), target)?;
    }
    Ok(())
}

#[cfg(test)]
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("herdr-portable-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}
