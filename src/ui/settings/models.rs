use super::*;
use gpui_kit::component::{
    menu::{DropdownMenu, PopupMenu, PopupMenuItem},
    tooltip::Tooltip,
};
use std::ops::Range;

const ROW_HEIGHT: f32 = 32.;
const VISIBLE_ROWS: usize = 4;

pub(super) enum Catalog {
    Idle,
    Loading(AbortHandle),
    Ready(Vec<String>),
    Failed(String),
}

impl Drop for Catalog {
    fn drop(&mut self) {
        if let Self::Loading(handle) = self {
            handle.abort();
        }
    }
}

impl Studio {
    pub(in crate::ui) fn model_switcher(&self, p: &Provider, cx: &Context<Self>) -> AnyElement {
        let ui = tr(cx);
        let mut hint = format!("{} · {}", ui.switch_model, p.model);
        if self.providers.items.len() > 1 {
            hint.push('\n');
            hint.push_str(ui.switch_default);
        }
        if !self.pending.is_empty() {
            hint.push('\n');
            hint.push_str(ui.future_only);
        }
        let studio = cx.weak_entity();
        Button::new("current-model")
            .small()
            .h(px(34.))
            .child(
                small(p.model.clone())
                    .text_color(rgb(ACCENT))
                    .min_w_0()
                    .max_w(px(160.))
                    .truncate(),
            )
            .tooltip(hint)
            .dropdown_caret(true)
            .dropdown_menu_with_anchor(Anchor::TopRight, move |mut menu, _, cx| {
                let Some(view) = studio.upgrade() else {
                    return menu;
                };
                let providers = &view.read(cx).providers;
                let Some(active) = providers.active() else {
                    return menu;
                };
                menu = menu
                    .min_w(px(190.))
                    .max_w(px(360.))
                    .max_h(px(300.))
                    .scrollable(true);
                for (i, provider) in providers.items.iter().enumerate() {
                    if i > 0 {
                        menu = menu.separator();
                    }
                    if providers.items.len() > 1 {
                        // Disabled rows give group headings the same ellipsis as model names.
                        menu = menu.item(PopupMenuItem::new(provider.name.clone()).disabled(true));
                    }
                    menu = Self::model_items(menu, provider, active.id, &studio);
                }
                menu
            })
            .into_any_element()
    }

    fn model_items(
        mut menu: PopupMenu,
        provider: &Provider,
        active: Uuid,
        studio: &WeakEntity<Self>,
    ) -> PopupMenu {
        let id = provider.id;
        for name in &provider.models {
            let selected = id == active && provider.model == *name;
            let name = name.clone();
            let studio = studio.clone();
            menu = menu.item(PopupMenuItem::new(name.clone()).checked(selected).on_click(
                move |_, _, cx| {
                    let _ = studio.update(cx, |s, cx| {
                        if let Err(e) = s.store.switch_model(&mut s.providers, id, &name) {
                            diagnostics::report("切换模型失败", &e);
                            s.message = e.to_string();
                        }
                        cx.notify();
                    });
                },
            ));
        }
        menu
    }

    fn fetch_models(&mut self, cx: &mut Context<Self>) {
        let Some(edit) = &mut self.editor else { return };
        if matches!(edit.catalog, Catalog::Loading(_)) {
            return;
        }
        self.message.clear();
        let connection = self.providers.connection(
            edit.draft.id,
            &edit.base.read(cx).value(),
            &edit.key.read(cx).value(),
        );
        let connection = match connection {
            Ok(connection) => connection,
            Err(error) => {
                edit.catalog = Catalog::Failed(error.to_string());
                cx.notify();
                return;
            }
        };
        let job = self.runtime.spawn(connection.fetch_models());
        let id = job.id();
        edit.catalog = Catalog::Loading(job.abort_handle());
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = job.await.context("获取模型列表已中断").and_then(|r| r);
            let _ = this.update(cx, |s, cx| {
                let Some(edit) = &mut s.editor else { return };
                // A changed address, key or editor invalidates even an already completed task.
                if !matches!(&edit.catalog, Catalog::Loading(handle) if handle.id() == id) {
                    return;
                }
                edit.catalog = match result {
                    Ok(names) => {
                        edit.catalog_scroll = UniformListScrollHandle::new();
                        edit.form_scroll.scroll_to_bottom();
                        Catalog::Ready(names)
                    }
                    Err(error) => Catalog::Failed(error.to_string()),
                };
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn add_manual_model(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(edit) = &mut self.editor else { return };
        let value = edit.manual.read(cx).value();
        let name = value.trim();
        if name.is_empty() {
            self.message = "请先输入模型名".into();
        } else {
            self.message.clear();
            edit.draft.add_model(name);
            edit.manual.update(cx, |v, cx| v.set_value("", w, cx));
            if let Some(index) = edit.draft.models.iter().position(|id| id == name) {
                edit.saved_scroll
                    .scroll_to_item(index, ScrollStrategy::Nearest);
            }
            edit.form_scroll.scroll_to_bottom();
        }
        cx.notify();
    }
}

#[derive(Clone, Copy)]
enum List {
    Available,
    Saved,
}

impl Editor {
    pub(super) fn model_fields(&self, cx: &Context<Studio>) -> Div {
        let ui = tr(cx);
        let loading = matches!(self.catalog, Catalog::Loading(_));
        let available = self.models(List::Available).len();
        let mut section = col().gap(px(8.)).child(
            row()
                .gap(px(10.))
                .child(label(ui.models))
                .when_some(
                    match &self.catalog {
                        Catalog::Ready(names) if names.is_empty() => Some(ui.no_models.to_string()),
                        Catalog::Ready(names) => Some(ui.model_status(names.len())),
                        _ => None,
                    },
                    |row, hint| row.child(small(hint)),
                )
                .child(spacer())
                .child(
                    Button::new("fetch-models")
                        .small()
                        .icon(Icon::new(I::Download))
                        .label(if loading { ui.fetching } else { ui.fetch })
                        .disabled(loading)
                        .on_click(cx.listener(|s, _, _, cx| s.fetch_models(cx))),
                ),
        );
        match &self.catalog {
            Catalog::Ready(names) if !names.is_empty() => {
                section = section.child(self.model_list(List::Available, cx));
            }
            Catalog::Failed(message) => {
                section =
                    section.child(small(ui.message(message)).w_full().text_color(rgb(WARNING)));
            }
            _ => {}
        }
        section
            .child(
                row()
                    .gap(px(8.))
                    .child(div().min_w_0().flex_1().child(Input::new(&self.manual)))
                    .child(
                        Button::new("add-model")
                            .icon(Icon::new(I::Plus))
                            .label(ui.add)
                            .on_click(cx.listener(|s, _, w, cx| s.add_manual_model(w, cx))),
                    ),
            )
            .child(
                row()
                    .gap(px(7.))
                    .child(label(ui.selected_models))
                    .child(badge(self.draft.models.len().to_string()))
                    .child(spacer())
                    .child(small(ui.save_hint)),
            )
            .child(
                // Reserve the space while picking so checking a row never moves it under the pointer.
                col()
                    .when(available > 0, |v| {
                        v.min_h(px(ROW_HEIGHT * VISIBLE_ROWS as f32 + 2.))
                    })
                    .when(self.draft.models.is_empty(), |v| {
                        v.child(small(ui.select_models))
                    })
                    .when(!self.draft.models.is_empty(), |v| {
                        v.child(self.model_list(List::Saved, cx))
                    }),
            )
    }

    fn models(&self, list: List) -> &[String] {
        match list {
            List::Saved => &self.draft.models,
            List::Available => match &self.catalog {
                Catalog::Ready(names) => names,
                _ => &[],
            },
        }
    }

    fn model_list(&self, list: List, cx: &Context<Studio>) -> Div {
        let (id, handle) = match list {
            List::Available => ("available-models", &self.catalog_scroll),
            List::Saved => ("saved-models", &self.saved_scroll),
        };
        let len = self.models(list).len();
        let rows = uniform_list(
            id,
            len,
            cx.processor(move |s, range: Range<usize>, _, cx| {
                let Some(edit) = &s.editor else { return vec![] };
                let names = edit.models(list);
                range
                    .filter_map(|index| {
                        let name = names.get(index)?;
                        Some(match list {
                            List::Available => edit.available_row(index, name, cx),
                            List::Saved => edit.saved_row(index, name, cx),
                        })
                    })
                    .collect()
            }),
        )
        .track_scroll(handle)
        .size_full();
        col()
            .relative()
            .flex_shrink_0()
            .h(px(ROW_HEIGHT * len.min(VISIBLE_ROWS) as f32 + 2.))
            .rounded(px(8.))
            .overflow_hidden()
            .border_1()
            .border_color(rgb(LINE))
            .bg(rgb(STRIP))
            .child(rows)
            .when(len > VISIBLE_ROWS, |v| {
                v.on_scroll(|_, _, cx| cx.stop_propagation())
            })
            .vertical_scrollbar(handle)
    }

    fn available_row(&self, index: usize, name: &str, cx: &Context<Studio>) -> Div {
        let checked = self.draft.models.iter().any(|id| id == name);
        let name = name.to_string();
        let tooltip = name.clone();
        row().w_full().h(px(ROW_HEIGHT)).child(
            click(("available", index), cx, move |s, _, _| {
                if let Some(edit) = &mut s.editor {
                    if checked {
                        edit.draft.remove_model(&name);
                    } else {
                        edit.draft.add_model(&name);
                        edit.saved_scroll.scroll_to_bottom();
                    }
                    s.message.clear();
                }
            })
            .size_full()
            .gap(px(9.))
            .px(px(12.))
            .when(checked, |v| v.bg(rgb(TINT)))
            .child(checkmark(checked))
            .child(label(tooltip.clone()).min_w_0().truncate())
            .tooltip(move |w, cx| Tooltip::new(tooltip.clone()).build(w, cx)),
        )
    }

    fn saved_row(&self, index: usize, name: &str, cx: &Context<Studio>) -> Div {
        let ui = tr(cx);
        let current = self.draft.model == name;
        let tooltip = name.to_string();
        let remove = name.to_string();
        row()
            .w_full()
            .h(px(ROW_HEIGHT))
            .gap(px(8.))
            .px(px(12.))
            .child(
                label(name.to_string())
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .id(("model-name", index))
                    .tooltip(move |w, cx| Tooltip::new(tooltip.clone()).build(w, cx)),
            )
            .when(current, |v| v.child(badge(ui.current)))
            .when(!current, |v| {
                let name = name.to_string();
                v.child(chip(
                    ("select-model", index),
                    ui.use_model,
                    false,
                    cx,
                    move |s, _, _| {
                        if let Some(edit) = &mut s.editor
                            && let Err(e) = edit.draft.select_model(&name)
                        {
                            s.message = e.to_string();
                        }
                    },
                ))
            })
            .child(icon_button(
                ("remove-model", index),
                I::X,
                ui.remove_model,
                cx,
                move |s, _, _| {
                    if let Some(edit) = &mut s.editor {
                        edit.draft.remove_model(&remove);
                    }
                },
            ))
    }
}
