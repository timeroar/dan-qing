use super::*;
use std::sync::{Arc, LazyLock};

pub const LEFT: f32 = 216.;
pub const RIGHT: f32 = 340.;

pub fn field(
    initial: &str,
    hint: &str,
    w: &mut Window,
    cx: &mut Context<Studio>,
) -> Entity<InputState> {
    cx.new(|cx| {
        InputState::new(w, cx)
            .placeholder(hint.to_string())
            .default_value(initial.to_string())
    })
}
pub fn row() -> Div {
    div().flex().flex_row().items_center()
}
pub fn col() -> Div {
    div().flex().flex_col()
}
pub fn label(text: impl Into<SharedString>) -> Div {
    div().child(text.into())
}
pub fn title(text: impl Into<SharedString>) -> Div {
    label(text)
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(TEXT))
        .text_size(px(14.))
}
pub fn small(text: impl Into<SharedString>) -> Div {
    label(text).text_size(px(12.)).text_color(rgb(MUTED))
}
/// Read-only text the user can drag-select with the mouse and copy with
/// Ctrl/Cmd+C. The window root already mounts the text selection layer.
pub fn selectable(
    id: impl Into<ElementId>,
    text: impl Into<SharedString>,
    cx: &Context<Studio>,
) -> Div {
    div()
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|s, _: &MouseDownEvent, window, cx| {
                // Nothing focused means keystrokes skip the root's key context,
                // so Ctrl/Cmd+C would not copy the selection. Focus the studio
                // surface instead; a focused input keeps its own focus.
                if window.focused(cx).is_none() {
                    window.focus(&s.text_focus, cx);
                }
            }),
        )
        .child(gpui_kit::base::SelectableText::new(id, text))
}
pub fn spacer() -> Div {
    div().flex_1()
}
pub fn separator() -> Div {
    div().h(px(20.)).w(px(1.)).bg(rgb(LINE))
}
pub fn rule() -> Div {
    div().h(px(1.)).w_full().flex_shrink_0().bg(rgb(LINE))
}
pub fn icon(name: I, size: f32, color: u32) -> Icon {
    Icon::new(name).size(px(size)).text_color(rgb(color))
}
fn logo() -> impl IntoElement {
    // Keep both brush colors intact. GPUI's Icon treats SVGs as a tintable mask.
    static LOGO: LazyLock<Arc<Image>> = LazyLock::new(|| {
        Arc::new(Image::from_bytes(
            ImageFormat::Png,
            include_bytes!("../../assets/logo/danqing-final-64.png").to_vec(),
        ))
    });
    img(LOGO.clone()).size(px(32.)).flex_shrink_0()
}
pub fn masthead(cx: &App) -> Div {
    row()
        .h(px(62.))
        .px(px(19.))
        .gap(px(14.))
        .flex_shrink_0()
        .border_b_1()
        .border_color(rgb(LINE))
        .bg(rgb(PANEL))
        .child(
            row()
                .w(px(182.))
                .gap(px(10.))
                .child(logo())
                .child(title(tr(cx).app).text_size(px(19.))),
        )
        .child(separator())
}

pub fn click(
    id: impl Into<ElementId>,
    cx: &Context<Studio>,
    action: impl Fn(&mut Studio, &mut Window, &mut Context<Studio>) + 'static,
) -> Stateful<Div> {
    row()
        .id(id)
        .cursor_pointer()
        .hover(|h| h.bg(rgb(HOVER)))
        .on_click(cx.listener(move |s, _, w, cx| {
            action(s, w, cx);
            cx.notify();
        }))
}

pub fn icon_button(
    id: impl Into<ElementId>,
    name: I,
    hint: &'static str,
    cx: &Context<Studio>,
    action: impl Fn(&mut Studio, &mut Window, &mut Context<Studio>) + 'static,
) -> Button {
    Button::new(id)
        .ghost()
        .small()
        .icon(icon(name, 16., MUTED))
        .tooltip(hint)
        .on_click(cx.listener(move |s, _, w, cx| {
            action(s, w, cx);
            cx.notify();
        }))
}

pub fn choice(
    id: impl Into<ElementId>,
    name: impl Into<SharedString>,
    active: bool,
    cx: &Context<Studio>,
    action: impl Fn(&mut Studio, &mut Window, &mut Context<Studio>) + 'static,
) -> Stateful<Div> {
    click(id, cx, action)
        .flex_1()
        .h(px(32.))
        .justify_center()
        .text_size(px(12.))
        .rounded(px(7.))
        .border_1()
        .border_color(rgb(if active { BORDER } else { LINE }))
        .bg(rgb(if active { TINT } else { SURFACE }))
        .text_color(rgb(if active { ACCENT } else { MUTED }))
        .child(name.into())
}
pub fn badge(text: impl Into<SharedString>) -> Div {
    small(text)
        .text_size(px(11.))
        .text_color(rgb(ACCENT))
        .px(px(6.))
        .py(px(2.))
        .rounded(px(5.))
        .bg(rgb(TINT))
}
pub fn chip(
    id: impl Into<ElementId>,
    name: impl Into<SharedString>,
    active: bool,
    cx: &Context<Studio>,
    action: impl Fn(&mut Studio, &mut Window, &mut Context<Studio>) + 'static,
) -> Stateful<Div> {
    click(id, cx, action)
        .flex_shrink_0()
        .h(px(27.))
        .px(px(8.))
        .justify_center()
        .text_size(px(12.))
        .rounded(px(6.))
        .bg(rgb(if active { TINT } else { SURFACE }))
        .text_color(rgb(if active { ACCENT } else { MUTED }))
        .child(name.into())
}

pub fn slide_bar(
    id: &'static str,
    handle: &ScrollHandle,
    content: Div,
    cx: &Context<Studio>,
) -> Div {
    let ui = tr(cx);
    let left = handle.clone();
    let right = handle.clone();
    row()
        .min_w_0()
        .w_full()
        .gap(px(2.))
        .child(icon_button(
            (id, 0usize),
            I::ChevronLeft,
            ui.scroll_left,
            cx,
            move |_, _, _| {
                let mut offset = left.offset();
                offset.x = (offset.x + px(225.)).min(px(0.));
                left.set_offset(offset);
            },
        ))
        .child(
            content
                .id(id)
                .flex_1()
                .min_w_0()
                .overflow_x_scroll()
                .track_scroll(handle),
        )
        .child(icon_button(
            (id, 1usize),
            I::ChevronRight,
            ui.scroll_right,
            cx,
            move |_, _, _| {
                let mut offset = right.offset();
                offset.x = (offset.x - px(225.)).max(-right.max_offset().x);
                right.set_offset(offset);
            },
        ))
}
