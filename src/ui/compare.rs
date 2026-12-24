//! Before/after comparison for results of tools that change an existing image.
use super::*;
use std::{cell::Cell, rc::Rc};

#[derive(Clone)]
pub(super) struct Compare {
    /// Result image being compared.
    pub result: Uuid,
    /// Image the tool started from.
    pub source: Uuid,
    /// Share of the width, from the left, that still shows the source.
    split: Rc<Cell<f32>>,
    dragging: Rc<Cell<bool>>,
    bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
}

impl Compare {
    fn new(result: Uuid, source: Uuid) -> Self {
        Self {
            result,
            source,
            split: Rc::new(Cell::new(0.5)),
            dragging: Rc::new(Cell::new(false)),
            bounds: Rc::new(Cell::new(None)),
        }
    }

    fn move_to(&self, x: Pixels) {
        let Some(b) = self.bounds.get() else { return };
        let width = f32::from(b.size.width);
        if width <= 0. {
            return;
        }
        self.split
            .set(((f32::from(x) - f32::from(b.origin.x)) / width).clamp(0., 1.));
    }
}

impl Studio {
    /// The image a finished tool result was made from, if it is still stored.
    /// Plain text-to-image and chat edits without a tool have no such source.
    pub(super) fn compare_source(&self, result: Uuid) -> Option<Uuid> {
        self.work.sessions.iter().find_map(|session| {
            session.history.iter().find_map(|e| {
                if e.status != Status::Done || !e.results.contains(&result) {
                    return None;
                }
                e.source_tool()?;
                e.refs
                    .first()
                    .copied()
                    .filter(|source| *source != result && self.work.asset(*source).is_some())
            })
        })
    }

    fn toggle_compare(&mut self, result: Uuid) {
        if self.compare.as_ref().is_some_and(|c| c.result == result) {
            self.compare = None;
        } else if let Some(source) = self.compare_source(result) {
            self.compare = Some(Compare::new(result, source));
        }
    }

    /// Image area with the source on the left of a draggable divider and the
    /// result on the right.
    fn compare_view(&self, c: &Compare, cx: &Context<Self>) -> Stateful<Div> {
        let ui = tr(cx);
        let split = c.split.get().clamp(0., 1.);
        let rest = (1. - split).max(0.001);
        let bounds = c.bounds.clone();
        let tag = |text: &'static str| {
            div()
                .absolute()
                .top(px(6.))
                .px(px(6.))
                .py(px(2.))
                .rounded(px(4.))
                .bg(rgba(0x101116cc))
                .text_size(px(11.))
                .text_color(rgb(TEXT))
                .child(text)
        };
        let down = c.clone();
        let moved = c.clone();
        let up = c.clone();
        let up_out = c.clone();
        div()
            .id(("compare", c.result.as_u128() as u64))
            .relative()
            .w_full()
            .overflow_hidden()
            .cursor_col_resize()
            .bg(rgb(BG))
            .child(
                img(self.store.preview(c.source))
                    .absolute()
                    .inset_0()
                    .size_full()
                    .object_fit(ObjectFit::Contain),
            )
            .child(
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .right_0()
                    .left(relative(split))
                    .overflow_hidden()
                    .child(
                        div()
                            .absolute()
                            .top_0()
                            .bottom_0()
                            .right_0()
                            .left(relative(-split / rest))
                            .w(relative(1. / rest))
                            .child(
                                img(self.store.preview(c.result))
                                    .size_full()
                                    .object_fit(ObjectFit::Contain),
                            ),
                    ),
            )
            .child(
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .left(relative(split))
                    .w(px(2.))
                    .ml(px(-1.))
                    .bg(rgb(WHITE)),
            )
            .child(
                div()
                    .absolute()
                    .top(relative(0.5))
                    .left(relative(split))
                    .mt(px(-11.))
                    .ml(px(-11.))
                    .size(px(22.))
                    .rounded_full()
                    .bg(rgb(BG))
                    .border_1()
                    .border_color(rgb(WHITE))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(icon(I::ChevronLeft, 10., WHITE))
                    .child(icon(I::ChevronRight, 10., WHITE)),
            )
            .when(split > 0.12, |v| v.child(tag(ui.before).left(px(6.))))
            .when(split < 0.88, |v| v.child(tag(ui.after).right(px(6.))))
            .child(
                canvas(move |b, _, _| bounds.set(Some(b)), |_, _, _, _| {})
                    .absolute()
                    .inset_0(),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |_, e: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    down.dragging.set(true);
                    down.move_to(e.position.x);
                    cx.notify();
                }),
            )
            .on_mouse_move(cx.listener(move |_, e: &MouseMoveEvent, _, cx| {
                if moved.dragging.get() && e.pressed_button == Some(MouseButton::Left) {
                    moved.move_to(e.position.x);
                    cx.notify();
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(move |_, _, _, _| up.dragging.set(false)),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(move |_, _, _, _| up_out.dragging.set(false)),
            )
    }

    /// Compare area for a chat result card, if this result is being compared.
    pub(super) fn chat_compare(&self, result: Uuid, cx: &Context<Self>) -> Option<Stateful<Div>> {
        let c = self.compare.as_ref().filter(|c| c.result == result)?;
        Some(self.compare_view(c, cx).h(px(200.)).rounded(px(7.)))
    }

    pub(super) fn compare_chip(
        &self,
        id: impl Into<ElementId>,
        result: Uuid,
        cx: &Context<Self>,
    ) -> Option<Stateful<Div>> {
        self.compare_source(result)?;
        let active = self.compare.as_ref().is_some_and(|c| c.result == result);
        Some(chip(id, tr(cx).compare, active, cx, move |s, _, _| {
            s.toggle_compare(result)
        }))
    }

    /// Large comparison shown in the preview page.
    pub(super) fn preview_compare(&self, result: Uuid, cx: &Context<Self>) -> Option<Div> {
        let c = self.compare.as_ref().filter(|c| c.result == result)?;
        Some(
            div()
                .flex_1()
                .min_h_0()
                .p(px(24.))
                .child(self.compare_view(c, cx).size_full().rounded(px(8.))),
        )
    }

    pub(super) fn preview_compare_chip(
        &self,
        result: Uuid,
        cx: &Context<Self>,
    ) -> Option<Stateful<Div>> {
        self.compare_chip("compare-preview", result, cx)
    }
}
