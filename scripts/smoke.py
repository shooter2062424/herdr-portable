#!/usr/bin/env python3
"""Runs an unpacked portable release the way a person would, in a scratch home.

    scripts/smoke.py <unpacked folder> [--window]

Checks that the app finds the core packed beside it, that Claude Code's hook
labels its terminal, and that after the core and its terminals are lost (what
a reboot does) the session is resumed once in the new shell. --window also
opens the app (needs a display) and checks that it started that core itself.
Claude is a stand-in that prints its arguments.
"""

import json
import os
import pathlib
import subprocess
import sys
import tempfile
import time

WINDOWS = os.name == "nt"
EXE = ".exe" if WINDOWS else ""
SESSION = "53231f3f-316b-4360-8fc2-0ebbf37c138b"


def until(what, check, seconds=60):
    """Polls `check` until it returns something true."""
    deadline = time.time() + seconds
    while time.time() < deadline:
        value = check()
        if value:
            print(f"ok: {what}")
            return value
        time.sleep(0.3)
    sys.exit(f"FAILED: {what}")


class Portable:
    def __init__(self, folder, root):
        mac = folder / "Herdr.app/Contents/MacOS"
        self.bin = mac if mac.is_dir() else folder
        self.app = self.bin / ("Herdr" if mac.is_dir() else f"herdr-app{EXE}")
        self.core = self.bin / f"herdr-core{EXE}"
        self.root = root
        fake = root / "bin"
        for made in (fake, root / ".claude", root / "run"):
            made.mkdir(mode=0o700)
        if WINDOWS:
            (fake / "claude.cmd").write_text("@echo RESUMED %*\r\n")
        else:
            (fake / "claude").write_text('#!/bin/sh\necho RESUMED "$@"\n')
            (fake / "claude").chmod(0o755)
        self.path = os.pathsep.join([str(fake), os.environ["PATH"]])
        self.env = {
            **os.environ,
            "PATH": self.path,
            "HOME": str(root),
            "USERPROFILE": str(root),
            "LOCALAPPDATA": str(root / "local"),
            "HC_SESSION": f"smoke-{os.getpid()}",
            "XDG_STATE_HOME": str(root / "state"),
            "XDG_CONFIG_HOME": str(root / "config"),
            "XDG_RUNTIME_DIR": str(root / "run"),
            "HERDR_APP_HOME": str(root / "app"),
            "CLAUDE_CONFIG_DIR": str(root / ".claude"),
            "HERDR_APP_NO_SOUND": "1",
        }
        for inherited in ("HC_TERMINAL_ID", "HC_TERMINAL_SOCKET", "HC_SOCKET", "CLAUDE_CODE_ENTRYPOINT"):
            self.env.pop(inherited, None)

    def run(self, *argv, **options):
        done = subprocess.run([str(a) for a in argv], env=self.env, capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=60, **options)
        if done.returncode:
            sys.exit(f"FAILED: {argv}: {done.stdout}{done.stderr}")
        return done.stdout

    def hc(self, *args):
        return json.loads(self.run(self.core, "--json", *args))

    def call(self, method, params):
        request = json.dumps({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}) + "\n"
        # Its stdin stays open until the reply: a Windows pipe can't be closed one way.
        with subprocess.Popen([str(self.core), "connect"], env=self.env, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, encoding="utf-8") as core:
            core.stdin.write(request)
            core.stdin.flush()
            reply = json.loads(core.stdout.readline())
            core.kill()
        if "error" in reply:
            sys.exit(f"FAILED: {method}: {reply['error']}")
        return reply["result"]

    def claude_event(self, terminal, **event):
        """What Claude Code does: runs the hook with the event on stdin."""
        env = {**self.env, "HC_TERMINAL_ID": terminal, "CLAUDE_CODE_ENTRYPOINT": "cli"}
        subprocess.run([str(self.app), "agent-hook"], env=env, input=json.dumps(event), text=True, timeout=60, check=True)

    def resume_label(self, terminal):
        return self.hc("get", terminal)["labels"].get("hc.resume")

    def reboot(self):
        """Kills the core and the process holding the terminals, without warning."""
        status = self.hc("server", "status")
        for pid in (status["pid"], status["holder"]["pid"]):
            if WINDOWS:
                subprocess.run(["taskkill", "/F", "/PID", str(pid)], check=True, capture_output=True)
            else:
                os.kill(pid, 9)
        time.sleep(1)


def main():
    folder = pathlib.Path(sys.argv[1]).resolve()
    with tempfile.TemporaryDirectory(prefix="hsmoke", ignore_cleanup_errors=True) as root:
        p = Portable(folder, pathlib.Path(root).resolve())
        print(p.run(p.core, "--version").strip(), "/", p.run(p.app, "--version").strip())
        window = None
        try:
            if "--window" in sys.argv:
                window = subprocess.Popen([str(p.app)], env=p.env)
                until("the window opens", lambda: subprocess.run([str(p.app), "status"], env=p.env, capture_output=True).returncode == 0)
                pid = p.hc("server", "status")["pid"]
                exe = subprocess.run(["readlink", f"/proc/{pid}/exe"], capture_output=True, text=True).stdout.strip()
                until("the app started the core beside it", lambda: exe in (str(p.core), str(p.bin / "hc")))
                hooks = json.loads((p.root / ".claude/settings.json").read_text())["hooks"]
                until("the Claude Code hook is installed", lambda: hooks["SessionStart"][0]["hooks"][0]["command"] == str(p.app))

            run = lambda: p.call("terminal.run", {"argv": [], "keep": True, "env": {"PATH": p.path}})["address"]
            open_agent, quit_agent = run(), run()
            for t in (open_agent, quit_agent):
                p.claude_event(t, hook_event_name="SessionStart", source="startup", session_id=SESSION)
                until(f"{t} is labelled by the hook", lambda: p.resume_label(t) == f"claude --resume {SESSION}")
            p.claude_event(quit_agent, hook_event_name="SessionEnd", reason="prompt_input_exit", session_id=SESSION)
            until("quitting Claude drops the label", lambda: p.resume_label(quit_agent) is None)
            p.claude_event(open_agent, hook_event_name="SessionEnd", reason="other", session_id=SESSION)

            p.reboot()
            resumed = f"RESUMED --resume {SESSION}"
            until("the open session is resumed", lambda: resumed in p.run(p.core, "read", open_agent, "--lines", "50"))
            until("the label is used up", lambda: p.resume_label(open_agent) is None)
            if "RESUMED" in p.run(p.core, "read", quit_agent, "--lines", "50"):
                sys.exit("FAILED: a session the person quit came back")
            print("ok: the quit session stays closed")
            if window:
                until("the window is still there", lambda: subprocess.run([str(p.app), "status"], env=p.env, capture_output=True).returncode == 0)
                p.run(p.app, "shot", pathlib.Path.cwd() / "smoke.png")
        finally:
            if window:
                window.kill()
                window.wait()
            for t in p.hc("ls")["terminals"]:
                p.hc("kill", t["address"])
            subprocess.run([str(p.core), "server", "stop"], env=p.env, capture_output=True)


main()
