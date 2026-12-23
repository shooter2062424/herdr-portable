// Agent control (the skill agents read to drive Herdr) and the programs the bundled tools need.
import { div } from "gpui-kit";
import { h_flex, v_flex } from "gpui-base";
import { exec, notify, portable, theme, window } from "herdr";
import { button, dialog, heading, note, reason, row } from "./kit.js";

// What each program is for, and how it's asked for its version.
const TOOLS = [
  { name: "Git", ask: ["git", "--version"], use: "Git panel, worktrees, mods from GitHub", win: "winget install Git.Git", mac: "brew install git", linux: "sudo apt install git" },
  { name: "ripgrep", ask: ["rg", "--version"], use: "Project search, go to file", win: "winget install BurntSushi.ripgrep.MSVC", mac: "brew install ripgrep", linux: "sudo apt install ripgrep" },
  { name: "Node.js 22+", ask: ["node", "--version"], least: 22, use: "Web tab, agent flow", win: "winget install OpenJS.NodeJS.LTS", mac: "brew install node", linux: "https://nodejs.org" },
  { name: "GitHub CLI", ask: ["gh", "--version"], use: "Issues, pull request and CI marks", win: "winget install GitHub.cli", mac: "brew install gh", linux: "https://cli.github.com" },
];

export class Setup {
  constructor(cx) {
    this.handle = cx.focus_handle();
    this.handle.focus();
    this.tools = {};
    cx.spawn((cx) => this.agents(cx, "status"));
    for (const tool of TOOLS) cx.spawn((cx) => this.look(cx, tool));
  }

  async agents(cx, action) {
    this.busy = true;
    cx.notify();
    try {
      this.targets = (await portable(["agents", action])).targets;
      if (action === "install") notify({ title: "Agent control is installed", body: "Agents started from now on know how to use Herdr." });
    } catch (e) {
      notify({ title: "Agent control", body: reason(e), level: "error" });
    }
    this.busy = false;
    cx.notify();
  }

  async look(cx, tool) {
    const [program, ...args] = tool.ask;
    const r = await exec(program, args, { timeout: 10000 }).catch(() => null);
    const version = r?.code === 0 ? r.stdout.match(/\d+(\.\d+)+/)?.[0] ?? "found" : null;
    this.tools[tool.name] = { version, ok: Boolean(version) && (!tool.least || parseInt(version, 10) >= tool.least) };
    cx.notify();
  }

  render() {
    const t = theme();
    const system = { windows: "win", macos: "mac" }[window()?.platform] ?? "linux";
    const words = { installed: ["Installed", t.done], outdated: ["Needs a reinstall", t.blocked], missing: ["Not installed", t.blocked] };
    return dialog(t, this.handle, "Agent control and tools", "Agent control is a skill that teaches coding agents to drive this window, start other agents and share the browser tab. Herdr keeps it up to date at every start.", [
      heading(t, "Agent control"),
      ...(this.targets ?? []).map((a) => row(t)
        .child(v_flex().flex_1().min_w(0).child(a.agents).child(note(t, a.file)))
        .child(a.used ? div().text_size(12).text_color(words[a.state][1]).child(words[a.state][0]) : note(t, "Not used here"))),
      h_flex().pt(10).gap(8)
        .child(button(t, "reinstall", this.busy ? "Working…" : "Install or reinstall", (_e, cx) => cx.spawn((cx) => this.agents(cx, "install")), { primary: true, off: this.busy }))
        .child(button(t, "remove", "Remove", (_e, cx) => cx.spawn((cx) => this.agents(cx, "remove")), { off: this.busy })),
      note(t, "To keep it off, set \"agent_control\": false in settings.json."),
      heading(t, "Programs the tools use"),
      ...TOOLS.map((tool) => {
        const have = this.tools[tool.name];
        return row(t)
          .child(v_flex().flex_1().min_w(0).child(tool.name).child(note(t, have && !have.ok ? `${tool.use}. Install: ${tool[system]}` : tool.use)))
          .child(div().text_size(12).text_color(!have ? t.dim : have.ok ? t.done : t.blocked).child(!have ? "…" : have.version ? `${have.version}${have.ok ? "" : ", too old"}` : "Missing"));
      }),
      note(t, "The web tab also needs Chrome, Edge, Brave or Chromium."),
    ]);
  }
}
