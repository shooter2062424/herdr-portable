//! Mods from GitHub: find, review, install, remove; and a folder to publish
//! one of your own. What gets installed is exactly the commit that `review`
//! fetched and showed. Nothing that exists is ever overwritten.

use super::{copy_tree, fetch, files, output, read_json};
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};

fn data() -> PathBuf {
    crate::mods::app_dir().join("data/portable")
}

fn records() -> Map<String, Value> {
    read_json(&data().join("packages.json")).and_then(|v| v.as_object().cloned()).unwrap_or_default()
}

fn save(records: &Map<String, Value>) -> Result<(), String> {
    write(&data().join("packages.json"), &Value::Object(records.clone()))
}

fn write(path: &Path, value: &Value) -> Result<(), String> {
    let text = serde_json::to_string_pretty(value).map_err(|e| e.to_string())? + "\n";
    std::fs::create_dir_all(path.parent().expect("has a parent")).and_then(|()| crate::persist::write_atomic(path, text)).map_err(|e| format!("{}: {e}", path.display()))
}

/// `owner/name` from what people paste. Only GitHub, only over HTTPS.
fn repository(source: &str) -> Result<String, String> {
    let s = source.trim().trim_end_matches('/').trim_end_matches(".git");
    let s = s.strip_prefix("https://").unwrap_or(s).strip_prefix("github.com/").map_or(s, |rest| rest);
    let part = |p: &str| !p.is_empty() && !p.starts_with(['-', '.']) && p.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b));
    match s.split('/').collect::<Vec<_>>().as_slice() {
        [owner, name] if part(owner) && part(name) => Ok(format!("{owner}/{name}")),
        _ => Err(format!("{source:?} is not a GitHub repository: use owner/name")),
    }
}

fn checkout(repo: &str) -> PathBuf {
    data().join("review").join(repo.replace('/', "--"))
}

fn git() -> std::process::Command {
    let mut git = crate::spawn::command("git");
    // A review must not run anything: no hooks or links from the repository, no prompts.
    git.args(["-c", "core.symlinks=false", "-c", "core.hooksPath=/dev/null", "-c", "protocol.allow=never", "-c", "protocol.https.allow=always"]);
    git.env("GIT_TERMINAL_PROMPT", "0").env("GIT_LFS_SKIP_SMUDGE", "1");
    git
}

pub fn search(words: &str) -> Result<Value, String> {
    let encoded: String = format!("topic:herdr-mod {words}").bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect();
    let url = format!("https://api.github.com/search/repositories?sort=stars&per_page=40&q={encoded}");
    let found: Value = serde_json::from_str(&fetch(&url, None)?).map_err(|e| e.to_string())?;
    let items = found["items"].as_array().into_iter().flatten().map(|r| {
        json!({ "repo": r["full_name"], "about": r["description"], "stars": r["stargazers_count"], "license": r["license"]["spdx_id"], "updated": r["pushed_at"], "page": r["html_url"] })
    });
    Ok(json!({ "items": items.collect::<Vec<_>>() }))
}

/// A folder of the repository with `mods/<name>/main.js` (or link.js) in it.
#[derive(Debug, PartialEq)]
struct Package {
    folder: String,
    mods: Vec<String>,
    layouts: Vec<String>,
}

fn packages(paths: &[PathBuf]) -> Vec<Package> {
    let mut found: std::collections::BTreeMap<String, Package> = Default::default();
    let split: Vec<Vec<String>> = paths.iter().map(|p| p.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect()).collect();
    for parts in &split {
        if let [folder @ .., mods, name, file] = parts.as_slice()
            && mods == "mods"
            && matches!(file.as_str(), "main.js" | "link.js")
        {
            let folder = folder.join("/");
            let package = found.entry(folder.clone()).or_insert(Package { folder, mods: vec![], layouts: vec![] });
            if !package.mods.contains(name) {
                package.mods.push(name.clone());
            }
        }
    }
    for parts in &split {
        if let [folder @ .., layouts, file] = parts.as_slice()
            && layouts == "layouts"
            && file.ends_with(".json")
            && let Some(package) = found.get_mut(&folder.join("/"))
        {
            package.layouts.push(file.clone());
        }
    }
    found.into_values().collect()
}

/// What the code can do, by the calls it names. It can over-report, and it can't prove a mod safe.
fn abilities(code: &str) -> Vec<&'static str> {
    let signs: [(&str, &[&str]); 4] = [
        ("runs programs", &["exec(", "hc(", "spawn(", "process.run", "subprocess"]),
        ("uses the network", &["fetch(", "WebSocket", "http://", "https://", "net.connect"]),
        ("reads files", &["readTextFile(", "watchFolder(", "readFile", "readdir"]),
        ("writes files", &["writeTextFile(", "writeFile", "unlink", "rmSync"]),
    ];
    signs.into_iter().filter(|(_, calls)| calls.iter().any(|c| code.contains(c))).map(|(what, _)| what).collect()
}

/// The package's mods and layouts whose names are taken here by something it did not install.
fn clashes(package: &Package, id: &str) -> Vec<String> {
    let mine = records().get(id).cloned().unwrap_or_default();
    let own = |kind: &str, name: &str| mine[kind].as_array().is_some_and(|names| names.iter().any(|n| n == name));
    let home = crate::mods::app_dir();
    let mods = package.mods.iter().filter(|m| home.join("mods").join(m).exists() && !own("mods", m)).map(|m| format!("mods/{m}"));
    let layouts = package.layouts.iter().filter(|l| home.join("layouts").join(l).exists() && !own("layouts", l)).map(|l| format!("layouts/{l}"));
    mods.chain(layouts).collect()
}

fn id(repo: &str, folder: &str) -> String {
    if folder.is_empty() { repo.to_owned() } else { format!("{repo}/{folder}") }
}

pub fn review(source: &str) -> Result<Value, String> {
    let repo = repository(source)?;
    let dir = checkout(&repo);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.parent().expect("has a parent")).map_err(|e| e.to_string())?;
    output(git().args(["clone", "-q", "--depth", "1", "--", &format!("https://github.com/{repo}")]).arg(&dir))?;
    let commit = output(git().arg("-C").arg(&dir).args(["rev-parse", "HEAD"]))?.trim().to_owned();
    std::fs::remove_dir_all(dir.join(".git")).map_err(|e| e.to_string())?;
    std::fs::write(dir.join(".commit"), &commit).map_err(|e| e.to_string())?;
    let paths = files(&dir).map_err(|e| e.to_string())?;
    let found = packages(&paths).into_iter().map(|p| {
        let base = dir.join(&p.folder);
        let mut code = String::new();
        for name in &p.mods {
            let root = base.join("mods").join(name);
            for file in files(&root).unwrap_or_default() {
                if file.extension().is_some_and(|e| ["js", "mjs", "cjs", "py", "sh", "ps1", "json"].iter().any(|x| e == *x)) {
                    code += &String::from_utf8_lossy(&std::fs::read(root.join(file)).unwrap_or_default());
                }
            }
        }
        let keys = read_json(&base.join("keys.json")).unwrap_or(json!({}));
        json!({
            "folder": p.folder, "mods": p.mods, "layouts": p.layouts, "lines": code.lines().count(),
            "abilities": abilities(&code), "taken": clashes(&p, &id(&repo, &p.folder)), "keys": keys,
        })
    });
    let found: Vec<Value> = found.collect();
    if found.is_empty() {
        return Err(format!("{repo} has no mods (a folder mods/<name>/main.js)"));
    }
    Ok(json!({ "repo": repo, "commit": commit, "packages": found }))
}

/// Adds the package's keys where the person has none; returns those added and those left out.
fn merge_keys(have: &mut Value, theirs: &Value) -> (Value, Vec<String>) {
    let (mut added, mut skipped) = (json!({}), Vec::new());
    for (section, keys) in theirs.as_object().into_iter().flatten() {
        for (key, action) in keys.as_object().into_iter().flatten() {
            match have.get(section).and_then(|s| s.get(key)) {
                Some(mine) if mine != action => skipped.push(format!("{section}: {key}")),
                Some(_) => {}
                None => {
                    have[section][key] = action.clone();
                    added[section][key] = action.clone();
                }
            }
        }
    }
    (added, skipped)
}

pub fn install(source: &str, folder: &str) -> Result<Value, String> {
    let repo = repository(source)?;
    let dir = checkout(&repo);
    let commit = std::fs::read_to_string(dir.join(".commit")).map_err(|_| "review it first")?.trim().to_owned();
    let paths = files(&dir).map_err(|e| e.to_string())?;
    let package = packages(&paths).into_iter().find(|p| p.folder == folder).ok_or_else(|| format!("{repo} has no mods in {folder:?}"))?;
    let id = id(&repo, folder);
    let taken = clashes(&package, &id);
    if !taken.is_empty() {
        return Err(format!("already here, and not from this package: {}", taken.join(", ")));
    }
    let (home, base) = (crate::mods::app_dir(), dir.join(&package.folder));
    let mut records = records();
    let before = records.get(&id).cloned().unwrap_or(json!({}));
    for name in &package.mods {
        let target = home.join("mods").join(name);
        let _ = std::fs::remove_dir_all(&target); // only ever this package's own: see `taken`
        copy_tree(&base.join("mods").join(name), &target).map_err(|e| format!("{}: {e}", target.display()))?;
    }
    for name in &package.layouts {
        std::fs::copy(base.join("layouts").join(name), home.join("layouts").join(name)).map_err(|e| format!("layouts/{name}: {e}"))?;
    }
    let keys_path = home.join("keys.json");
    let mut skipped = Vec::new();
    let mut added = before["keys"].clone();
    if let (Some(theirs), Some(mut keys)) = (read_json(&base.join("keys.json")), read_json(&keys_path)) {
        let (new, left) = merge_keys(&mut keys, &theirs);
        skipped = left;
        if new != json!({}) {
            write(&keys_path, &keys)?;
            added = if added.is_object() { let mut all = added; merge_keys(&mut all, &new); all } else { new };
        }
    }
    records.insert(id.clone(), json!({ "repo": repo, "folder": folder, "commit": commit, "mods": package.mods, "layouts": package.layouts, "keys": added }));
    save(&records)?;
    let exe = super::exe();
    let broken: Vec<Value> = package.mods.iter().filter_map(|m| {
        let error = output(crate::spawn::command(&exe).arg("check").arg(home.join("mods").join(m))).err()?;
        Some(json!({ "mod": m, "error": error }))
    }).collect();
    Ok(json!({ "id": id, "mods": package.mods, "layouts": package.layouts, "keys_in_use": skipped, "broken": broken }))
}

pub fn list() -> Result<Value, String> {
    let records = records();
    let installed: Vec<Value> = records.iter().map(|(id, r)| json!({ "id": id, "repo": r["repo"], "folder": r["folder"], "commit": r["commit"], "mods": r["mods"], "layouts": r["layouts"] })).collect();
    let from_package: Vec<&str> = records.values().flat_map(|r| r["mods"].as_array().into_iter().flatten()).filter_map(Value::as_str).collect();
    let mut yours: Vec<String> = std::fs::read_dir(crate::mods::app_dir().join("mods")).map_err(|e| e.to_string())?
        .flatten()
        .filter(|e| e.path().is_dir())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|name| !name.starts_with('.') && !crate::mods::ships(name) && !from_package.contains(&name.as_str()))
        .collect();
    yours.sort();
    Ok(json!({ "installed": installed, "yours": yours }))
}

pub fn remove(id: &str) -> Result<Value, String> {
    let mut records = records();
    let record = records.get(id).cloned().ok_or_else(|| format!("{id} was not installed from here"))?;
    let home = crate::mods::app_dir();
    let names = |kind: &str| record[kind].as_array().cloned().unwrap_or_default().into_iter().filter_map(|n| n.as_str().map(str::to_owned)).collect::<Vec<_>>();
    for name in names("mods") {
        let dir = home.join("mods").join(&name);
        if dir.is_dir() {
            std::fs::remove_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
    }
    for name in names("layouts") {
        let _ = std::fs::remove_file(home.join("layouts").join(name));
    }
    // Only keys that still do what the package set.
    if let Some(mut keys) = read_json(&home.join("keys.json")) {
        let before = keys.clone();
        for (section, added) in record["keys"].as_object().into_iter().flatten() {
            for (key, action) in added.as_object().into_iter().flatten() {
                if let Some(mine) = keys.get_mut(section).and_then(Value::as_object_mut)
                    && mine.get(key) == Some(action)
                {
                    mine.shift_remove(key);
                }
            }
        }
        if keys != before {
            write(&home.join("keys.json"), &keys)?;
        }
    }
    records.shift_remove(id);
    save(&records)?;
    list()
}

/// A folder laid out as the gallery wants it (mods/<name>/ and a RECIPE.md),
/// for the person to look over and publish. Publishes nothing.
pub fn share(name: &str) -> Result<Value, String> {
    let home = crate::mods::app_dir();
    let plain = Path::new(name).components().count() == 1 && !name.starts_with('.');
    let source = home.join("mods").join(name);
    if !plain || !source.join("main.js").is_file() && !source.join("link.js").is_file() {
        return Err(format!("there is no mod {name:?}"));
    }
    if crate::mods::ships(name) {
        return Err(format!("{name} comes with Herdr; duplicate it first (Duplicate mod) and share your copy"));
    }
    let folder = data().join("share").join(name);
    let target = folder.join("mods").join(name);
    let _ = std::fs::remove_dir_all(&target);
    copy_tree(&source, &target).map_err(|e| format!("{}: {e}", target.display()))?;
    let recipe = folder.join("RECIPE.md");
    if !recipe.exists() {
        std::fs::write(&recipe, include_str!("RECIPE.md").replace("{{NAME}}", name)).map_err(|e| e.to_string())?;
    }
    Ok(json!({
        "folder": folder,
        "steps": ["Fill in RECIPE.md and save a screenshot as preview.png", "Read the files: remove names, paths and keys that are private", format!("Publish: gh repo create {name} --public --source . --push (after git init, add and commit)"), "Add the topic: gh repo edit --add-topic herdr-mod"],
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_github_repositories_are_accepted() {
        for ok in ["me/my-mod", "https://github.com/me/my-mod", "https://github.com/me/my-mod.git", "github.com/me/my-mod/"] {
            assert_eq!(repository(ok).as_deref(), Ok("me/my-mod"), "{ok}");
        }
        for bad in ["", "me", "https://evil.example/me/x", "-x/y", "me/../x", "file:///etc", "git@github.com:me/x", "me/x/y"] {
            assert!(repository(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn packages_are_folders_with_mods() {
        let paths = ["README.md", "mods/a/main.js", "mods/a/lib.js", "layouts/a.json", "packages/b/mods/b/main.js", "packages/b/mods/c/link.js", "docs/mods.md"].map(PathBuf::from);
        let found = packages(&paths);
        assert_eq!(found[0], Package { folder: "".into(), mods: vec!["a".into()], layouts: vec!["a.json".into()] });
        assert_eq!(found[1], Package { folder: "packages/b".into(), mods: vec!["b".into(), "c".into()], layouts: vec![] });
    }

    #[test]
    fn a_packages_keys_never_replace_the_persons() {
        let mut have = json!({ "global": { "ctrl-a": "mine", "ctrl-b": "same" } });
        let theirs = json!({ "global": { "ctrl-a": "theirs", "ctrl-b": "same", "ctrl-c": "new" }, "mod:x": { "enter": "x.go" } });
        let (added, skipped) = merge_keys(&mut have, &theirs);
        assert_eq!(skipped, ["global: ctrl-a"]);
        assert_eq!(added, json!({ "global": { "ctrl-c": "new" }, "mod:x": { "enter": "x.go" } }));
        assert_eq!(have["global"]["ctrl-a"], "mine");
        assert_eq!(have["mod:x"]["enter"], "x.go");
    }

    #[test]
    fn abilities_name_what_code_calls() {
        assert_eq!(abilities("await exec('git')"), ["runs programs"]);
        assert_eq!(abilities("div().child('hi')"), Vec::<&str>::new());
    }
}
