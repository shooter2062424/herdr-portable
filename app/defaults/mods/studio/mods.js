// Mods from GitHub. Nothing is installed before its review is shown: a mod is a
// program with the person's own access, and nobody at Herdr checks them.
import { div } from "gpui-kit";
import { h_flex, v_flex, InputState } from "gpui-base";
import { notify, portable, theme } from "herdr";
import { button, dialog, field, heading, note, reason, row } from "./kit.js";

export class Mods {
  constructor(cx) {
    this.handle = cx.focus_handle();
    this.input = InputState.new({ placeholder: "Search, or owner/name of a repository" });
    this.input.on("submit", (_e, cx) => cx.spawn((cx) => this.go(cx)));
    this.input.focus();
    cx.spawn((cx) => this.ask(cx, ["mods", "list"], (r) => { this.mine = r; }));
  }

  // Runs one command, with the dialog busy meanwhile; a failure is shown under the field.
  async ask(cx, args, then) {
    this.busy = true;
    this.error = null;
    cx.notify();
    try {
      then(await portable(args));
    } catch (e) {
      this.error = reason(e);
    }
    this.busy = false;
    cx.notify();
  }

  async go(cx) {
    const text = this.input.value().trim();
    this.review = this.shared = null;
    if (/^(https:\/\/)?(github\.com\/)?[\w.-]+\/[\w.-]+\/?$/.test(text)) return this.look(cx, text);
    await this.ask(cx, ["mods", "search", text], (r) => { this.found = r.items; });
  }

  look(cx, repo) {
    return this.ask(cx, ["mods", "review", repo], (r) => { this.review = r; });
  }

  async install(cx, pkg) {
    await this.ask(cx, ["mods", "install", this.review.repo, pkg.folder], (r) => {
      const broken = r.broken.map((b) => b.mod).join(", ");
      const keys = r.keys_in_use.length ? ` Keys you already use were left alone: ${r.keys_in_use.join(", ")}.` : "";
      notify(broken ? { title: `${broken} doesn't load in this Herdr`, body: "It is installed; remove it here if you don't want it.", level: "error" }
        : { title: `Installed ${r.mods.join(", ")}`, body: `Its RECIPE or README says where it shows.${keys}` });
    });
    if (this.error) return;
    this.review = null;
    await this.ask(cx, ["mods", "list"], (r) => { this.mine = r; });
  }

  reviewed(t) {
    const r = this.review;
    return [
      heading(t, `Review: ${r.repo} at ${r.commit.slice(0, 7)}`),
      note(t, "A mod runs with your access: it can do anything you can. These are the calls its code names; read the repository before you install one you don't know.", t.blocked),
      ...r.packages.map((p) => row(t)
        .child(v_flex().flex_1().min_w(0).child([...p.mods, ...p.layouts].join(", "))
          .child(note(t, `${p.lines} lines. ${p.abilities.length ? `It ${p.abilities.join(", ")}.` : "No programs, network or files found."}`))
          .when(p.taken.length > 0, (el) => el.child(note(t, `Already here from elsewhere: ${p.taken.join(", ")}`, t.blocked))))
        .child(button(t, `install-${p.folder}`, "Install", (_e, cx) => cx.spawn((cx) => this.install(cx, p)), { primary: true, off: this.busy || p.taken.length > 0 }))),
      h_flex().pt(10).child(button(t, "back", "Back", (_e, cx) => { this.review = null; cx.notify(); })),
    ];
  }

  results(t) {
    return [
      heading(t, this.found.length ? "On GitHub, most stars first" : "Nothing found"),
      ...this.found.map((m) => row(t)
        .child(v_flex().flex_1().min_w(0).child(`${m.repo}  ★ ${m.stars}`).child(note(t, `${m.about ?? ""}${m.license ? "" : " (no license)"}`)))
        .child(button(t, `review-${m.repo}`, "Review", (_e, cx) => cx.spawn((cx) => this.look(cx, m.repo)), { off: this.busy }))),
    ];
  }

  installed(t) {
    const act = (args, then) => (_e, cx) => cx.spawn((cx) => this.ask(cx, args, then));
    return [
      heading(t, "Installed from GitHub"),
      ...(this.mine.installed.length ? this.mine.installed.map((m) => row(t)
        .child(v_flex().flex_1().min_w(0).child(m.mods.join(", ")).child(note(t, `${m.id} at ${String(m.commit).slice(0, 7)}`)))
        .child(button(t, `update-${m.id}`, "Look for update", (_e, cx) => cx.spawn((cx) => this.look(cx, m.repo)), { off: this.busy }))
        .child(button(t, `remove-${m.id}`, "Remove", act(["mods", "remove", m.id], (r) => { this.mine = r; }), { off: this.busy }))) : [note(t, "None yet.")]),
      heading(t, "Yours, to share"),
      ...(this.mine.yours.length ? this.mine.yours.map((name) => row(t)
        .child(div().flex_1().child(name))
        .child(button(t, `share-${name}`, "Prepare to share", act(["mods", "share", name], (r) => { this.shared = r; }), { off: this.busy }))) : [note(t, "Mods you make or duplicate appear here.")]),
    ];
  }

  render() {
    const t = theme();
    return dialog(t, this.handle, "Mods", "Panels, layouts and tools other people made (GitHub topic herdr-mod).", [
      h_flex().gap(8).child(div().flex_1().child(field(t, this.input))).child(button(t, "go", this.busy ? "Working…" : "Search", (_e, cx) => cx.spawn((cx) => this.go(cx)), { off: this.busy })),
      ...(this.error ? [note(t, this.error, t.blocked)] : []),
      ...(this.shared ? [heading(t, `Ready to look over: ${this.shared.folder}`), ...this.shared.steps.map((s, i) => note(t, `${i + 1}. ${s}`))] : []),
      ...(this.review ? this.reviewed(t) : this.found ? this.results(t) : this.mine ? this.installed(t) : []),
      ...(this.found && !this.review ? [h_flex().pt(10).child(button(t, "mine", "Back to installed", (_e, cx) => { this.found = null; cx.notify(); }))] : []),
    ]);
  }
}
