// The bottom-left row. Its first button is the updater: it always says which
// version runs, looks for a newer release now and then, and installs it on click.
import { div, svg } from "gpui-kit";
import { h_flex } from "gpui-base";
import { checking, layout, nextCommand, notify, openOverlay, portable, run, setShared, theme } from "herdr";
import { reason } from "./kit.js";
import { UPDATE } from "./update.js";

const EVERY = 60 * 60 * 1000;
const ICON = (name) => `mods/workspace-chrome/${name}.svg`;
const SIZES = { update: { width: 440, height: 390 } };
const find = (node, id) => (node?.id === id ? node : (node?.children ?? []).map((c) => find(c, id)).find(Boolean));

export const open = (view) => openOverlay({ mod: "studio", props: { view }, kind: "dialog", ...(SIZES[view] ?? { width: 720, height: 0.8 }) });

export class Bar {
  constructor(cx) {
    // state: idle, checking, current, available, installing, installed, failed (the check), source
    this.update = { state: "idle" };
    if (checking()) return;
    this.set(cx, this.update);
    cx.spawn((cx) => this.check(cx, true));
    cx.timer.every(EVERY, (cx) => cx.spawn((cx) => this.check(cx, true)));
    cx.spawn(async (cx) => {
      for (;;) {
        const command = await nextCommand();
        if (command === "update") cx.spawn((cx) => this.press(cx));
        else if (command === "install") cx.spawn((cx) => this.install(cx));
        else if (["mods", "orchestrate"].includes(command)) open(command);
        else if (command === "integrations") run("app.settings", { section: "integrations" });
      }
    });
  }

  // The update dialog and Settings show the same state.
  set(cx, update) {
    this.update = update;
    setShared(UPDATE, update);
    cx.notify();
  }

  async check(cx, quiet) {
    if (["checking", "installing", "installed"].includes(this.update.state)) return;
    const before = this.update;
    this.set(cx, { ...before, state: "checking" });
    try {
      const { notes: _long, ...r } = await portable(["update", "check"]);
      this.set(cx, { ...r, state: r.newer ? "available" : "current" });
    } catch (e) {
      // A copy built from source has no releases to follow: nothing to say about it.
      const source = reason(e).includes("not a portable release");
      this.set(cx, source ? { state: "source" } : { ...before, state: before.newer ? "available" : "failed", error: reason(e) });
      if (!quiet) notify({ title: "Couldn't check for updates", body: reason(e), level: "error" });
    }
  }

  async press(cx) {
    const { state } = this.update;
    if (state === "installing" || state === "installed") return open("update");
    if (state === "available") return this.install(cx);
    await this.check(cx, false);
    if (this.update.state === "current") notify({ title: "Up to date", body: `Herdr Portable ${this.update.current}` });
    if (this.update.state === "source") notify({ title: "This copy was built from source", body: "It doesn't update itself." });
  }

  async install(cx) {
    if (this.update.state !== "available") return;
    const wanted = { ...this.update, error: null };
    this.set(cx, { ...wanted, state: "installing" });
    open("update");
    try {
      const r = await portable(["update", "apply"]);
      this.set(cx, { ...wanted, state: "installed", core: r.core });
    } catch (e) {
      this.set(cx, { ...wanted, state: "available", error: reason(e) });
    }
  }

  updateButton(t, narrow) {
    const u = this.update;
    const busy = u.state === "checking" || u.state === "installing";
    const [text, tip] = {
      idle: ["Updates", "Check for updates"],
      checking: ["Checking…", "Looking for a newer release"],
      current: [u.current, `Herdr Portable ${u.current} is the latest. Click to check again.`],
      available: [`Update ${u.latest}`, u.error ? `Didn't install: ${u.error}. Click to try again.` : `You have ${u.current}. Click to download and install ${u.latest}.`],
      installing: ["Installing…", "Click to see how far it is"],
      installed: ["Restart", "Restart Herdr into the new version. Terminals keep running."],
      failed: ["Updates", `Couldn't check: ${u.error}. Click to try again.`],
      source: ["Source build", "This copy isn't a portable release, so it doesn't update itself."],
    }[u.state];
    const lit = u.state === "available" || u.state === "installed";
    return h_flex().id("studio-update").h(24).px(narrow ? 5 : 8).gap(6).min_w(0).items_center().rounded(6).text_size(12)
      .text_color(lit ? t.accent_foreground : t.muted).when(lit, (el) => el.bg(t.accent))
      .hover((s) => (lit ? s.opacity(0.9) : s.bg(t.hover).text_color(t.foreground))).cursor_pointer().tooltip(tip)
      .on_click((_e, cx) => cx.spawn((cx) => this.press(cx)))
      .child(busy ? svg(ICON("spinner")).size(13).spin(900) : svg("mods/studio/update.svg").size(13))
      .when(!narrow, (el) => el.child(div().min_w(0).truncate().child(text)));
  }

  render() {
    const t = theme();
    const narrow = (find(layout(), "sidebar")?.size?.px ?? 268) < 160;
    const tool = (id, icon, tip, action) => h_flex().id(`studio-${id}`).size(24).flex_none().items_center().justify_center().rounded(6)
      .text_color(t.dim).hover((s) => s.bg(t.hover).text_color(t.foreground)).cursor_pointer().tooltip(tip).on_click(action)
      .child(svg(icon).size(14));
    const bar = h_flex().size_full().px(narrow ? 4 : 8).gap(2).items_center().border_t(1).border_color(t.border);
    if (narrow) return bar.justify_center().child(this.updateButton(t, true));
    return bar.child(this.updateButton(t, false)).child(div().flex_1())
      .child(tool("orchestrate", "mods/studio/orchestrate.svg", "Orchestrate agents", () => open("orchestrate")))
      .child(tool("flow", "mods/agent-flow/flow.svg", "Agent flow: who works for whom", () => run("mod.open", { name: "agent-flow" })))
      .child(tool("web", "mods/studio/web.svg", "New web tab", () => run("mod.open", { name: "webtab-new" })))
      .child(tool("mods", "mods/studio/mods.svg", "Mods from GitHub", () => open("mods")))
      .child(tool("setup", "mods/studio/setup.svg", "Integrations: agents and tools", () => run("app.settings", { section: "integrations" })));
  }
}
