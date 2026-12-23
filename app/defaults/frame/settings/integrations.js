// Settings, Integrations: what each coding agent has from Herdr, and the button that puts it there.
// The work is done by `herdr-app portable agents` (portable/integrations.rs).
import { div, svg, image } from "gpui-kit";
import { h_flex, v_flex } from "gpui-base";
import { exec, knownAgents, notify, portable, window } from "herdr";

// What each program is for, and how it's asked for its version.
const TOOLS = [
  { name: "Git", ask: ["git", "--version"], use: "Git panel, worktrees, mods from GitHub", win: "winget install Git.Git", mac: "brew install git", linux: "sudo apt install git" },
  { name: "ripgrep", ask: ["rg", "--version"], use: "Project search, go to file", win: "winget install BurntSushi.ripgrep.MSVC", mac: "brew install ripgrep", linux: "sudo apt install ripgrep" },
  { name: "Node.js 22+", ask: ["node", "--version"], least: 22, use: "Web tab, agent flow", win: "winget install OpenJS.NodeJS.LTS", mac: "brew install node", linux: "https://nodejs.org" },
  { name: "GitHub CLI", ask: ["gh", "--version"], use: "Issues, pull request and CI marks", win: "winget install GitHub.cli", mac: "brew install gh", linux: "https://cli.github.com" },
];
const reason = (e) => String(e?.message ?? e).replace(/^Error: /, "");

// One word for the whole agent, from its two halves. "off" halves don't count.
export function summary(agent) {
  const states = [agent.skill.state, ...(agent.resume.by === "hook" ? [agent.resume.state] : [])].filter((s) => s !== "off");
  if (states.includes("unreadable")) return "unreadable";
  if (states.includes("outdated")) return "outdated";
  if (!states.length) return "off";
  if (states.every((s) => s === "installed")) return "installed";
  return states.includes("installed") ? "partly" : "missing";
}

const WORDS = {
  installed: ["Installed", "done"],
  partly: ["Partly installed", "muted"],
  outdated: ["Needs a reinstall", "blocked"],
  missing: ["Not installed", "dim"],
  unreadable: ["Can't read its settings", "blocked"],
  off: ["Turned off", "dim"],
};

export class Integrations {
  constructor(page, cx) {
    this.page = page; // the Settings window: its rows, buttons and toggles
    this.agents = null;
    this.error = null;
    this.busy = null; // the agent being installed
    this.tools = {};
    cx.spawn((cx) => this.load(cx));
    for (const tool of TOOLS) cx.spawn((cx) => this.look(cx, tool));
  }

  async load(cx, command = ["status"]) {
    try {
      const { harnesses } = await portable(["agents", ...command]);
      // Without this list an agent still shows by what it left on the disk.
      this.known ??= await knownAgents().catch(() => []);
      this.agents = harnesses.map((h) => {
        const k = this.known.find((a) => a.key === h.id);
        return { ...h, name: k?.name ?? h.id, icon: k?.icon, tint: k?.tint, tile: k?.tile, color: k?.color, here: Boolean(k?.installed || h.used) };
      });
      this.error = null;
      return true;
    } catch (e) {
      this.error = reason(e);
      return false;
    } finally {
      cx.notify();
    }
  }

  async install(cx, agent) {
    if (this.busy) return;
    this.busy = agent.id;
    cx.notify();
    const done = await this.load(cx, ["install", agent.id]);
    this.busy = null;
    if (done) notify({ title: `${agent.name}: installed`, body: "Sessions you start from now on have it." });
    else {
      notify({ title: `${agent.name}: not installed`, body: this.error, level: "error" });
      await this.load(cx);
    }
    cx.notify();
  }

  // Both switches are on unless settings.json says false.
  async turn(cx, key, on) {
    const failed = await this.page.save((p) => { if (on) delete p[key]; else p[key] = false; });
    if (failed) notify({ ...failed, level: "error" });
    else await this.load(cx, ["sync"]);
    cx.notify();
  }

  async look(cx, tool) {
    const [program, ...args] = tool.ask;
    const r = await exec(program, args, { timeout: 10000 }).catch(() => null);
    const version = r?.code === 0 ? r.stdout.match(/\d+(\.\d+)+/)?.[0] ?? "found" : null;
    this.tools[tool.name] = { version, ok: Boolean(version) && (!tool.least || parseInt(version, 10) >= tool.least) };
    cx.notify();
  }

  about(agent) {
    if (!agent.here) return agent.resume.by ? "Supports control and resume" : "Supports control";
    const skill = { installed: "Can control Herdr", outdated: "Control: written by another copy of Herdr", missing: "Can't control Herdr yet", off: "Control is off" }[agent.skill.state];
    const { by, since, state } = agent.resume;
    const resume = by === "agent" ? `resumes by itself${since ? ` (from version ${since})` : ""}`
      : by === "hook" ? { installed: "resumes after a reboot", outdated: "resume: points at another copy of Herdr", missing: "doesn't resume yet", unreadable: "its settings file has errors", off: "resume is off" }[state]
        : "can't resume after a reboot";
    return `${skill} · ${resume}`;
  }

  icon(t, agent) {
    return h_flex().size(30).flex_none().rounded(8).items_center().justify_center().bg(agent.tile ?? t.raised)
      .opacity(agent.here ? 1 : 0.55)
      .when(Boolean(agent.icon), (el) => el.child(agent.tint ? svg(agent.icon).size(16).text_color(agent.color ?? "#ffffff") : image(agent.icon).size(16)));
  }

  agentRow(t, agent) {
    const state = summary(agent);
    const [word, color] = agent.here ? WORDS[state] : ["Not found", "dim"];
    const working = this.busy === agent.id;
    const error = agent.resume.error;
    return h_flex().id(`st-agent-${agent.id}`).w_full().min_h(56).px(14).py(10).gap(12).items_center()
      .child(this.icon(t, agent))
      .child(v_flex().flex_1().min_w(0).gap(2)
        .child(div().text_size(13.5).text_color(agent.here ? t.foreground : t.muted).child(agent.name))
        .child(div().text_size(12).line_height("17px").text_color(error ? t.blocked : t.muted).child(error ?? this.about(agent))))
      .child(h_flex().flex_none().gap(5).items_center()
        .when(agent.here && state === "installed", (el) => el.child(svg("mods/workspace-chrome/check.svg").size(12).text_color(t.done)))
        .child(div().text_size(12).text_color(t[color]).child(word)))
      .when(agent.here && state !== "off", (el) => el.child(working
        ? h_flex().w(76).justify_center().child(svg("mods/workspace-chrome/spinner.svg").size(14).text_color(t.accent).spin(900))
        : this.page.button(t, `st-agent-install-${agent.id}`, state === "missing" || state === "partly" ? "Install" : "Reinstall", (_e, cx) => cx.spawn((cx) => this.install(cx, agent)))));
  }

  render(t) {
    const page = this.page;
    const system = { windows: "win", macos: "mac" }[window()?.platform] ?? "linux";
    const on = (key) => page.person[key] !== false;
    const here = (this.agents ?? []).filter((a) => a.here), rest = (this.agents ?? []).filter((a) => !a.here);
    const line = (text, color) => div().px(16).py(14).text_size(13).text_color(color ?? t.muted).child(text);
    const list = this.agents ? here.map((a) => this.agentRow(t, a)) : [line(this.error ?? "Looking for coding agents…", this.error ? t.blocked : t.muted)];
    return v_flex().w_full().gap(26)
      .child(page.group(t, "Integrations", [
        page.row(t, "Control Herdr", "A skill that teaches agents to use this window, start other agents and share the browser tab.",
          page.toggle(t, "st-agent-control", on("agent_control"), (_e, cx) => cx.spawn((cx) => this.turn(cx, "agent_control", !on("agent_control"))))),
        page.row(t, "Resume after a reboot", "Agents that need a hook for it get one. The others do it by themselves.",
          page.toggle(t, "st-resume-agents", on("resume_agents"), (_e, cx) => cx.spawn((cx) => this.turn(cx, "resume_agents", !on("resume_agents"))))),
      ]))
      .child(page.group(t, "On this computer", list.length ? list : [line("No supported coding agent was found.")]))
      .when(rest.length > 0, (el) => el.child(page.group(t, "Also supported", rest.map((a) => this.agentRow(t, a)), "Install the agent itself first. Then its integration appears above.")))
      .child(page.group(t, "Programs the tools use", TOOLS.map((tool) => {
        const have = this.tools[tool.name];
        return page.row(t, tool.name, have && !have.ok ? `${tool.use}. Install: ${tool[system]}` : tool.use,
          div().text_size(12).text_color(!have ? t.dim : have.ok ? t.done : t.blocked).child(!have ? "…" : have.version ? `${have.version}${have.ok ? "" : ", too old"}` : "Missing"));
      }), "The web tab also needs Chrome, Edge, Brave or Chromium."));
  }
}
