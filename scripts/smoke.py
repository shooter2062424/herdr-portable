#!/usr/bin/env python3
"""Runs an unpacked portable release the way a person would, in a scratch home.

    scripts/smoke.py <unpacked folder> [--window]

Checks that the hooks of Claude Code and Gemini report their session, that after the core and its
terminals are lost (what a reboot does) an open session comes back and one the
person quit does not, that agents get the skill to control Herdr, and that the
updater replaces a running copy. --window also opens the app (needs a display),
checks that it starts the core packed beside it, and loads every bundled mod.
Both are stand-ins that run the hook like the real one, and print their
arguments when they are resumed.
"""

import hashlib
import json
import os
import pathlib
import platform
import shutil
import subprocess
import sys
import tarfile
import tempfile
import time

WINDOWS = os.name == "nt"
EXE = ".exe" if WINDOWS else ""
SESSION = "53231f3f-316b-4360-8fc2-0ebbf37c138b"

CLAUDE = """
import json, os, subprocess, sys, time
if "--resume" in sys.argv:
    print("RESUMED", *sys.argv[1:], flush=True)
else:
    event = {"hook_event_name": "SessionStart", "source": "startup", "session_id": %(session)r, "cwd": os.getcwd()}
    env = {**os.environ, "CLAUDE_PID": str(os.getpid()), "CLAUDE_CODE_ENTRYPOINT": "cli"}
    subprocess.run([%(app)r, "agent-hook"], env=env, input=json.dumps(event), text=True, check=True)
    print("CLAUDE IS OPEN", flush=True)
    if "quit" in sys.argv:
        sys.exit()
time.sleep(600)
"""

# Runs what its settings say at the start of a session, through a shell, as Gemini CLI does.
GEMINI = """
import json, os, pathlib, subprocess, sys, time
if "--resume" in sys.argv:
    print("RESUMED", *sys.argv[1:], flush=True)
else:
    settings = json.loads(pathlib.Path(%(settings)r).read_text(encoding="utf-8"))
    command = settings["hooks"]["SessionStart"][0]["hooks"][0]["command"]
    shell = ["powershell.exe", "-NoProfile", "-Command"] if os.name == "nt" else ["bash", "-c"]
    event = {"hook_event_name": "SessionStart", "source": "startup", "session_id": %(session)r, "cwd": os.getcwd()}
    subprocess.run([*shell, command], input=json.dumps(event), stdout=subprocess.PIPE, text=True, check=True)
    print("GEMINI IS OPEN", flush=True)
time.sleep(600)
"""


def until(what, check, seconds=60):
    """Polls `check` until it returns something true."""
    deadline = time.time() + seconds
    while time.time() < deadline:
        value = check()
        if value:
            print(f"ok: {what}", flush=True)
            return value
        time.sleep(0.3)
    sys.exit(f"FAILED: {what}")


class Portable:
    def __init__(self, folder, root):
        self.folder = folder
        mac = folder / "Herdr.app/Contents/MacOS"
        self.bin = mac if mac.is_dir() else folder
        self.app = self.bin / ("Herdr" if mac.is_dir() else f"herdr-app{EXE}")
        self.core = self.bin / f"herdr-core{EXE}"
        self.root = root
        fake = root / "bin"
        for made in (fake, root / ".claude", root / ".gemini", root / "run", root / "app"):
            made.mkdir(mode=0o700)
        for name, code in (("claude", CLAUDE), ("gemini", GEMINI)):
            (fake / f"{name}.py").write_text(code % {"session": SESSION, "app": str(self.app), "settings": str(root / ".gemini/settings.json")}, encoding="utf-8")
            if WINDOWS:
                (fake / f"{name}.cmd").write_text(f'@"{sys.executable}" "%~dp0{name}.py" %*\r\n')
            else:
                (fake / name).write_text(f'#!/bin/sh\nexec "{sys.executable}" "$(dirname "$0")/{name}.py" "$@"\n')
                (fake / name).chmod(0o755)
        # No welcome over the window.
        (root / "app/shared.json").write_text('{"frame.welcomed": "smoke"}')
        self.path = os.pathsep.join([str(fake), os.environ["PATH"]])
        self.env = {
            **os.environ,
            "PATH": self.path,
            "HC_SESSION": f"smoke-{os.getpid()}",
            "XDG_STATE_HOME": str(root / "state"),
            "XDG_CONFIG_HOME": str(root / "config"),
            "XDG_RUNTIME_DIR": str(root / "run"),
            "HERDR_APP_HOME": str(root / "app"),
            "CLAUDE_CONFIG_DIR": str(root / ".claude"),
            "GEMINI_CLI_HOME": str(root),
            "HERDR_APP_NO_SOUND": "1",
        }
        if not WINDOWS:
            self.env["HOME"] = str(root)
        for inherited in ("HC_TERMINAL_ID", "HC_TERMINAL_SOCKET", "HC_SOCKET", "OSC7577_TOKEN", "CLAUDE_CODE_ENTRYPOINT"):
            self.env.pop(inherited, None)

    def run(self, *argv, **options):
        env = {**self.env, **options.pop("env", {})}
        done = subprocess.run([str(a) for a in argv], env=env, capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=120, **options)
        if done.returncode:
            sys.exit(f"FAILED: {argv}: {done.stdout}{done.stderr}")
        return done.stdout

    def hc(self, *args):
        return json.loads(self.run(self.core, "--json", *args))

    def call(self, method, params):
        request = json.dumps({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}) + "\n"
        with subprocess.Popen([str(self.core), "connect"], env=self.env, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, encoding="utf-8") as core:
            core.stdin.write(request)
            core.stdin.flush()
            reply = json.loads(core.stdout.readline())
            core.kill()
        if "error" in reply:
            sys.exit(f"FAILED: {method}: {reply['error']}")
        return reply["result"]

    def text(self, terminal):
        return self.run(self.core, "read", terminal, "--lines", "50")

    def reboot(self):
        """Kills the core and the process holding the terminals, without warning."""
        status = self.hc("server", "status")
        for pid in (status["pid"], status["holder"]["pid"]):
            if WINDOWS:
                subprocess.run(["taskkill", "/F", "/PID", str(pid)], check=True, capture_output=True)
            else:
                os.kill(pid, 9)
        time.sleep(1)


def elevated():
    if WINDOWS:
        import ctypes

        return bool(ctypes.windll.shell32.IsUserAnAdmin())
    return os.geteuid() == 0


def resume(p):
    if elevated():
        print("SKIPPED: resume. herdr-core does not resume programs when it runs elevated; run this as a normal user")
        return
    agents = json.loads(p.run(p.app, "portable", "agents", "install", "gemini"))["harnesses"]
    if next(a for a in agents if a["id"] == "gemini")["resume"]["state"] != "installed":
        sys.exit(f"FAILED: the Gemini integration was not installed: {agents}")
    print("ok: the Gemini integration is installed")
    terminals = []
    for how in ("claude", "claude quit", "gemini"):
        t = p.call("terminal.run", {"argv": [], "keep": True, "env": {"PATH": p.path}})["address"]
        terminals.append(t)
        time.sleep(3 if WINDOWS else 1)
        p.hc("send", t, how)
        until(f"`{how}` started in {t}", lambda: f"{how.split()[0].upper()} IS OPEN" in p.text(t))
    time.sleep(6)  # core forgets a program two seconds after it ends
    p.reboot()
    for what, t in (("Claude", terminals[0]), ("Gemini", terminals[2])):
        until(f"the open {what} session is resumed", lambda: f"RESUMED --resume {SESSION}" in p.text(t).replace("\n", " "))
    if "RESUMED" in p.text(terminals[1]):
        sys.exit("FAILED: a session the person quit came back")
    print("ok: the quit session stays closed")


def update(p):
    """The updater against a release on disk: this same build, called v9.9.9."""
    system = {"win32": "windows", "darwin": "macos"}.get(sys.platform, "linux")
    machine = {"AMD64": "x86_64", "arm64": "aarch64"}.get(platform.machine(), platform.machine())
    name = f"herdr-portable-v9.9.9-{system}-{machine}"
    release = p.root / "release"
    copy = p.root / "installed"
    marker = "Herdr.app/Contents/Resources/herdr-portable.json" if system == "macos" else "herdr-portable.json"
    shutil.copytree(p.folder, copy, symlinks=True)
    shutil.copytree(p.folder, release / name, symlinks=True)
    (copy / marker).write_text('{"version":"v1.0.0"}')
    (release / name / marker).write_text('{"version":"v9.9.9"}')
    if system == "linux":
        archive = release / f"{name}.tar.gz"
        with tarfile.open(archive, "w:gz", compresslevel=1) as tar:
            tar.add(release / name, name)
    else:
        archive = release / f"{name}.zip"
        tar = os.path.join(os.environ["SYSTEMROOT"], "System32", "tar.exe") if WINDOWS else "tar"
        subprocess.run([tar, "-a", "-cf", str(archive), "-C", str(release), name], check=True)
    digest = hashlib.sha256(archive.read_bytes()).hexdigest()
    assets = [archive, release / "SHA256SUMS"]
    latest = release / "latest.json"
    latest.write_text(json.dumps({"tag_name": "v9.9.9", "assets": [{"name": a.name, "browser_download_url": a.as_uri()} for a in assets]}))
    env = {"HERDR_PORTABLE_LATEST": latest.as_uri()}
    app = copy / p.app.relative_to(p.folder)

    assets[1].write_text(f"{'0' * 64}  {archive.name}\n")
    refused = subprocess.run([str(app), "portable", "update", "apply"], env={**p.env, **env}, capture_output=True, text=True)
    if refused.returncode == 0 or "damaged" not in refused.stderr:
        sys.exit(f"FAILED: a damaged download was not refused: {refused.stdout}{refused.stderr}")
    print("ok: a damaged download is refused")

    assets[1].write_text(f"{digest}  {archive.name}\n")
    if not json.loads(p.run(app, "portable", "update", "check", env=env))["newer"]:
        sys.exit("FAILED: the newer release was not seen")
    print("ok:", p.run(app, "portable", "update", "apply", env=env).replace("\n", " "))
    if json.loads((copy / marker).read_text())["version"] != "v9.9.9":
        sys.exit("FAILED: the files were not replaced")
    if json.loads(p.run(app, "portable", "update", "check", env=env))["newer"]:
        sys.exit("FAILED: it offers the version it has")
    print("ok: the updated copy runs and is up to date")


def bundled_mods(p):
    mods = sorted(m.parent for m in (p.root / "app/mods").glob("*/mod.json"))
    for mod in mods:
        p.run(p.app, "check", mod)
    print(f"ok: all {len(mods)} bundled mods load")


def main():
    folder = pathlib.Path(sys.argv[1]).resolve()
    # Windows resumes only with its state inside the person's own profile.
    # Elsewhere a short path: macOS allows sockets 103 bytes, its own temp folder takes half.
    base = pathlib.Path.home() if WINDOWS else "/tmp"
    with tempfile.TemporaryDirectory(prefix="hsmoke", dir=base, ignore_cleanup_errors=True) as root:
        p = Portable(folder, pathlib.Path(root).resolve())
        print(p.run(p.core, "--version").strip(), "/", p.run(p.app, "--version").strip())
        window = None
        fresh = json.loads(p.run(p.app, "portable", "agents", "status", env={"HERDR_APP_HOME": str(p.root / "never-opened")}))
        if not fresh["harnesses"]:
            sys.exit("FAILED: agents status before the window ever opened")
        print("ok: agents status answers before the window ever opened")
        try:
            if "--window" in sys.argv:
                answers = lambda: subprocess.run([str(p.app), "status"], env=p.env, capture_output=True).returncode == 0
                window = subprocess.Popen([str(p.app)], env=p.env)
                until("the window opens", answers)
                pid = p.hc("server", "status")["pid"]
                exe = os.readlink(f"/proc/{pid}/exe")
                until("the app started the core beside it", lambda: exe in (str(p.core), str(p.bin / "hc")))
                hooks = json.loads((p.root / ".claude/settings.json").read_text())["hooks"]
                until("the Claude Code hook is installed", lambda: hooks["SessionStart"][0]["hooks"][0]["command"] == str(p.app))
                until("agents have the Herdr skill", lambda: (p.root / ".claude/skills/herdr-portable/SKILL.md").is_file())
                status = json.loads(p.run(p.app, "status"))
                if status["layout"] != "studio" or status["errors"]:
                    sys.exit(f"FAILED: the window has errors: {status}")
                print("ok: the Studio layout shows without errors")
                bundled_mods(p)
            resume(p)
            update(p)
            if window:
                until("the window is still there", answers)
                p.run(p.app, "do", "space.new", json.dumps({"name": "demo", "folder": str(p.root / "bin")}))
                p.run(p.app, "do", "tab.new", json.dumps({"name": "Flow", "mod": "agent-flow", "props": {"example": "platform", "view": "map"}}))
                time.sleep(5)
                p.run(p.app, "shot", pathlib.Path.cwd() / "smoke.png")
        finally:
            if window:
                window.kill()
                window.wait()
            for t in p.hc("ls")["terminals"]:
                p.hc("kill", t["address"])
            subprocess.run([str(p.core), "server", "stop"], env=p.env, capture_output=True)


main()
