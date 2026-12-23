// The update as it happens: a bar that follows the download, and what comes after it.
// It only watches. The bar at the bottom left does the work, so closing this stops nothing.
import { div, svg } from "gpui-kit";
import { h_flex, v_flex } from "gpui-base";
import { portable, run, shared, theme } from "herdr";
import { button, close, dialog, note } from "./kit.js";

export const UPDATE = "portable.update";

// Each step, and the part of the bar that is full when it ends. The download is the only long one.
const STEPS = [
  ["download", "Download", 0.8],
  ["check", "Check the download", 0.84],
  ["unpack", "Unpack", 0.9],
  ["test", "Try the new version", 0.94],
  ["install", "Put it in place", 0.97],
  ["core", "Update herdr-core", 1],
];
const MB = (bytes) => (bytes / 1e6).toFixed(1);

export class Update {
  constructor(cx) {
    this.handle = cx.focus_handle();
    this.handle.focus();
    this.now = { step: "download", have: 0, total: 0 };
    cx.spawn((cx) => this.look(cx));
    cx.timer.every(250, (cx) => {
      if (shared(UPDATE)?.state === "installing") cx.spawn((cx) => this.look(cx));
    });
  }

  async look(cx) {
    const now = await portable(["update", "progress"]).catch(() => null);
    if (now?.step) this.now = now;
    cx.notify();
  }

  part(at) {
    const from = at > 0 ? STEPS[at - 1][2] : 0;
    const { have, total } = this.now;
    return STEPS[at][0] === "download" && total > 0 ? (have / total) * STEPS[at][2] : from;
  }

  render() {
    const t = theme();
    const u = shared(UPDATE) ?? {};
    const done = u.state === "installed", failed = u.state === "available" && Boolean(u.error);
    const at = Math.max(0, STEPS.findIndex(([id]) => id === this.now.step));
    const full = done ? 1 : this.part(at);
    const track = 404; // the dialog's 440 less its padding: a width in px animates natively
    const mark = (i) => {
      const past = done || i < at;
      if (past) return svg("mods/workspace-chrome/check.svg").size(13).text_color(t.done);
      if (i > at) return div().size(5).rounded_full().bg(t.dim).opacity(0.6);
      return failed ? svg("mods/workspace-chrome/x.svg").size(13).text_color(t.blocked) : svg("mods/workspace-chrome/spinner.svg").size(13).text_color(t.accent).spin(900);
    };
    const { have, total } = this.now;
    const title = done ? `Herdr Portable ${u.latest} is installed` : failed ? "The update wasn't installed" : `Updating to ${u.latest ?? "the new version"}`;
    const about = done ? "Restart Herdr to use it. Your terminals keep running."
      : failed ? "Nothing was changed: this version keeps working."
        : `You have ${u.current ?? "an older version"}. Your terminals keep running; you can close this and go on working.`;
    return dialog(t, this.handle, title, about, [
      h_flex().pt(12).pb(6).items_center().justify_between().text_size(12).text_color(t.muted)
        .child(done ? "Done" : STEPS[at][1])
        .child(this.now.step === "download" && total > 0 && !done ? `${MB(have)} of ${MB(total)} MB` : `${Math.round(full * 100)}%`),
      div().w(track).h(6).flex_none().rounded(3).overflow_hidden().bg(t.hover)
        .child(div().id("studio-progress").h(6).rounded(3).bg(failed ? t.blocked : t.accent).w(Math.max(6, Math.round(track * full))).transition("width", 250)),
      v_flex().pt(14).gap(7).children(STEPS.map(([, label], i) => h_flex().gap(9).items_center().text_size(12.5)
        .text_color(i === at && !done ? t.foreground : t.muted)
        .child(h_flex().size(14).flex_none().items_center().justify_center().child(mark(i)))
        .child(label))),
      ...(failed ? [div().pt(12).child(note(t, u.error, t.blocked))] : []),
      ...(done && u.core ? [div().pt(12).child(note(t, `herdr-core takes the new version when it next starts: ${u.core}`))] : []),
      h_flex().pt(16).gap(8).justify_end()
        .child(button(t, "studio-later", done ? "Later" : failed ? "Close" : "Continue in the background", close))
        .when(done, (el) => el.child(button(t, "studio-restart", "Restart Herdr", () => run("app.restart"), { primary: true })))
        .when(failed, (el) => el.child(button(t, "studio-again", "Try again", () => { close(); run("studio.install"); }, { primary: true }))),
    ]);
  }
}
