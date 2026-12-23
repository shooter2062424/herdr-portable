// Hands a goal to a lead agent. Herdr's own skill (herdr-portable) tells it how to
// split the work, start workers in their own worktrees and wait for them.
import { v_flex, h_flex, InputState } from "gpui-base";
import { focused, knownAgents, run, theme, spaces } from "herdr";
import { button, close, dialog, field, heading, note, reason } from "./kit.js";

const task = (goal, workers) => `You lead a team of agents in Herdr. Follow your herdr-portable skill, section "Coordinate agents".
Goal: ${goal}
Use at most ${workers} workers. First show me the plan (who does what, which files each owns) and wait for my go. Check every result yourself before you merge it, then tell me what changed and how you verified it.`;

export class Orchestrate {
  constructor(cx) {
    this.handle = cx.focus_handle();
    this.goal = InputState.new({ placeholder: "What should be done? For example: add CSV export, with tests and docs" });
    this.goal.on("change", (_e, cx) => cx.notify());
    this.goal.on("submit", () => this.start());
    this.goal.focus();
    this.workers = 3;
    this.agents = null;
    cx.spawn(async (cx) => {
      const machine = spaces().find((s) => s.active)?.machine ?? null;
      try {
        this.agents = (await knownAgents({ on: machine })).filter((a) => a.installed);
      } catch (e) {
        this.agents = [];
        this.error = reason(e);
      }
      this.agent = this.agents[0];
      cx.notify();
    });
  }

  start() {
    const goal = this.goal.value().trim();
    if (!goal || !this.agent) return;
    close();
    const folder = focused()?.cwd;
    run("tab.new", { name: "Lead", argv: this.agent.run, task: task(goal, this.workers), ...(folder ? { folder } : {}) });
  }

  render() {
    const t = theme();
    const pick = (id, text, on, action) => button(t, id, text, action, { primary: on });
    const ready = Boolean(this.agent) && this.goal.value().trim().length > 0;
    return dialog(t, this.handle, "Orchestrate agents", "One agent leads: it plans, starts workers in their own Git worktrees, checks their work and merges it. It asks you before it starts.", [
      heading(t, "Goal"), field(t, this.goal),
      heading(t, "Lead"),
      this.agents === null ? note(t, "Looking for agents…")
        : this.agents.length === 0 ? note(t, this.error ?? "No agent is installed here. Install Claude Code, Codex or another one first.", t.blocked)
          : h_flex().flex_wrap().gap(6).children(this.agents.map((a) => pick(`lead-${a.key}`, a.name, a === this.agent, (_e, cx) => { this.agent = a; cx.notify(); }))),
      heading(t, "Workers, at most"),
      h_flex().gap(6).children([1, 2, 3, 4, 6].map((n) => pick(`workers-${n}`, String(n), n === this.workers, (_e, cx) => { this.workers = n; cx.notify(); }))),
      v_flex().pt(18).gap(8)
        .child(note(t, "Each worker is a full agent and uses your plan's limits. Watch them under Agents, or open Agent flow."))
        .child(h_flex().child(button(t, "start", "Start", () => this.start(), { primary: true, off: !ready }))),
    ]);
  }
}
