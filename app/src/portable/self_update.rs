//! Updates the portable release in place, from this repository's GitHub
//! releases. Files in use can't be overwritten on Windows, but they can be
//! renamed: every old file moves aside before its new one takes the name, and
//! moves back if anything fails. Terminals keep running through it.

use super::{exe, fetch, files, output, read_json};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

const LATEST: &str = "https://api.github.com/repos/shooter2062424/herdr-portable/releases/latest";
/// Written by scripts/package beside the app: this folder is a portable release.
const MARKER: &str = "herdr-portable.json";
/// Where an update is unpacked and old files wait, inside the install folder
/// so that moving them never crosses a disk.
const WORK: &str = ".herdr-update";

/// How far `apply` is, for the window to show. Only the download has a size
/// to count; the other steps take moments.
#[derive(Default)]
struct Progress {
    step: &'static str,
    /// While downloading: the file as it grows, and its full size.
    download: Option<(PathBuf, u64)>,
}

static PROGRESS: std::sync::Mutex<Progress> = std::sync::Mutex::new(Progress { step: "", download: None });

fn step(step: &'static str, download: Option<(PathBuf, u64)>) {
    *PROGRESS.lock().unwrap_or_else(|p| p.into_inner()) = Progress { step, download };
}

/// `step`: download, check, unpack, test, install, core; empty while nothing runs.
pub fn progress() -> Result<Value, String> {
    let now = PROGRESS.lock().unwrap_or_else(|p| p.into_inner());
    let (have, total) = match &now.download {
        Some((file, total)) => (std::fs::metadata(file).map_or(0, |m| m.len()), *total),
        None => (0, 0),
    };
    Ok(json!({ "step": now.step, "have": have.min(total), "total": total }))
}

struct Install {
    /// The folder an update replaces files in.
    root: PathBuf,
    version: String,
}

impl Install {
    fn find() -> Result<Install, String> {
        let exe = exe();
        let dir = exe.parent().ok_or("the app has no folder")?;
        // Herdr.app/Contents/MacOS/Herdr: the marker is a resource, the folder is the bundle's.
        let bundle = dir.parent().filter(|contents| cfg!(target_os = "macos") && contents.ends_with("Contents"));
        let (marker, root) = match bundle {
            Some(contents) => (contents.join("Resources").join(MARKER), contents.ancestors().nth(2).unwrap_or(dir)),
            None => (dir.join(MARKER), dir),
        };
        let version = read_json(&marker).and_then(|m| m["version"].as_str().map(str::to_owned));
        let version = version.ok_or("this copy of Herdr is not a portable release, so it does not update itself")?;
        Ok(Install { root: root.to_path_buf(), version })
    }
}

struct Release {
    version: String,
    page: String,
    notes: String,
    archive: String,
    checksums: String,
    archive_name: String,
    archive_size: u64,
}

/// The archive scripts/package makes for this machine. Linux's own tar can't
/// open a zip, so there the update is the .tar.gz.
fn archive_name(version: &str) -> String {
    let os = std::env::consts::OS;
    let kind = if os == "linux" { "tar.gz" } else { "zip" };
    format!("herdr-portable-{version}-{os}-{}.{kind}", std::env::consts::ARCH)
}

fn latest() -> Result<Value, String> {
    let url = std::env::var("HERDR_PORTABLE_LATEST").unwrap_or_else(|_| LATEST.into());
    serde_json::from_str(&fetch(&url, None)?).map_err(|e| format!("GitHub's answer: {e}"))
}

/// None: the release has no files at all yet.
fn parse(release: &Value) -> Result<Option<Release>, String> {
    if release["assets"].as_array().is_none_or(Vec::is_empty) {
        return Ok(None);
    }
    let text = |key: &str| release[key].as_str().unwrap_or_default().to_owned();
    let version = text("tag_name");
    let archive_name = archive_name(&version);
    let asset = |name: &str| {
        let found = release["assets"].as_array().into_iter().flatten().find(|a| a["name"] == name);
        let found = found.and_then(|a| Some((a["browser_download_url"].as_str()?.to_owned(), a["size"].as_u64().unwrap_or(0))));
        found.ok_or_else(|| format!("release {version} has no {name}"))
    };
    let (archive, archive_size) = asset(&archive_name)?;
    Ok(Some(Release { archive, archive_size, checksums: asset("SHA256SUMS")?.0, page: text("html_url"), notes: text("body"), version, archive_name }))
}

pub fn check() -> Result<Value, String> {
    let install = Install::find()?;
    let release = latest()?;
    // A release made on GitHub's page gets its files about half an hour later, from CI.
    let Some(release) = parse(&release)? else {
        return Ok(json!({ "current": install.version, "latest": install.version, "newer": false }));
    };
    let newer = crate::update::newer(&release.version, &install.version);
    Ok(json!({ "current": install.version, "latest": release.version, "newer": newer, "page": release.page, "notes": release.notes }))
}

pub fn apply() -> Result<Value, String> {
    {
        let mut now = PROGRESS.lock().unwrap_or_else(|p| p.into_inner());
        if !now.step.is_empty() {
            return Err("an update is already being installed".into());
        }
        now.step = "download";
    }
    let result = apply_steps();
    step("", None);
    result
}

fn apply_steps() -> Result<Value, String> {
    let install = Install::find()?;
    let release = parse(&latest()?)?.ok_or("the new release has no files yet; try again later")?;
    if !crate::update::newer(&release.version, &install.version) {
        return Err(format!("{} is the latest version", install.version));
    }
    let io = |e: std::io::Error| format!("cannot update {}: {e}", install.root.display());
    let work = install.root.join(WORK);
    let _ = std::fs::remove_dir_all(work.join("new"));
    std::fs::create_dir_all(work.join("new")).map_err(io)?;

    let archive = work.join(&release.archive_name);
    step("download", Some((archive.clone(), release.archive_size)));
    fetch(&release.archive, Some(&archive))?;
    step("check", None);
    let sums = fetch(&release.checksums, None)?;
    let sum = crate::update::sha256(&std::fs::read(&archive).map_err(io)?);
    if !sums.lines().any(|line| line.split_whitespace().eq([sum.as_str(), release.archive_name.as_str()])) {
        let _ = std::fs::remove_file(&archive);
        return Err("the download is damaged (its checksum is wrong); try again".into());
    }
    step("unpack", None);
    output(crate::spawn::command(crate::update::system("tar")).arg("-xf").arg(&archive).arg("-C").arg(work.join("new")))?;
    let _ = std::fs::remove_file(&archive);
    // The archive holds one folder, named after the release.
    let unpacked = work.join("new").join(release.archive_name.trim_end_matches(".tar.gz").trim_end_matches(".zip"));
    step("test", None);
    let inside = exe().strip_prefix(&install.root).map_err(|e| e.to_string())?.to_path_buf();
    output(crate::spawn::command(unpacked.join(&inside)).arg("--version")).map_err(|e| format!("the new version does not run here: {e}"))?;

    step("install", None);
    let old = work.join(format!("old-{}", std::process::id()));
    replace(&unpacked, &install.root, &old).map_err(|e| format!("cannot replace Herdr's files (nothing changed): {e}"))?;
    let _ = std::fs::remove_dir_all(work.join("new"));
    step("core", None);
    let core = restart_core(&exe());
    clean();
    Ok(json!({ "version": release.version, "core": core.err() }))
}

/// Moves every file of `new` into `root`; the files it replaces go to `old`.
/// On an error everything moves back.
fn replace(new: &Path, root: &Path, old: &Path) -> std::io::Result<()> {
    let mut done: Vec<PathBuf> = Vec::new();
    let result = (|| {
        for file in files(new)? {
            let (target, aside) = (root.join(&file), old.join(&file));
            if target.exists() {
                std::fs::create_dir_all(aside.parent().expect("has a parent"))?;
                std::fs::rename(&target, &aside)?;
            }
            done.push(file.clone());
            std::fs::create_dir_all(target.parent().expect("has a parent"))?;
            std::fs::rename(new.join(&file), &target)?;
        }
        Ok(())
    })();
    if result.is_err() {
        for file in done.iter().rev() {
            let _ = std::fs::remove_file(root.join(file));
            let _ = std::fs::rename(old.join(file), root.join(file));
        }
    }
    result
}

/// The running core is the old program until it restarts; its terminals stay.
fn restart_core(app: &Path) -> Result<(), String> {
    let core = app.with_file_name(format!("herdr-core{}", std::env::consts::EXE_SUFFIX));
    let new = output(crate::spawn::command(&core).arg("--version"))?;
    let status = output(crate::spawn::command(&core).args(["--json", "server", "status"]))?;
    let running = serde_json::from_str::<Value>(&status).ok().and_then(|s| s["version"].as_str().map(str::to_owned));
    if running.is_some_and(|running| crate::update::newer(new.trim().trim_start_matches("hc "), &running)) {
        output(crate::spawn::command(&core).args(["server", "restart"]))?;
    }
    Ok(())
}

/// Removes what earlier updates left. On Windows a file still running stays
/// for a later start.
pub fn clean() {
    if let Ok(install) = Install::find() {
        let _ = std::fs::remove_dir_all(install.root.join(WORK));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_release_must_hold_this_machines_archive_and_the_checksums() {
        let asset = |name: &str| json!({ "name": name, "browser_download_url": format!("https://x/{name}") });
        let mut release = json!({ "tag_name": "v1.2.0", "html_url": "p", "body": "n", "assets": [asset(&archive_name("v1.2.0")), asset("SHA256SUMS")] });
        let parsed = parse(&release).unwrap().unwrap();
        assert_eq!(parsed.archive, format!("https://x/{}", archive_name("v1.2.0")));
        release["assets"].as_array_mut().unwrap().remove(0);
        assert!(parse(&release).err().unwrap().contains("has no herdr-portable-v1.2.0"));
        release["assets"] = json!([]);
        assert!(parse(&release).unwrap().is_none(), "its files are still being built");
    }

    #[test]
    fn replacing_moves_old_files_aside_and_a_failure_puts_them_back() {
        let dir = super::super::scratch("replace");
        let write = |path: &str, text: &str| {
            let path = dir.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        };
        let read = |path: &str| std::fs::read_to_string(dir.join(path)).ok();
        write("app/herdr-app", "1");
        write("app/lib/a", "1");
        write("app/mine", "kept");
        write("new/herdr-app", "2");
        write("new/lib/a", "2");
        write("new/lib/b", "2");
        replace(&dir.join("new"), &dir.join("app"), &dir.join("old")).unwrap();
        assert_eq!([read("app/herdr-app"), read("app/lib/a"), read("app/lib/b"), read("app/mine")].map(Option::unwrap), ["2", "2", "2", "kept"]);
        assert_eq!(read("old/herdr-app").as_deref(), Some("1"));

        // `z` can't take its place: a folder with something in it has that name in `old`.
        write("new/herdr-app", "3");
        write("new/z", "3");
        write("app/z", "1");
        write("old2/z/blocker", "");
        assert!(replace(&dir.join("new"), &dir.join("app"), &dir.join("old2")).is_err());
        assert_eq!(read("app/herdr-app").as_deref(), Some("2"));
        assert_eq!(read("app/z").as_deref(), Some("1"));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
