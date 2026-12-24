use super::*;
const PAGE_SIZE: usize = 8;

impl Studio {
    fn name_editor(&self, input: &Entity<InputState>, cx: &Context<Self>) -> Div {
        let ui = tr(cx);
        col()
            .gap(px(8.))
            .p(px(8.))
            .bg(rgb(SURFACE))
            .rounded(px(9.))
            .child(Input::new(input).small())
            .child(
                row()
                    .gap(px(4.))
                    .child(
                        click("delete-session", cx, |s, _, _| {
                            // Hand over to the delete confirmation instead of
                            // mixing it into the rename editor.
                            s.name = None;
                            s.confirm = Some(Deletion::Session)
                        })
                        .px(px(5.))
                        .py(px(4.))
                        .rounded(px(4.))
                        .child(small(ui.delete).text_color(rgb(WARNING))),
                    )
                    .child(spacer())
                    .child(icon_button(
                        "cancel-name",
                        I::X,
                        ui.cancel,
                        cx,
                        |s, _, _| {
                            s.name = None;
                            s.confirm = None
                        },
                    ))
                    .child(icon_button(
                        "save-name",
                        I::Check,
                        ui.save_name,
                        cx,
                        |s, _, cx| {
                            if let Some(name) = &s.name {
                                let text = name.read(cx).value().trim().to_owned();
                                if text.is_empty() {
                                    s.message = "名称不能为空".into();
                                    return;
                                }
                                if text != ui.session_name(s.session()) {
                                    s.work.current_mut().rename(text);
                                }
                                s.save();
                            }
                            s.name = None;
                            s.confirm = None;
                        },
                    )),
            )
    }

    /// Asks before deleting a session. This is not the rename editor: there is
    /// no name field and no check mark, only cancel and confirm delete.
    fn delete_confirm(&self, cx: &Context<Self>) -> Div {
        let ui = tr(cx);
        col()
            .gap(px(8.))
            .p(px(9.))
            .bg(rgb(SURFACE))
            .rounded(px(9.))
            .border_1()
            .border_color(rgb(WARNING))
            .child(
                row()
                    .gap(px(6.))
                    .child(icon(I::Trash, 15., WARNING))
                    .child(
                        label(format!(
                            "{}「{}」",
                            ui.delete,
                            ui.session_name(self.session())
                        ))
                        .min_w_0()
                        .truncate(),
                    ),
            )
            .child(small(ui.delete_session_hint).text_color(rgb(WARNING)))
            .child(
                row()
                    .gap(px(6.))
                    .child(spacer())
                    .child(chip("cancel-delete-session", ui.cancel, false, cx, |s, _, _| {
                        s.confirm = None
                    }))
                    .child(
                        click("confirm-delete-session", cx, |s, w, cx| {
                            s.confirm = None;
                            s.delete_current(w, cx)
                        })
                        .flex_shrink_0()
                        .h(px(27.))
                        .px(px(8.))
                        .justify_center()
                        .text_size(px(12.))
                        .rounded(px(6.))
                        .bg(rgb(CINNABAR))
                        .text_color(rgb(WHITE))
                        .child(ui.confirm_delete),
                    ),
            )
    }

    pub(super) fn sidebar(&self, cx: &Context<Self>) -> Div {
        let ui = tr(cx);
        let session = self.session();
        let mut list = col()
            .flex_1()
            .min_h_0()
            .gap(px(5.))
            .id("session-list")
            .overflow_y_scroll();
        for (i, sess) in self.work.sessions.iter().enumerate() {
            let selected = i == self.work.active;
            let sid = sess.id;
            if selected && self.confirm == Some(Deletion::Session) && self.name.is_none() {
                list = list.child(self.delete_confirm(cx));
                continue;
            }
            if selected && let Some(input) = &self.name {
                list = list.child(self.name_editor(input, cx));
                continue;
            }
            let preview = self
                .work
                .assets
                .iter()
                .rev()
                .find(|a| a.owner == sess.id)
                .or_else(|| sess.selected_layer().and_then(|l| self.work.asset(l.asset)));
            let age = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs()
                .saturating_sub(sess.updated);
            let time = ui.age(age);
            let meta = if sess.running().is_some() {
                ui.processing.into()
            } else {
                preview.map_or_else(|| time.clone(), |a| format!("{}×{} · {time}", a.w, a.h))
            };
            let preview = preview.map(|a| a.id);
            list = list.child(
                click(("session", i), cx, move |s, w, cx| {
                    if s.session().id == sid {
                        s.page(Page::Canvas)
                    } else if let Some(index) = s.work.sessions.iter().position(|v| v.id == sid) {
                        s.work.active = index;
                        s.switch_session(w, cx)
                    }
                })
                .flex_shrink_0()
                .gap(px(10.))
                .rounded(px(9.))
                .p(px(9.))
                .when(selected, |v| {
                    v.bg(rgb(TINT)).border_l_2().border_color(rgb(JADE))
                })
                .child(
                    row()
                        .size(px(34.))
                        .justify_center()
                        .overflow_hidden()
                        .rounded(px(6.))
                        .bg(rgb(SURFACE))
                        .when_some(preview, |v, id| {
                            v.child(
                                img(self.store.preview(id))
                                    .size_full()
                                    .object_fit(ObjectFit::Cover),
                            )
                        })
                        .when(preview.is_none(), |v| {
                            v.child(icon(I::ImagePlus, 18., ACCENT))
                        }),
                )
                .child(
                    col()
                        .gap(px(3.))
                        .flex_1()
                        .min_w_0()
                        .child(
                            label(ui.session_name(sess))
                                .truncate()
                                .text_color(rgb(if selected { ACCENT } else { TEXT })),
                        )
                        .child(small(meta).text_size(px(11.)).truncate()),
                )
                .child(icon_button(
                    ("manage", i),
                    I::Ellipsis,
                    ui.session_actions,
                    cx,
                    move |s, _, cx| {
                        cx.stop_propagation();
                        s.name = None;
                        s.confirm = None;
                        s.session_menu = (s.session_menu != Some(sid)).then_some(sid);
                    },
                )),
            );
            if self.session_menu == Some(sid) {
                let mut menu = col()
                    .flex_shrink_0()
                    .rounded(px(8.))
                    .bg(rgb(SURFACE))
                    .gap(px(4.))
                    .p(px(5.));
                if let Some(id) = preview {
                    menu = menu.child(
                        row()
                            .justify_between()
                            .child(chip(
                                ("session-download", i),
                                ui.download,
                                false,
                                cx,
                                move |s, w, cx| {
                                    s.session_menu = None;
                                    s.download(id, 0, w, cx)
                                },
                            ))
                            .child(chip(
                                ("session-ref", i),
                                ui.as_ref,
                                false,
                                cx,
                                move |s, _, _| {
                                    s.session_menu = None;
                                    s.work.current_mut().add_ref(id);
                                    s.save()
                                },
                            )),
                    );
                }
                let mut manage = row().justify_between();
                for (idx, name) in [ui.rename, ui.delete].into_iter().enumerate() {
                    manage = manage.child(
                        chip(("manage-action", idx), name, false, cx, move |s, w, cx| {
                            if let Some(index) = s.work.sessions.iter().position(|v| v.id == sid) {
                                if index != s.work.active {
                                    s.work.active = index;
                                    s.switch_session(w, cx)
                                }
                                if idx == 1 {
                                    s.session_menu = None;
                                    s.name = None;
                                    s.confirm = Some(Deletion::Session)
                                } else {
                                    s.edit_name(w, cx);
                                }
                            }
                        })
                        .when(idx == 1, |v| v.text_color(rgb(WARNING))),
                    );
                }
                list = list.child(menu.child(manage));
            }
        }
        let mut layers = col()
            .id("layer-list")
            .flex_1()
            .min_h_0()
            .gap(px(5.))
            .overflow_y_scroll();
        for (i, layer) in session.layers.iter().enumerate().rev() {
            let id = layer.id;
            let Some(asset) = self.work.asset(layer.asset) else {
                continue;
            };
            let selected = session.selected == Some(id);
            layers = layers.child(
                click(("layer", i), cx, move |s, _, _| {
                    s.page(Page::Canvas);
                    if s.session().layers.iter().any(|l| l.id == id && !l.visible) {
                        s.work.current_mut().toggle_visibility(id);
                    }
                    s.work.current_mut().select(Some(id));
                    s.save();
                })
                .flex_shrink_0()
                .rounded(px(8.))
                .px(px(8.))
                .py(px(9.))
                .gap(px(9.))
                .when(selected, |v| v.bg(rgb(SURFACE)))
                .child(
                    div()
                        .w(px(38.))
                        .h(px(32.))
                        .overflow_hidden()
                        .rounded(px(5.))
                        .border_1()
                        .border_color(rgb(if selected { ACCENT } else { LINE }))
                        .child(
                            img(self.store.preview(layer.asset))
                                .size_full()
                                .object_fit(ObjectFit::Cover),
                        ),
                )
                .child(
                    label(ui.asset_name(asset))
                        .text_size(px(12.))
                        .min_w_0()
                        .flex_1()
                        .truncate(),
                )
                .child(icon_button(
                    ("visible", i),
                    if layer.visible { I::Eye } else { I::EyeOff },
                    ui.visibility,
                    cx,
                    move |s, _, cx| {
                        cx.stop_propagation();
                        s.work.current_mut().toggle_visibility(id);
                        s.save();
                    },
                )),
            );
        }
        if session.layers.is_empty() {
            layers = layers.child(small(ui.empty_layers).p(px(10.)))
        }
        let mut rail = col()
            .w(px(LEFT))
            .h_full()
            .flex_shrink_0()
            .bg(rgb(PANEL))
            .border_r_1()
            .border_color(rgb(LINE))
            .px(px(10.))
            .child(
                row()
                    .h(px(56.))
                    .flex_shrink_0()
                    .px(px(4.))
                    .child(title(ui.sessions))
                    .child(spacer())
                    .child(
                        Button::new("new")
                            .small()
                            .primary()
                            .label(ui.new_session)
                            .on_click(cx.listener(|s, _, w, cx| {
                                s.work.new_session();
                                s.switch_session(w, cx);
                                cx.notify()
                            })),
                    ),
            )
            .child(list)
            .child(rule())
            .child(
                row()
                    .gap(px(6.))
                    .py(px(10.))
                    .flex_shrink_0()
                    .child(choice(
                        "library",
                        ui.library,
                        self.page == Page::Library,
                        cx,
                        |s, _, _| {
                            s.page(if s.page == Page::Library {
                                Page::Canvas
                            } else {
                                Page::Library
                            });
                            s.library_page = 0;
                        },
                    ))
                    .child(choice(
                        "layers",
                        format!("{} · {}", ui.layers, session.layers.len()),
                        self.layers,
                        cx,
                        |s, _, _| s.layers = !s.layers,
                    )),
            );
        if self.layers {
            rail = rail.child(
                col().h(px(225.)).flex_shrink_0().child(layers).child(
                    row()
                        .justify_between()
                        .py(px(6.))
                        .child(chip("up", ui.up, false, cx, |s, _, _| {
                            s.work.current_mut().reorder(1);
                            s.save()
                        }))
                        .child(chip("down", ui.down, false, cx, |s, _, _| {
                            s.work.current_mut().reorder(-1);
                            s.save()
                        }))
                        .child(chip("remove", ui.remove, false, cx, |s, _, _| {
                            if let Some(id) = s.session().selected {
                                s.work.current_mut().remove_layer(id);
                                s.save()
                            }
                        })),
                ),
            );
        }
        rail
    }
    fn page_title(&self, text: &'static str, cx: &Context<Self>) -> Div {
        row()
            .px(px(20.))
            .h(px(52.))
            .border_b_1()
            .border_color(rgb(LINE))
            .flex_shrink_0()
            .child(title(text))
            .child(spacer())
            .child(
                click("back", cx, |s, _, _| s.page(Page::Canvas))
                    .gap(px(7.))
                    .rounded(px(6.))
                    .p(px(7.))
                    .child(icon(I::ArrowLeft, 15., MUTED))
                    .child(small(tr(cx).back_canvas)),
            )
    }
    pub(super) fn library(&self, cx: &Context<Self>) -> Div {
        let ui = tr(cx);
        let mut tiles = row()
            .flex_wrap()
            .items_start()
            .content_start()
            .id("gallery")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .p(px(11.));
        let items: Vec<_> = self
            .work
            .assets
            .iter()
            .rev()
            .filter(|a| !self.current_only || a.owner == self.session().id)
            .collect();
        let pages = items.len().div_ceil(PAGE_SIZE).max(1);
        let page = self.library_page.min(pages - 1);
        for (i, item) in items
            .iter()
            .skip(page * PAGE_SIZE)
            .take(PAGE_SIZE)
            .enumerate()
        {
            let id = item.id;
            let confirm = self.confirm == Some(Deletion::Asset(id));
            tiles = tiles.child(
                col().w(relative(0.5)).p(px(7.)).child(
                    col()
                        .rounded(px(10.))
                        .bg(rgb(PANEL))
                        .overflow_hidden()
                        .child(
                            click(("gallery-item", i), cx, move |s, _, _| s.open_asset(id))
                                .h(px(140.))
                                .child(
                                    img(self.store.preview(id))
                                        .size_full()
                                        .object_fit(ObjectFit::Contain),
                                ),
                        )
                        .child(
                            row()
                                .p(px(9.))
                                .gap(px(5.))
                                .child(small(ui.asset_name(item)).flex_1().min_w_0().truncate())
                                .child(icon_button(
                                    ("open", i),
                                    I::LayersPlus,
                                    ui.open_canvas,
                                    cx,
                                    move |s, _, _| s.open_asset(id),
                                ))
                                .child(
                                    click(("delete-asset", i), cx, move |s, _, _| {
                                        s.remove_asset(id)
                                    })
                                    .p(px(5.))
                                    .rounded(px(5.))
                                    .when(confirm, |v| {
                                        v.child(small(ui.delete_forever).text_color(rgb(WARNING)))
                                    })
                                    .when(!confirm, |v| v.child(icon(I::Trash, 15., MUTED))),
                                ),
                        ),
                ),
            );
        }
        if items.is_empty() {
            tiles = tiles.child(small(ui.empty_library).p(px(16.)))
        }
        col()
            .size_full()
            .child(self.page_title(ui.library, cx))
            .child(
                row()
                    .p(px(16.))
                    .gap(px(10.))
                    .child(
                        row()
                            .w(px(200.))
                            .gap(px(6.))
                            .child(choice("all", ui.all, !self.current_only, cx, |s, _, _| {
                                s.current_only = false;
                                s.library_page = 0
                            }))
                            .child(choice(
                                "current",
                                ui.this_session,
                                self.current_only,
                                cx,
                                |s, _, _| {
                                    s.current_only = true;
                                    s.library_page = 0
                                },
                            )),
                    )
                    .child(spacer())
                    .child(icon_button(
                        "previous",
                        I::ChevronLeft,
                        ui.previous,
                        cx,
                        move |s, _, _| s.library_page = page.saturating_sub(1),
                    ))
                    .child(small(format!("{} / {pages}", page + 1)))
                    .child(icon_button(
                        "next",
                        I::ChevronRight,
                        ui.next,
                        cx,
                        move |s, _, _| s.library_page = (page + 1).min(pages - 1),
                    )),
            )
            .child(tiles)
    }
}
