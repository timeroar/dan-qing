mod models;

use super::*;
use gpui_kit::component::scroll::ScrollableElement as _;
use models::Catalog;

pub(super) struct Editor {
    draft: Provider,
    name: Entity<InputState>,
    suggested_name: bool,
    base: Entity<InputState>,
    manual: Entity<InputState>,
    key: Entity<InputState>,
    catalog: Catalog,
    form_scroll: ScrollHandle,
    saved_scroll: UniformListScrollHandle,
    catalog_scroll: UniformListScrollHandle,
    make_default: bool,
    existing: bool,
}
impl Editor {
    fn new(
        mut p: Provider,
        make_default: bool,
        existing: bool,
        w: &mut Window,
        cx: &mut Context<Studio>,
    ) -> Self {
        p.api_key = String::new();
        let ui = tr(cx);
        let hint = if existing {
            ui.existing_key
        } else {
            ui.new_key
        };
        let name = field(&p.name, ui.provider_name, w, cx);
        cx.subscribe(&name, |s, input, event, _| {
            if matches!(event, InputEvent::Change)
                && let Some(edit) = &mut s.editor
                && input == edit.name
            {
                edit.suggested_name = false;
            }
        })
        .detach();
        let base = field(&p.base_url, "https://example.com/v1", w, cx);
        let key = cx.new(|cx| InputState::new(w, cx).masked(true).placeholder(hint));
        for input in [&base, &key] {
            cx.subscribe(input, |s, input, event, cx| {
                if matches!(event, InputEvent::Change)
                    && let Some(edit) = &mut s.editor
                    && (input == edit.key || input == edit.base)
                    && !matches!(edit.catalog, Catalog::Idle)
                {
                    edit.catalog = Catalog::Idle;
                    cx.notify();
                }
            })
            .detach();
        }
        let manual = field("", ui.manual_model, w, cx);
        cx.subscribe_in(&manual, w, |s, _, event, w, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                s.add_manual_model(w, cx);
            }
        })
        .detach();
        let saved_scroll = UniformListScrollHandle::new();
        if let Some(index) = p.models.iter().position(|name| name == &p.model) {
            saved_scroll.scroll_to_item(index, ScrollStrategy::Nearest);
        }
        Self {
            make_default,
            existing,
            name,
            suggested_name: !existing,
            base,
            key,
            manual,
            draft: p,
            catalog: Catalog::Idle,
            form_scroll: ScrollHandle::new(),
            saved_scroll,
            catalog_scroll: UniformListScrollHandle::new(),
        }
    }

    fn read(&self, cx: &App) -> Provider {
        let mut provider = Provider {
            name: self.name.read(cx).value().into(),
            base_url: self.base.read(cx).value().into(),
            api_key: self.key.read(cx).value().into(),
            ..self.draft.clone()
        };
        provider.add_model(&self.manual.read(cx).value());
        provider
    }
}

fn form_field(name: &'static str, state: &Entity<InputState>) -> Div {
    col()
        .gap(px(5.))
        .child(label(name).text_color(rgb(TEXT)))
        .child(Input::new(state))
}

fn checkmark(checked: bool) -> Div {
    row()
        .size(px(17.))
        .flex_shrink_0()
        .justify_center()
        .rounded(px(5.))
        .border_1()
        .border_color(rgb(if checked { BORDER } else { MUTED }))
        .when(checked, |v| {
            v.bg(rgb(BORDER)).child(icon(I::Check, 13., WHITE))
        })
}

impl Studio {
    fn language_switcher(&self, cx: &Context<Self>) -> Div {
        let ui = tr(cx);
        let mut choices = row().w(px(151.)).gap(px(5.));
        // Keep both autonyms recognizable regardless of the current language.
        for (id, name, language) in [
            ("language-zh", "中文", Language::Zh),
            ("language-en", "English", Language::En),
        ] {
            choices = choices.child(choice(
                id,
                name,
                ui.language == language,
                cx,
                move |s, w, cx| s.set_language(language, w, cx),
            ));
        }
        row()
            .gap(px(10.))
            .child(small(ui.language_label))
            .child(choices)
    }

    fn set_language(&mut self, language: Language, w: &mut Window, cx: &mut Context<Self>) {
        let ui = language.text();
        install_language(language, cx);
        w.set_window_title(ui.app);
        // Refresh placeholders in place so unsaved form data, selection,
        // model discovery and in-flight requests survive the language change.
        let draft = self.draft();
        self.prompt.update(cx, |input, cx| {
            input.set_placeholder(ui.prompt, w, cx);
            if draft.prompt_tool.is_some() {
                input.set_value(ui.display_prompt(draft.prompt_tool, &draft.prompt), w, cx);
            }
        });
        for (state, hint) in [
            (&self.original, ui.original),
            (&self.detail, ui.detail_hint(self.tool)),
            (&self.custom, ui.dimensions),
        ] {
            state.update(cx, |input, cx| input.set_placeholder(hint, w, cx));
        }
        if let Some(edit) = &self.editor {
            if edit.suggested_name && edit.draft.kind == Kind::Compatible {
                edit.name
                    .update(cx, |input, cx| input.set_value(ui.compatible, w, cx));
            }
            for (state, hint) in [
                (&edit.name, ui.provider_name),
                (&edit.manual, ui.manual_model),
                (
                    &edit.key,
                    if edit.existing {
                        ui.existing_key
                    } else {
                        ui.new_key
                    },
                ),
            ] {
                state.update(cx, |input, cx| input.set_placeholder(hint, w, cx));
            }
        }
        match self.store.save_language(language) {
            Ok(()) if self.message == "语言设置保存失败，请检查配置目录权限" => {
                self.message.clear()
            }
            Err(error) => self.message = error.to_string(),
            _ => {}
        }
        w.refresh();
        cx.notify();
    }

    pub(super) fn show_settings(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.page(Page::Settings);
        let id = self.providers.active().map(|p| p.id);
        self.select_provider(id, w, cx);
        cx.notify();
    }
    fn select_provider(&mut self, id: Option<Uuid>, w: &mut Window, cx: &mut Context<Self>) {
        let p = self
            .providers
            .items
            .iter()
            .find(|p| Some(p.id) == id)
            .cloned()
            .unwrap_or_else(|| Kind::OpenAI.preset());
        let make_default = self.providers.items.is_empty() || self.providers.default == Some(p.id);
        self.editor = Some(Editor::new(p, make_default, id.is_some(), w, cx));
        self.message.clear();
        self.confirm = None;
    }
    fn preset(&mut self, kind: Kind, w: &mut Window, cx: &mut Context<Self>) {
        let Some(edit) = &mut self.editor else {
            return;
        };
        if edit.draft.kind == kind {
            return;
        }
        let mut preset = kind.preset();
        preset.name = tr(cx).kind(kind).into();
        preset.id = edit.draft.id;
        *edit = Editor::new(preset, edit.make_default, edit.existing, w, cx);
        edit.suggested_name = true;
        self.message.clear();
        self.confirm = None;
    }
    fn update_provider(
        &mut self,
        remove: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<()> {
        let edit = self.editor.as_ref().context("请选择供应商")?;
        let id = edit.draft.id;
        let mut next = self.providers.clone();
        if remove {
            if self.confirm != Some(Deletion::Provider(id)) {
                self.confirm = Some(Deletion::Provider(id));
                return Ok(());
            }
            next.remove(id);
        } else {
            next.save(edit.read(cx), edit.make_default)?;
        }
        self.persist_providers(next)?;
        if remove {
            self.show_settings(w, cx);
        } else {
            self.page(Page::Canvas);
        }
        Ok(())
    }

    fn persist_providers(&mut self, next: Providers) -> Result<()> {
        self.store
            .save_providers(&next)
            .inspect_err(|e| diagnostics::report("供应商配置保存失败，请检查目录权限", e))
            .context("无法写入用户配置目录")?;
        self.providers = next;
        Ok(())
    }

    pub(super) fn settings(&self, window: &Window, cx: &Context<Self>) -> Div {
        let ui = tr(cx);
        let Some(edit) = &self.editor else {
            return div();
        };
        // Leave the fixed card intact, but keep both columns' actions above the window edge.
        let spare = f32::from(window.viewport_size().height) - 62. - 638.;
        let margin = (spare / 2.).clamp(0., 30.);
        let bottom = 18. + (-spare).max(0.);
        let saved = &self.providers.items;
        let mut list = col()
            .flex_1()
            .min_h_0()
            .id("vendors")
            .overflow_y_scroll()
            .gap(px(8.));
        for (i, p) in saved.iter().enumerate() {
            let id = p.id;
            list = list.child(
                click(("provider-row", i), cx, move |s, w, cx| {
                    s.select_provider(Some(id), w, cx)
                })
                .rounded(px(9.))
                .gap(px(10.))
                .p(px(11.))
                .when(edit.draft.id == p.id, |v| v.bg(rgb(TINT)))
                .child(icon(I::Server, 16., ACCENT))
                .child(
                    col()
                        .flex_1()
                        .min_w_0()
                        .gap(px(4.))
                        .child(label(p.name.clone()).truncate())
                        .child(
                            row()
                                .gap(px(3.))
                                .child(small(p.model.clone()).min_w_0().truncate())
                                .when(p.models.len() > 1, |v| {
                                    v.child(small(ui.model_count(p.models.len())).flex_shrink_0())
                                }),
                        ),
                )
                .when(self.providers.default == Some(id), |v| {
                    v.child(badge(ui.default))
                }),
            );
        }
        if saved.is_empty() {
            list = list.child(
                col()
                    .mt(px(32.))
                    .gap(px(12.))
                    .items_center()
                    .child(icon(I::Server, 28., ACCENT))
                    .child(label(ui.no_providers))
                    .child(small(ui.provider_help)),
            );
        }
        let left = col()
            .w(px(252.))
            .flex_shrink_0()
            .h_full()
            .p(px(18.))
            .pb(px(bottom))
            .gap(px(16.))
            .bg(rgb(STRIP))
            .border_r_1()
            .border_color(rgb(LINE))
            .child(
                row()
                    .gap(px(8.))
                    .child(title(ui.providers))
                    .child(badge(saved.len().to_string()))
                    .child(spacer())
                    .child(icon_button(
                        "add-vendor",
                        I::Plus,
                        ui.add_provider,
                        cx,
                        |s, w, cx| s.select_provider(None, w, cx),
                    )),
            )
            .child(list)
            .child(
                Button::new("new-provider")
                    .icon(Icon::new(I::Plus))
                    .label(ui.add_provider)
                    .on_click(cx.listener(|s, _, w, cx| {
                        s.select_provider(None, w, cx);
                        cx.notify()
                    })),
            )
            .child(rule())
            .child(
                row()
                    .gap(px(7.))
                    .child(icon(I::LockKeyhole, 15., JADE))
                    .child(small(ui.plain_key)),
            )
            .child(rule())
            .child(self.update_settings_entry(cx));
        let mut tabs = row().gap(px(8.));
        for (i, k) in Kind::ALL.into_iter().enumerate() {
            tabs = tabs.child(
                choice(
                    ("kind", i),
                    ui.kind(k),
                    edit.draft.kind == k,
                    cx,
                    move |s, w, cx| s.preset(k, w, cx),
                )
                .h(px(37.)),
            );
        }
        let locked = self.providers.default == Some(edit.draft.id) || saved.is_empty();
        let form = col()
            .flex_shrink_0()
            .gap(px(10.))
            .py(px(4.))
            .px(px(30.))
            .child(
                row()
                    .gap(px(9.))
                    .child(icon(I::Settings2, 19., ACCENT))
                    .child(
                        title(if edit.existing {
                            ui.edit_provider
                        } else {
                            ui.new_provider
                        })
                        .text_size(px(17.)),
                    )
                    .child(spacer())
                    .child(
                        click("default-provider", cx, move |s, _, _| {
                            if !locked && let Some(e) = s.editor.as_mut() {
                                e.make_default = !e.make_default;
                            }
                        })
                        .gap(px(9.))
                        .rounded(px(6.))
                        .child(checkmark(edit.make_default))
                        .child(label(ui.set_default)),
                    ),
            )
            .child(col().gap(px(5.)).child(label(ui.api_type)).child(tabs))
            .child(form_field(ui.name, &edit.name))
            .child(
                col()
                    .gap(px(6.))
                    .child(form_field(ui.base_url, &edit.base))
                    .child(small(ui.url_hint)),
            )
            .child(form_field(ui.key, &edit.key))
            .child(edit.model_fields(cx));
        let body = col()
            .min_w_0()
            .flex_1()
            .h_full()
            .pt(px(14.))
            .pb(px(bottom))
            .gap(px(10.))
            .child(
                col()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(
                        col()
                            .id("provider-form")
                            .size_full()
                            .overflow_y_scroll()
                            .track_scroll(&edit.form_scroll)
                            .child(form),
                    )
                    .vertical_scrollbar(&edit.form_scroll),
            )
            .when(!self.message.is_empty(), |v| {
                v.child(
                    small(ui.message(&self.message))
                        .px(px(30.))
                        .text_color(rgb(WARNING)),
                )
            })
            .child(rule())
            .child(
                row()
                    .flex_shrink_0()
                    .px(px(30.))
                    .gap(px(10.))
                    .when(edit.existing, |v| {
                        v.child(
                            Button::new("delete-provider")
                                .ghost()
                                .icon(icon(I::Trash, 15., WARNING))
                                .label(if self.confirm == Some(Deletion::Provider(edit.draft.id)) {
                                    ui.confirm_delete
                                } else {
                                    ui.delete
                                })
                                .on_click(cx.listener(|s, _, w, cx| {
                                    if let Err(e) = s.update_provider(true, w, cx) {
                                        s.message = e.to_string()
                                    }
                                    cx.notify()
                                })),
                        )
                    })
                    .when(!edit.existing, |v| v.child(small(ui.no_request)))
                    .child(spacer())
                    .child(
                        Button::new("cancel-settings")
                            .label(ui.cancel)
                            .on_click(cx.listener(|s, _, _, cx| {
                                s.page(Page::Canvas);
                                cx.notify()
                            })),
                    )
                    .child(
                        Button::new("save-settings")
                            .primary()
                            .icon(Icon::new(I::Check))
                            .label(ui.save_provider)
                            .on_click(cx.listener(|s, _, w, cx| {
                                if let Err(e) = s.update_provider(false, w, cx) {
                                    s.message = e.to_string()
                                }
                                cx.notify()
                            })),
                    ),
            );
        col()
            .size_full()
            .child(
                masthead(cx)
                    .child(title(ui.settings))
                    .child(spacer())
                    .child(self.language_switcher(cx))
                    .child(separator())
                    .child(
                        click("close-settings", cx, |s, _, _| s.page(Page::Canvas))
                            .rounded(px(8.))
                            .p(px(8.))
                            .gap(px(8.))
                            .child(icon(I::ArrowLeft, 15., MUTED))
                            .child(label(ui.workspace)),
                    ),
            )
            .child(
                col()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .items_center()
                    .py(px(margin))
                    .child(
                        row()
                            .items_stretch()
                            .flex_shrink_0()
                            .w(px(845.))
                            .h(px(638.))
                            .bg(rgb(PANEL))
                            .border_1()
                            .border_color(rgb(LINE))
                            .rounded(px(10.))
                            .overflow_hidden()
                            .shadow_md()
                            .child(left)
                            .child(body),
                    ),
            )
    }
}
