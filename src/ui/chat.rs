use super::*;

fn result_meta(
    ui: &Text,
    action: Option<&str>,
    width: u32,
    height: u32,
    elapsed_ms: u64,
) -> String {
    let details = format!(
        "{width} × {height}  ·  {:.1} {}",
        elapsed_ms as f64 / 1000.,
        ui.seconds
    );
    match action {
        None => details,
        Some(name) if name == ui.image_edit => details,
        Some(name) if name == ui.collage_action => format!("{}  ·  {details}", ui.local_collage),
        Some(name) => format!("{name}  ·  {details}"),
    }
}

impl Studio {
    fn messages(&self, cx: &Context<Self>) -> Stateful<Div> {
        let ui = tr(cx);
        let mut feed = col()
            .id("chat-messages")
            .track_scroll(&self.chat_scroll)
            .overflow_y_scroll()
            .flex_1()
            .min_h_0()
            .p(px(16.))
            .gap(px(16.));
        if self.session().history.is_empty() {
            let mut welcome = col()
                .gap(px(9.))
                .flex_shrink_0()
                .pt(px(16.))
                .child(
                    row()
                        .gap(px(8.))
                        .child(icon(I::Sparkles, 18., ACCENT))
                        .child(title(ui.welcome)),
                )
                .child(small(ui.welcome_hint).mb(px(7.)));
            for (i, text) in [ui.lake, ui.poster, ui.evening].into_iter().enumerate() {
                welcome = welcome.child(
                    click(("example", i), cx, move |s, w, cx| {
                        s.set_prompt(text.into(), None, w, cx)
                    })
                    .rounded(px(9.))
                    .border_1()
                    .border_color(rgb(LINE))
                    .p(px(11.))
                    .gap(px(9.))
                    .child(icon(I::ArrowUpRight, 14., ACCENT))
                    .child(small(text).text_color(rgb(TEXT))),
                );
            }
            return feed.child(welcome);
        }
        for (i, e) in self.session().history.iter().enumerate() {
            let mut req = col()
                .ml(px(28.))
                .p(px(12.))
                .gap(px(7.))
                .rounded(px(9.))
                .bg(rgb(TINT));
            let action = ui.action(&e.action);
            if action.is_some() || !e.refs.is_empty() {
                let tags = row()
                    .flex_wrap()
                    .gap(px(5.))
                    .when_some(action, |row, name| row.child(badge(name)))
                    .children(e.refs.iter().map(|id| {
                        img(self.store.preview(*id))
                            .size(px(30.))
                            .object_fit(ObjectFit::Cover)
                            .rounded(px(5.))
                    }));
                req = req.child(tags);
            }
            req = req.child(selectable(("history-prompt", i), ui.history_prompt(e), cx).w_full());
            let mut reply = col().gap(px(8.)).flex_shrink_0();
            let prompt = e.prompt.clone();
            let source = e.source_tool();
            let request = e.request_id;
            match &e.status {
                Status::Running => {
                    let elapsed = self
                        .pending
                        .get(&request)
                        .map_or(0, |p| p.start.elapsed().as_secs());
                    reply = reply.child(
                        row()
                            .gap(px(7.))
                            .child(icon(I::Sparkles, 15., ACCENT))
                            .child(small(ui.waiting(elapsed)))
                            .child(spacer())
                            .child(chip(
                                ("cancel-request", i),
                                ui.cancel,
                                false,
                                cx,
                                move |s, _, _| s.cancel_request(request),
                            )),
                    );
                }
                Status::Cancelled | Status::Failed(_) => {
                    let text = if let Status::Failed(error) = &e.status {
                        format!("{} · {}", ui.failed, ui.message(error))
                    } else {
                        ui.cancelled.into()
                    };
                    reply = reply
                        .child(
                            selectable(("history-status", i), text, cx)
                                .w_full()
                                .text_size(px(12.))
                                .text_color(rgb(WARNING)),
                        )
                        .child(row().child(chip(
                            ("retry", i),
                            ui.retry,
                            false,
                            cx,
                            move |s, w, cx| s.set_prompt(prompt.clone(), source, w, cx),
                        )));
                }
                Status::Done => {
                    if e.results.is_empty() {
                        reply = reply.child(
                            selectable(("history-removed", i), ui.removed, cx)
                                .text_size(px(12.))
                                .text_color(rgb(MUTED)),
                        )
                    }
                    for (j, &id) in e.results.iter().enumerate() {
                        let Some(a) = self.work.asset(id) else {
                            continue;
                        };
                        let prompt = prompt.clone();
                        let idx = i * 16 + j;
                        let meta = result_meta(ui, action, a.w, a.h, e.elapsed_ms);
                        reply = reply.child(
                            col()
                                .rounded(px(8.))
                                .bg(rgb(SURFACE))
                                .p(px(9.))
                                .gap(px(8.))
                                .child(match self.chat_compare(id, cx) {
                                    Some(view) => view.into_any_element(),
                                    None => {
                                        click(("result", idx), cx, move |s, _, _| s.view_image(id))
                                            .h(px(148.))
                                            .w_full()
                                            .rounded(px(7.))
                                            .bg(rgb(BG))
                                            .overflow_hidden()
                                            .child(
                                                img(self.store.preview(id))
                                                    .size_full()
                                                    .object_fit(ObjectFit::Contain),
                                            )
                                            .into_any_element()
                                    }
                                })
                                .child(
                                    selectable(("history-meta", idx), meta, cx)
                                        .text_size(px(12.))
                                        .text_color(rgb(MUTED)),
                                )
                                .child(
                                    row()
                                        .justify_between()
                                        .child(chip(
                                            ("continue", idx),
                                            ui.edit,
                                            true,
                                            cx,
                                            move |s, _, _| {
                                                if s.session().layout.is_some() {
                                                    s.message = "请先完成或取消拼图".into();
                                                    return;
                                                }
                                                s.page(Page::Canvas);
                                                s.close_tool();
                                                s.work.current_mut().focus(id);
                                                s.view.reset();
                                                s.save()
                                            },
                                        ))
                                        .child(chip(
                                            ("download", idx),
                                            ui.download,
                                            false,
                                            cx,
                                            move |s, w, cx| s.download(id, 0, w, cx),
                                        ))
                                        .children(self.compare_chip(("compare", idx), id, cx))
                                        .child(chip(
                                            ("view", idx),
                                            ui.view,
                                            false,
                                            cx,
                                            move |s, _, _| s.view_image(id),
                                        ))
                                        .child(chip(
                                            ("reuse", idx),
                                            ui.reuse,
                                            false,
                                            cx,
                                            move |s, w, cx| {
                                                s.set_prompt(prompt.clone(), source, w, cx)
                                            },
                                        )),
                                ),
                        );
                    }
                }
            }
            feed = feed.child(col().gap(px(11.)).flex_shrink_0().child(req).child(reply));
        }
        feed
    }

    fn parameters(&self, cx: &Context<Self>) -> Div {
        let ui = tr(cx);
        let d = self.draft();
        let mut sizes = row().gap(px(4.));
        for (i, (name, size)) in provider::SIZES.into_iter().enumerate() {
            if self.grok() && i >= 4 {
                continue;
            }
            sizes = sizes.child(
                choice(
                    ("size", i),
                    ui.parameter(name),
                    d.size == size,
                    cx,
                    move |s, _, _| {
                        s.draft_mut().size = size.into();
                        s.save()
                    },
                )
                .h(px(26.)),
            );
        }
        let mut options = col().gap(px(7.)).child(small(ui.resolution)).child(sizes);
        if d.size == "custom" && !self.grok() {
            options = options.child(Input::new(&self.custom).small())
        }
        let mut count = row().gap(px(5.)).child(small(ui.count).w(px(48.)));
        for n in 0..=4u8 {
            count = count.child(
                choice(
                    ("count", n as usize),
                    if n == 0 {
                        ui.auto.into()
                    } else {
                        n.to_string()
                    },
                    n == d.count,
                    cx,
                    move |s, _, _| {
                        s.draft_mut().count = n;
                        s.save()
                    },
                )
                .h(px(26.)),
            );
        }
        options = options.child(count);
        if self
            .providers
            .active()
            .is_none_or(Provider::supports_quality)
        {
            let mut quality = row().gap(px(5.)).child(small(ui.quality).w(px(48.)));
            for (i, (name, q)) in provider::QUALITIES.into_iter().enumerate() {
                if self.grok() && i == 3 {
                    continue;
                }
                quality = quality.child(
                    choice(
                        ("quality", i),
                        ui.parameter(name),
                        d.quality == q,
                        cx,
                        move |s, _, _| {
                            s.draft_mut().quality = q.into();
                            s.save()
                        },
                    )
                    .h(px(26.)),
                );
            }
            options = options.child(quality);
        }
        if !self.grok() {
            options = options.child(
                row()
                    .gap(px(5.))
                    .child(small(ui.moderation))
                    .child(
                        choice("auto", ui.auto, d.moderation == "auto", cx, |s, _, _| {
                            s.draft_mut().moderation = "auto".into();
                            s.save()
                        })
                        .h(px(26.)),
                    )
                    .child(
                        choice("low", ui.lower, d.moderation == "low", cx, |s, _, _| {
                            s.draft_mut().moderation = "low".into();
                            s.save()
                        })
                        .h(px(26.)),
                    ),
            );
        } else {
            options = options.child(small(ui.grok_params))
        }
        options
    }

    pub(super) fn chat(&self, cx: &Context<Self>) -> Div {
        let ui = tr(cx);
        let d = self.work.chat_draft();
        let canvas = self
            .work
            .selected()
            .filter(|_| self.session().include_current_canvas);
        let mut composer = col()
            .flex_shrink_0()
            .border_t_1()
            .border_color(rgb(LINE))
            .p(px(14.))
            .gap(px(10.));
        if !d.refs.is_empty() {
            let mut chips = row()
                .flex_wrap()
                .gap(px(5.))
                .id("refs")
                .max_h(px(80.))
                .overflow_y_scroll();
            for (i, &id) in d.refs.iter().enumerate() {
                let current = canvas.is_some() && i == 0;
                chips = chips.child(
                    click(("remove-ref", i), cx, move |s, _, _| {
                        if current {
                            s.work.current_mut().include_current_canvas = false;
                        }
                        s.draft_mut().refs.retain(|r| *r != id);
                        s.save()
                    })
                    .rounded(px(7.))
                    .p(px(4.))
                    .gap(px(5.))
                    .bg(rgb(TINT))
                    .child(
                        img(self.store.preview(id))
                            .size(px(28.))
                            .rounded(px(5.))
                            .object_fit(ObjectFit::Cover),
                    )
                    .when(current, |v| {
                        v.child(small(ui.current_canvas).text_color(rgb(ACCENT)))
                    })
                    .child(icon(I::X, 13., ACCENT)),
                );
            }
            composer = composer.child(chips);
        }
        let busy = self.session().running().is_some();
        composer = composer.child(
            div()
                .capture_key_down(cx.listener(|s, e: &KeyDownEvent, w, cx| {
                    let m = &e.keystroke.modifiers;
                    if (m.control || m.platform) && e.keystroke.key == "enter" {
                        cx.stop_propagation();
                        w.prevent_default();
                        if !e.is_held {
                            s.submit(None, w, cx)
                        }
                    }
                }))
                .child(Textarea::new(&self.prompt).h(px(78.))),
        );
        let mut links =
            row()
                .gap(px(6.))
                .child(chip("upload-ref", ui.reference, false, cx, |s, w, cx| {
                    s.import(true, w, cx)
                }));
        if canvas.is_none() && self.work.selected().is_some() {
            links = links.child(chip("canvas-ref", ui.attach, false, cx, |s, _, _| {
                s.work.current_mut().include_current_canvas = true;
                s.save()
            }))
        }
        composer = composer.child(links.child(spacer()).child(chip(
            "parameters",
            if self.parameters {
                ui.collapse
            } else {
                ui.parameters
            },
            self.parameters,
            cx,
            |s, _, _| s.parameters = !s.parameters,
        )));
        if self.parameters {
            composer = composer.child(self.parameters(cx));
        }
        let size = provider::SIZES
            .into_iter()
            .find(|v| v.1 == d.size)
            .map_or(ui.custom, |v| ui.parameter(v.0));
        let count = ui.image_count(self.draft().count == 0, d.count);
        composer = composer.child(
            row()
                .gap(px(5.))
                .child(small(format!("{size}  ·  {count}")))
                .child(spacer())
                .child(
                    small(if cfg!(target_os = "macos") {
                        "⌘ Enter"
                    } else {
                        "Ctrl + Enter"
                    })
                    .text_size(px(11.)),
                )
                .child(
                    Button::new("send")
                        .primary()
                        .small()
                        .icon(Icon::new(I::Send))
                        .label(if busy { ui.busy } else { ui.send })
                        .disabled(busy || self.session().layout.is_some())
                        .on_click(cx.listener(|s, _, w, cx| s.submit(None, w, cx))),
                ),
        );
        col()
            .w(px(RIGHT))
            .flex_shrink_0()
            .h_full()
            .bg(rgb(PANEL))
            .border_l_1()
            .border_color(rgb(LINE))
            .child(
                row()
                    .h(px(56.))
                    .flex_shrink_0()
                    .border_b_1()
                    .border_color(rgb(LINE))
                    .px(px(16.))
                    .gap(px(8.))
                    .child(icon(I::WandSparkles, 17., ACCENT))
                    .child(title(ui.chat).flex_shrink_0()),
            )
            .child(
                col()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(self.messages(cx))
                    .child(
                        div().absolute().inset_0().child(
                            gpui_kit::component::scroll::Scrollbar::vertical(&self.chat_scroll)
                                .mode(gpui_kit::component::scroll::ScrollbarMode::Always)
                                .viewport_from_layout(),
                        ),
                    ),
            )
            .child(composer)
    }
}

#[cfg(test)]
mod tests {
    use super::{Language, Tool, result_meta};
    use crate::provider::Mode;

    #[test]
    fn generation_modes_are_hidden_in_chat_history() {
        for mode in [Mode::TextToImage, Mode::ImageToImage] {
            let action = Language::Zh.text().action(mode.label());
            assert_eq!(action, None);
            assert_eq!(
                result_meta(Language::Zh.text(), action, 1024, 768, 3210),
                "1024 × 768  ·  3.2 秒"
            );
        }
        assert_eq!(
            result_meta(
                Language::Zh.text(),
                Language::Zh.text().action(Mode::ImageEdit.label()),
                512,
                512,
                1000
            ),
            "512 × 512  ·  1.0 秒"
        );
    }

    #[test]
    fn tools_and_collages_keep_their_names_in_chat_history() {
        for tool in Tool::ALL {
            let name = tool.label();
            let action = Language::Zh.text().action(name);
            assert_eq!(action, Some(name));
            assert_eq!(
                result_meta(Language::Zh.text(), action, 1024, 1024, 3200),
                format!("{name}  ·  1024 × 1024  ·  3.2 秒")
            );
        }
        let collage = Language::Zh.text().action("拼图 · 本地合成");
        assert_eq!(collage, Some("拼图 · 本地合成"));
        assert_eq!(
            result_meta(Language::Zh.text(), collage, 2048, 1536, 245),
            "本地拼图  ·  2048 × 1536  ·  0.2 秒"
        );
    }

    #[test]
    fn english_history_keeps_the_same_badge_rules() {
        let ui = Language::En.text();
        for action in ["", "文生图", "图生图"] {
            assert_eq!(ui.action(action), None);
            assert_eq!(
                result_meta(ui, ui.action(action), 800, 600, 3210),
                "800 × 600  ·  3.2 s"
            );
        }
        assert_eq!(
            result_meta(ui, ui.action("拼图 · 本地合成"), 2048, 1536, 200),
            "Local collage  ·  2048 × 1536  ·  0.2 s"
        );
        assert_eq!(
            result_meta(ui, ui.action("提线稿"), 512, 512, 1000),
            "Line Art  ·  512 × 512  ·  1.0 s"
        );
    }
}
