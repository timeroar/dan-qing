use super::*;
use crate::{
    image::{Axis, RATIOS},
    tools::STYLES,
};
pub(super) fn tool_icon(tool: Tool) -> I {
    match tool {
        Tool::Enhance => I::ImageUpscale,
        Tool::Erase => I::Eraser,
        Tool::Watermark => I::Droplets,
        Tool::Cutout => I::Scissors,
        Tool::Outpaint => I::Expand,
        Tool::Collage => I::Grid2x2,
        Tool::LocalReplace => I::Replace,
        Tool::TextReplace => I::ScanText,
        Tool::Repair => I::Bandage,
        Tool::ChangeStyle => I::Palette,
        Tool::Redraw => I::Paintbrush,
        Tool::Similar => I::Blend,
        Tool::LineArt => I::PenTool,
    }
}

fn value(state: &Entity<SliderState>, cx: &App) -> u8 {
    state.read(cx).value().start() as u8
}

fn slider(name: &'static str, unit: &'static str, state: &Entity<SliderState>, cx: &App) -> Div {
    row()
        .gap(px(10.))
        .min_w_0()
        .flex_1()
        .child(small(name))
        .child(div().flex_1().min_w_0().child(Slider::new(state)))
        .child(
            small(format!("{}{unit}", value(state, cx)))
                .text_color(rgb(ACCENT))
                .w(px(42.)),
        )
}

pub(super) const COMPACT_COUNT: usize = 6;
pub(super) const EXTRA_HEIGHT: f32 = 52.;

impl Studio {
    pub(super) fn compact_tools(&self, window: &Window) -> bool {
        f32::from(window.viewport_size().width) - LEFT - RIGHT < 700.
    }
    pub(super) fn ai_toolbar(&self, window: &Window, cx: &Context<Self>) -> Div {
        let ui = tr(cx);
        let compact = self.compact_tools(window);
        let english = ui.language == Language::En;
        let space = f32::from(window.viewport_size().width) - LEFT - RIGHT;
        let dense = english && space < if compact { 510. } else { 830. };
        let mut main = row().px(px(4.)).h(px(57.));
        let expanded = compact && self.more_tools;
        let mut extra = row().px(px(4.)).h(px(EXTRA_HEIGHT));
        for (i, t) in Tool::ALL.into_iter().enumerate() {
            let overflow = compact && i >= COMPACT_COUNT;
            if overflow && !expanded {
                self.tool_buttons.hide_overflow();
                break;
            }
            let active = self.tool == Some(t);
            let button = click(("tool", i), cx, move |s, w, cx| s.apply_tool(t, w, cx))
                // English labels vary greatly in width. Share the spare
                // space after measuring each label, keeping the same rows.
                .when(english, |v| v.flex_auto())
                .when(!english, |v| v.flex_1())
                .min_w_0()
                .flex_col()
                .justify_center()
                .gap(px(3.))
                .h(px(49.))
                .mx(px(1.))
                .rounded(px(7.))
                .when(active, |v| v.bg(rgb(TINT)))
                .child(icon(
                    tool_icon(t),
                    16.,
                    if active {
                        ACCENT
                    } else if t.brush() {
                        JADE
                    } else {
                        MUTED
                    },
                ))
                .child(
                    small(ui.tool(t))
                        .whitespace_nowrap()
                        .text_size(px(if dense { 11. } else { 12. }))
                        .text_color(rgb(if active { ACCENT } else { TEXT })),
                );
            let clearance = if expanded && !overflow {
                EXTRA_HEIGHT
            } else {
                0.
            };
            let button = self.tool_buttons.bind(button, t, clearance, cx);
            if overflow {
                extra = extra.child(button)
            } else {
                main = main.child(button)
            }
        }
        if compact {
            main = main.child(
                Button::new("more-tools")
                    .small()
                    .label(if self.more_tools { ui.fewer } else { ui.more })
                    .on_click(cx.listener(|s, _, _, cx| {
                        s.more_tools = !s.more_tools;
                        cx.notify();
                    })),
            );
        }
        let mut header = col()
            .flex_shrink_0()
            .bg(rgb(STRIP))
            .border_b_1()
            .border_color(rgb(LINE))
            .child(main)
            .when(expanded, |v| v.child(extra));
        if let Some(t) = self.tool {
            let layout = self.session().layout.as_ref();
            let busy = layout.is_some_and(|l| self.collaging.contains(&l.id));
            let mut bar = col()
                .p(px(10.))
                .gap(px(7.))
                .bg(rgb(PANEL))
                .border_t_1()
                .border_color(rgb(LINE));
            let mut heading = row()
                .gap(px(6.))
                .child(icon(tool_icon(t), 16., ACCENT))
                .child(title(ui.tool(t)))
                .child(spacer());
            if t == Tool::Collage {
                heading = heading
                    .child(chip("add-tiles", ui.local, false, cx, |s, w, cx| {
                        s.import(false, w, cx)
                    }))
                    .child(chip("add-existing", ui.library, false, cx, |s, _, _| {
                        s.page(Page::Library)
                    }));
            }
            bar = bar.child(
                heading
                    .child(chip("exit-tool", ui.cancel, false, cx, |s, _, _| {
                        s.close_tool()
                    }))
                    .child(
                        Button::new("run-tool")
                            .small()
                            .primary()
                            .disabled(busy || self.session().running().is_some())
                            .label(if busy {
                                ui.composing
                            } else if t == Tool::Collage {
                                ui.finish_collage
                            } else {
                                ui.apply
                            })
                            .on_click(cx.listener(move |s, _, w, cx| {
                                if t == Tool::Collage {
                                    s.compose(cx)
                                } else {
                                    s.submit(Some(t), w, cx)
                                }
                            })),
                    ),
            );
            if t.brush() {
                bar = bar.child(self.selection_tools(cx));
                if t == Tool::TextReplace {
                    bar = bar.child(
                        row()
                            .gap(px(8.))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .child(Input::new(&self.original).small()),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .child(Input::new(&self.detail).small()),
                            ),
                    );
                } else if t == Tool::LocalReplace {
                    bar = bar.child(Input::new(&self.detail).small())
                }
                if self.grok() {
                    bar = bar.child(small(ui.grok_mask).text_color(rgb(WARNING)))
                }
            } else {
                bar = match t {
                    Tool::ChangeStyle => {
                        let mut styles = row().gap(px(4.));
                        for i in 0..STYLES.len() {
                            let name = ui.style(i);
                            let detail = format!("{} · {}", name, ui.style_detail(i));
                            styles = styles.child(
                                chip(
                                    ("style", i),
                                    name,
                                    self.style == i,
                                    cx,
                                    move |s, _, _| s.style = i,
                                )
                                .tooltip(move |w, cx| {
                                    gpui_kit::component::tooltip::Tooltip::new(detail.clone())
                                        .build(w, cx)
                                }),
                            );
                        }
                        let chosen = self.style.min(STYLES.len() - 1);
                        bar.child(slide_bar("style-list", &self.style_scroll, styles, cx))
                            .child(
                                row()
                                    .gap(px(6.))
                                    .min_w_0()
                                    .child(
                                        small(ui.style(chosen))
                                            .flex_shrink_0()
                                            .text_color(rgb(ACCENT)),
                                    )
                                    .child(
                                        small(ui.style_detail(chosen))
                                            .min_w_0()
                                            .text_color(rgb(MUTED)),
                                    ),
                            )
                            .child(Input::new(&self.detail).small())
                    }
                    Tool::Similar | Tool::Redraw => bar.child(
                        row()
                            .gap(px(8.))
                            .child(slider(ui.creativity, "%", &self.strength, cx))
                            .child(small(format!(
                                "{} {}%",
                                ui.similarity,
                                100 - value(&self.strength, cx)
                            ))),
                    ),
                    Tool::Outpaint => bar.child(self.expansion_options(cx)),
                    Tool::Collage => bar.child(self.layout_options(cx)),
                    _ => bar.child(small(ui.description(t))),
                }
            }
            header = header.child(bar);
        }
        header
    }
    fn selection_tools(&self, cx: &Context<Self>) -> Div {
        let ui = tr(cx);
        let mut brush = row().flex_wrap().gap(px(4.));
        for (i, (name, pointer)) in [
            (ui.brush, Pointer::Brush),
            (ui.eraser, Pointer::Eraser),
            (ui.wand, Pointer::Wand),
        ]
        .into_iter()
        .enumerate()
        {
            brush = brush.child(chip(
                ("mark", i),
                name,
                self.view.pointer == pointer,
                cx,
                move |s, _, _| s.view.pointer = pointer,
            ));
        }
        brush = brush
            .child(chip(
                "background",
                ui.detect_background,
                false,
                cx,
                |s, _, cx| s.region(None, cx),
            ))
            .child(chip("plus", ui.add_area, !self.subtract, cx, |s, _, _| {
                s.subtract = false
            }))
            .child(chip("minus", ui.subtract, self.subtract, cx, |s, _, _| {
                s.subtract = true
            }))
            .child(chip("invert", ui.invert, false, cx, |s, _, _| {
                s.mark_action(0)
            }))
            .child(chip("undo-mark", ui.undo_area, false, cx, |s, _, _| {
                s.mark_action(1)
            }))
            .child(chip("redo-mark", ui.redo_area, false, cx, |s, _, _| {
                s.mark_action(2)
            }))
            .child(chip("clear-mark", ui.clear, false, cx, |s, _, _| {
                s.mark_action(3)
            }));
        col().gap(px(7.)).child(brush).child(
            row()
                .gap(px(10.))
                .child(slider(ui.brush_size, "px", &self.brush, cx))
                .child(slider(ui.tolerance, "", &self.tolerance, cx)),
        )
    }
    fn mark_action(&mut self, action: u8) {
        if self.work.selected().is_none() {
            self.message = "请先选择可见图片".into();
            return;
        }
        let selection = &mut self.work.current_mut().selection;
        match action {
            0 => selection.invert(),
            1 => selection.undo(),
            2 => selection.redo(),
            _ => selection.clear(),
        }
        self.save()
    }
    fn expansion_options(&self, cx: &Context<Self>) -> Div {
        let ui = tr(cx);
        let e = self.draft().expansion;
        let mut ratios = row().gap(px(4.));
        for (i, [a, b]) in RATIOS.into_iter().enumerate() {
            ratios = ratios.child(
                choice(
                    ("ratio", i),
                    format!("{a}:{b}"),
                    e.ratio == [a, b],
                    cx,
                    move |s, _, _| {
                        let d = &mut s.draft_mut().expansion;
                        d.ratio = [a, b];
                        if d.axis != Axis::All {
                            d.axis = Axis::Auto
                        }
                        s.view.reset();
                        s.save();
                    },
                )
                .h(px(26.)),
            );
        }
        let mut axes = row().gap(px(5.)).child(small(ui.direction));
        for (i, (name, axis)) in [
            (ui.auto, Axis::Auto),
            (ui.horizontal, Axis::Horizontal),
            (ui.vertical, Axis::Vertical),
            (ui.all_sides, Axis::All),
        ]
        .into_iter()
        .enumerate()
        {
            axes = axes.child(
                choice(("axis", i), name, e.axis == axis, cx, move |s, _, _| {
                    let mut next = s.draft().expansion;
                    next.axis = axis;
                    if matches!(axis, Axis::Horizontal | Axis::Vertical)
                        && let Some(a) = s.work.selected()
                        && next.direction(a.w, a.h) != axis
                    {
                        let found = RATIOS.into_iter().find(|&ratio| {
                            next.ratio = ratio;
                            next.direction(a.w, a.h) == axis
                        });
                        if found.is_none() {
                            s.message = "没有符合此方向的比例，请尝试四向扩图".into();
                            return;
                        }
                    }
                    s.message.clear();
                    s.draft_mut().expansion = next;
                    s.view.reset();
                    s.save();
                })
                .h(px(26.)),
            );
        }
        col().gap(px(6.)).child(ratios).child(axes)
    }
    fn layout_options(&self, cx: &Context<Self>) -> Div {
        let ui = tr(cx);
        let Some(l) = &self.session().layout else {
            return div();
        };
        let mut controls = row().flex_wrap().gap(px(5.)).child(small(ui.background));
        for (i, (name, color)) in [
            (ui.white, [255; 4]),
            (ui.black, [20, 20, 25, 255]),
            (ui.transparent, [0; 4]),
        ]
        .into_iter()
        .enumerate()
        {
            controls = controls.child(chip(
                ("bg", i),
                name,
                l.background == color,
                cx,
                move |s, _, _| {
                    if let Some(l) = &mut s.work.current_mut().layout {
                        l.background = color;
                        s.save()
                    }
                },
            ));
        }
        controls = controls.child(small(ui.gap));
        for (i, n) in [0, 16, 32, 64].into_iter().enumerate() {
            controls = controls.child(chip(
                ("gap", i),
                n.to_string(),
                l.gap == n,
                cx,
                move |s, _, _| {
                    if let Some(l) = &mut s.work.current_mut().layout {
                        l.gap = n;
                        s.arrange()
                    }
                },
            ));
        }
        controls
            .child(chip("grid", ui.grid, true, cx, |s, _, _| s.arrange()))
            .child(small(ui.arrange))
    }
}
