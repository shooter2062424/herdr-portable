// The look shared by Studio's dialogs.
import { div } from "gpui-kit";
import { h_flex, v_flex, Input } from "gpui-base";
import { closeOverlay, props } from "herdr";

export const close = () => closeOverlay(props().overlay);

export function button(t, id, text, action, { primary = false, off = false } = {}) {
  return h_flex().id(id).flex_none().h(28).px(12).items_center().rounded(7).text_size(12.5)
    .border_1().border_color(primary ? t.solid : t.input).bg(primary ? t.solid : t.raised)
    .text_color(primary ? t.solid_foreground : t.foreground)
    .when(off, (el) => el.opacity(0.5))
    .when(!off, (el) => el.cursor_pointer().hover((s) => s.opacity(0.88)).on_click(action))
    .child(text);
}

export const note = (t, text, color) => div().text_size(12).line_height("17px").text_color(color ?? t.dim).child(text);
export const heading = (t, text) => div().pt(14).pb(4).text_size(12).font_medium().text_color(t.muted).child(text);
export const row = (t) => h_flex().w_full().py(8).gap(12).items_center().border_b(1).border_color(t.border);
export const field = (t, input) => Input.new(input).w_full().h(32).px(10).rounded(8).border_1().border_color(t.input).bg(t.background).text_size(12.8).text_color(t.foreground);

// A dialog: its title, what goes under it, and a body that scrolls.
export function dialog(t, handle, title, about, body) {
  return v_flex().id("studio").size_full().min_h(0).p(18).gap(8).bg(t.popover).text_color(t.foreground).text_size(13)
    .track_focus(handle).on_key_down((e, cx) => { if (e.key === "escape") { close(); cx.stop_propagation(); } })
    .child(h_flex().flex_none().items_center()
      .child(div().flex_1().text_size(15).font_semibold().child(title))
      .child(div().text_size(11).text_color(t.dim).child("Esc")))
    .child(note(t, about))
    .child(v_flex().id("studio-body").flex_1().min_h(0).overflow_y_scrollbar().children(body));
}

export const reason = (e) => String(e?.message ?? e).replace(/^Error: /, "");
