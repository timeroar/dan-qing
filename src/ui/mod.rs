mod actions;
mod art;
mod canvas;
mod chat;
mod compare;
mod controls;
mod dialogs;
mod popover;
mod preview;
mod settings;
mod sidebar;
pub(crate) mod theme;
mod toolbar;
mod update;
use crate::diagnostics;
use shadewisp::i18n::{Language, Text};

use theme::*;

use crate::{
    image::{self, Picture},
    protocol::{self, ImportRequest},
    provider::{self, Draft, Job, Kind, Provider, Providers},
    storage::{Session, Status, Store, Ticket, Workspace},
    tools::Tool,
};
use anyhow::{Context as _, Result, ensure};
use canvas::{Pointer, View};
use controls::*;
use gpui_kit::component::slider::{Slider, SliderEvent, SliderState};
use gpui_kit::{
    assets::IconName as I,
    component::{
        Disableable as _, Icon, Sizable as _,
        button::{Button, ButtonVariants as _},
        input::{Input, InputEvent, InputState, Textarea, TextareaState},
    },
    prelude::FluentBuilder as _,
    *,
};
use settings::Editor;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use tokio::{runtime::Runtime, task::AbortHandle};
use uuid::Uuid;

struct Locale(Language);
impl Global for Locale {}

pub(crate) fn install_language(language: Language, cx: &mut App) {
    gpui_kit::component::set_locale(language.text().locale);
    cx.set_global(Locale(language));
}

fn tr(cx: &App) -> &'static Text {
    cx.global::<Locale>().0.text()
}

#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum Page {
    #[default]
    Canvas,
    Library,
    Settings,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Deletion {
    Session,
    Asset(Uuid),
    Provider(Uuid),
}

struct Pending {
    ticket: Ticket,
    handle: AbortHandle,
    start: std::time::Instant,
}

// Keep the window chrome, canvas and chat in a cached sibling of the
// popover. Its timer only invalidates the small demonstration view.
pub(crate) struct Desk {
    studio: Entity<Studio>,
    demo: Entity<popover::Demo>,
}

pub(crate) fn workspace(
    store: Store,
    work: Workspace,
    providers: Providers,
    runtime: Runtime,
    inbound_urls: Arc<Mutex<Vec<String>>>,
    window: &mut Window,
    cx: &mut App,
) -> Entity<Desk> {
    let demo = cx.new(|cx| popover::Demo::new(window, cx));
    let studio = cx.new(|cx| {
        Studio::new(
            store,
            work,
            providers,
            runtime,
            inbound_urls,
            demo.clone(),
            window,
            cx,
        )
    });
    cx.new(|_| Desk { studio, demo })
}

impl Render for Desk {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let demo = self.demo.clone();
        div()
            .size_full()
            .relative()
            .capture_key_down(cx.listener(|s, e: &KeyDownEvent, _, cx| {
                if e.keystroke.key == "escape" {
                    s.demo.update(cx, popover::Demo::dismiss);
                }
            }))
            .capture_any_mouse_down(move |_, _, cx| demo.update(cx, popover::Demo::dismiss))
            .child(
                self.studio
                    .clone()
                    .cached(StyleRefinement::default().size_full()),
            )
            .child(self.demo.clone())
    }
}

struct Studio {
    tool_buttons: popover::Buttons,
    /// Focused when selectable read-only text is pressed, so Ctrl/Cmd+C reaches
    /// the window root even when no input had focus.
    text_focus: FocusHandle,
    store: Store,
    work: Workspace,
    providers: Providers,
    editor: Option<Editor>,
    prompt: Entity<TextareaState>,
    custom: Entity<InputState>,
    name: Option<Entity<InputState>>,
    session_menu: Option<Uuid>,
    page: Page,
    tool: Option<Tool>,
    style: usize,
    subtract: bool,
    layers: bool,
    parameters: bool,
    original: Entity<InputState>,
    detail: Entity<InputState>,
    strength: Entity<SliderState>,
    tolerance: Entity<SliderState>,
    brush: Entity<SliderState>,
    chat_scroll: ScrollHandle,
    compare: Option<compare::Compare>,
    more_tools: bool,
    style_scroll: ScrollHandle,
    preview: Option<preview::Preview>,
    collaging: HashSet<Uuid>,
    confirm: Option<Deletion>,
    pending_import: Option<ImportRequest>,
    inbound_urls: Arc<Mutex<Vec<String>>>,
    protocol_poll: Option<Task<()>>,
    current_only: bool,
    library_page: usize,
    view: View,
    runtime: Runtime,
    pending: HashMap<Uuid, Pending>,
    message: String,
    autosave: Option<Task<()>>,
    update: update::UpdateState,
    update_hidden: Option<semver::Version>,
    update_platform: shadewisp::update::Platform,
}

impl Studio {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        store: Store,
        work: Workspace,
        providers: Providers,
        runtime: Runtime,
        inbound_urls: Arc<Mutex<Vec<String>>>,
        demo: Entity<popover::Demo>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let message = store.notice().unwrap_or_default().to_owned();
        let text_focus = cx.focus_handle();
        let draft = &work.current().draft;
        let ui = tr(cx);
        let prompt = cx.new(|cx| {
            TextareaState::new(window, cx)
                .rows(3)
                .placeholder(ui.prompt)
                .default_value(ui.display_prompt(draft.prompt_tool, &draft.prompt))
        });
        let custom = field(&draft.custom, ui.dimensions, window, cx);
        cx.subscribe(&prompt, |s, input, event, cx| {
            if matches!(event, InputEvent::Change) {
                s.draft_mut().prompt = input.read(cx).value().to_string();
                s.draft_mut().prompt_tool = None;
                s.defer_save(cx);
            }
        })
        .detach();
        cx.subscribe(&custom, |s, input, event, cx| {
            if matches!(event, InputEvent::Change) {
                s.draft_mut().custom = input.read(cx).value().to_string();
                s.defer_save(cx);
            }
        })
        .detach();
        cx.on_release(|s, _| {
            for (_, pending) in s.pending.drain() {
                pending.handle.abort();
            }
            if let Err(e) = s.store.save(&s.work) {
                diagnostics::report("关闭时保存工作区失败", &e);
            }
        })
        .detach();
        let tool = work.current().layout.as_ref().map(|_| Tool::Collage);
        let mut slider = |min, max, default_value: f32| {
            let entity = cx.new(|_| {
                SliderState::new()
                    .min(min)
                    .max(max)
                    .step(1.)
                    .default_value(default_value)
            });
            cx.subscribe(&entity, |_, _, _: &SliderEvent, cx| cx.notify())
                .detach();
            entity
        };
        let strength = slider(0., 100., 50.);
        let tolerance = slider(0., 255., 30.);
        let brush = slider(2., 240., 44.);
        let chat_scroll = ScrollHandle::new();
        chat_scroll.scroll_to_bottom();
        let mut this = Self {
            tool_buttons: popover::Buttons::new(demo, window, cx),
            text_focus,
            work,
            store,
            providers,
            runtime,
            prompt,
            custom,
            name: None,
            session_menu: None,
            view: View::default(),
            editor: None,
            tool,
            style: 0,
            subtract: false,
            layers: tool.is_some(),
            parameters: false,
            original: field("", ui.original, window, cx),
            detail: field("", ui.replace_hint, window, cx),
            strength,
            tolerance,
            brush,
            chat_scroll,
            compare: None,
            more_tools: false,
            style_scroll: ScrollHandle::new(),
            preview: None,
            collaging: HashSet::new(),
            confirm: None,
            pending_import: None,
            inbound_urls,
            protocol_poll: None,
            current_only: false,
            library_page: 0,
            page: Page::Canvas,
            pending: HashMap::new(),
            message,
            autosave: None,
            update: update::UpdateState::Idle,
            update_hidden: None,
            update_platform: shadewisp::update::Platform::detect(),
        };
        this.drain_protocol_urls();
        this.start_update_check(false, cx);
        this.start_protocol_poll(window, cx);
        this
    }

    fn drain_protocol_urls(&mut self) -> bool {
        let mut queued = Vec::new();
        if let Ok(mut guard) = self.inbound_urls.lock() {
            queued.append(&mut *guard);
        }
        if let Some(url) = protocol::take_pending_url(self.store.config_dir()) {
            queued.push(url);
        }
        if queued.is_empty() {
            return false;
        }
        for url in queued {
            self.queue_protocol_url(&url);
        }
        true
    }

    fn start_protocol_poll(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.protocol_poll = Some(cx.spawn_in(window, async |this, cx| {
            loop {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(750))
                    .await;
                if this
                    .update_in(cx, |s, window, cx| {
                        if s.drain_protocol_urls() {
                            window.activate_window();
                            cx.notify();
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        }));
    }

    fn queue_protocol_url(&mut self, url: &str) {
        match protocol::parse_import_url(url) {
            Ok(request) => {
                self.pending_import = Some(request);
                self.message.clear();
            }
            Err(_) => {
                self.message = "协议地址无效，未写入任何配置".into();
            }
        }
    }

    fn confirm_protocol_import(&mut self, accept: bool) {
        let Some(request) = self.pending_import.take() else {
            return;
        };
        match protocol::apply_import(&mut self.providers, request, accept) {
            Ok(true) => {
                if let Err(e) = self.store.save_providers(&self.providers) {
                    diagnostics::report("供应商配置保存失败，请检查目录权限", &e);
                    self.message = "无法写入用户配置目录".into();
                    return;
                }
                self.message = "已导入供应商配置".into();
            }
            Ok(false) => {}
            Err(e) => {
                self.message = e.to_string();
            }
        }
    }

    fn import_dialog(&self, cx: &Context<Self>) -> Div {
        let ui = tr(cx);
        let Some(request) = &self.pending_import else {
            return div();
        };
        let masked = protocol::mask_api_key(&request.api_key);
        let kind = ui.kind(request.kind);
        let name = request.name.clone();
        let base = request.base_url.clone();
        let model = request.model.clone();
        let name_line = format!("{}: {}", ui.name, name);
        let kind_line = format!("{}: {}", ui.import_kind, kind);
        let base_line = format!("{}: {}", ui.base_url, base);
        let model_line = format!("{}: {}", ui.import_model, model);
        let key_line = format!("{}: {}", ui.import_masked_key, masked);
        div()
            .absolute()
            .inset_0()
            .occlude()
            .flex()
            .items_center()
            .justify_center()
            .bg(rgba(0x101116cc))
            .child(
                col()
                    .w(px(460.))
                    .gap(px(12.))
                    .p(px(20.))
                    .rounded(px(12.))
                    .border_1()
                    .border_color(rgb(LINE))
                    .bg(rgb(PANEL))
                    .child(title(ui.import_provider_title))
                    .child(small(ui.import_provider_body))
                    .child(small(name_line))
                    .child(small(kind_line))
                    .child(small(base_line))
                    .child(small(model_line))
                    .child(small(key_line))
                    .child(
                        row()
                            .gap(px(10.))
                            .justify_end()
                            .child(
                                Button::new("protocol-import-cancel")
                                    .label(ui.import_provider_cancel)
                                    .on_click(cx.listener(|s, _, _, cx| {
                                        s.confirm_protocol_import(false);
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("protocol-import-confirm")
                                    .primary()
                                    .label(ui.import_provider_confirm)
                                    .on_click(cx.listener(|s, _, _, cx| {
                                        s.confirm_protocol_import(true);
                                        cx.notify();
                                    })),
                            ),
                    ),
            )
    }

    fn session(&self) -> &Session {
        self.work.current()
    }
    fn draft(&self) -> &Draft {
        &self.session().draft
    }
    fn draft_mut(&mut self) -> &mut Draft {
        &mut self.work.current_mut().draft
    }
    fn grok(&self) -> bool {
        self.providers
            .active()
            .is_some_and(|p| p.kind == Kind::Grok)
    }
    fn save(&mut self) {
        self.autosave = None;
        if let Err(e) = self.store.checkpoint(&mut self.work) {
            diagnostics::report("本机保存失败，请检查可用空间和目录权限", &e);
            self.message = "本机保存失败，请检查可用空间和目录权限".into();
        }
    }
    fn defer_save(&mut self, cx: &mut Context<Self>) {
        self.autosave = Some(cx.spawn(async |this, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(350))
                .await;
            let _ = this.update(cx, |s, cx| {
                s.save();
                cx.notify()
            });
        }));
        cx.notify();
    }
    fn page(&mut self, page: Page) {
        self.page = page;
        self.confirm = None;
        self.message.clear();
        self.name = None;
        self.session_menu = None;
        self.view.drag = None;
        if page != Page::Settings {
            self.editor = None
        }
    }
    fn set_prompt(
        &mut self,
        text: String,
        source: Option<Tool>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.prompt.update(cx, |state, cx| {
            state.set_value(tr(cx).display_prompt(source, &text), window, cx)
        });
        self.draft_mut().prompt = text;
        self.draft_mut().prompt_tool = source;
        self.save();
    }
    fn switch_session(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.page(Page::Canvas);
        self.view.release_mask(cx);
        self.view = View::default();
        self.tool = self.session().layout.as_ref().map(|_| Tool::Collage);
        self.chat_scroll.scroll_to_bottom();
        self.layers = self.tool.is_some();
        self.parameters = false;
        let d = self.draft();
        self.prompt.update(cx, |state, cx| {
            state.set_value(tr(cx).display_prompt(d.prompt_tool, &d.prompt), window, cx)
        });
        self.custom.update(cx, |state, cx| {
            state.set_value(d.custom.clone(), window, cx)
        });
        self.save();
    }
    fn close_tool(&mut self) {
        if self.tool == Some(Tool::Collage) {
            self.work.current_mut().cancel_collage();
            self.view.reset();
        }
        self.tool = None;
        self.view.pointer = Pointer::Select;
        self.view.drag = None;
        self.message.clear();
        self.save();
    }

    fn apply_tool(&mut self, tool: Tool, window: &mut Window, cx: &mut Context<Self>) {
        let ui = tr(cx);
        self.page(Page::Canvas);
        if self.tool == Some(tool) {
            return;
        }
        if self.session().layout.is_some() {
            self.message = "请先完成或取消拼图".into();
            return;
        }
        if self.session().running().is_some() {
            self.message = "请先结束当前会话的生成任务".into();
            return;
        }
        if tool == Tool::Collage {
            if let Err(e) = self.work.current_mut().begin_collage() {
                self.message = e.to_string();
                return;
            }
            self.layers = true;
            self.arrange();
        }
        self.tool = Some(tool);
        self.view.pointer = if tool.brush() {
            Pointer::Brush
        } else {
            Pointer::Select
        };
        self.view.reset();
        self.subtract = false;
        self.original = field("", ui.original, window, cx);
        self.detail = field("", ui.detail_hint(self.tool), window, cx);
        self.save();
    }

    fn header(&self, cx: &Context<Self>) -> Div {
        let ui = tr(cx);
        let active = self.providers.active();
        let model_count: usize = self.providers.items.iter().map(|p| p.models.len()).sum();
        let multiple = active.filter(|_| model_count > 1);
        masthead(cx)
            .child(icon(I::FolderOpen, 16., MUTED))
            .child(
                label(ui.session_name(self.session()))
                    .min_w_0()
                    .max_w(px(205.))
                    .truncate(),
            )
            .child(icon_button(
                "rename",
                I::PencilLine,
                ui.manage,
                cx,
                |s, w, cx| s.edit_name(w, cx),
            ))
            .child(spacer())
            .child(
                click("provider", cx, |s, w, cx| s.show_settings(w, cx))
                    .min_w_0()
                    .gap(px(8.))
                    .py(px(7.))
                    .px(px(11.))
                    .rounded(px(8.))
                    .bg(rgb(SURFACE))
                    .border_1()
                    .border_color(rgb(LINE))
                    .child(
                        div()
                            .size(px(7.))
                            .rounded_full()
                            .bg(rgb(if active.is_some() { JADE } else { 0xefaf6a })),
                    )
                    .child(
                        label(active.map_or_else(|| ui.no_provider.into(), |p| p.name.clone()))
                            .min_w_0()
                            .max_w(px(135.))
                            .truncate()
                            .text_size(px(12.)),
                    )
                    .when_some(active.filter(|_| model_count == 1), |v, p| {
                        let hint = format!("{} · {}", p.name, p.model);
                        v.tooltip(move |w, cx| {
                            gpui_kit::component::tooltip::Tooltip::new(hint.clone()).build(w, cx)
                        })
                        .child(small("·"))
                        .child(
                            small(p.model.clone())
                                .text_color(rgb(ACCENT))
                                .min_w_0()
                                .max_w(px(160.))
                                .truncate(),
                        )
                    })
                    .when(multiple.is_none(), |v| {
                        v.child(icon(I::ChevronDown, 14., MUTED))
                    }),
            )
            .when_some(multiple, |v, p| v.child(self.model_switcher(p, cx)))
            .child(icon_button(
                "settings",
                I::Settings,
                ui.settings,
                cx,
                |s, w, cx| s.show_settings(w, cx),
            ))
            .child(icon_button(
                "github",
                I::Github,
                ui.github,
                cx,
                |_, _, cx| {
                    let _ = shadewisp::update::open_repository();
                    cx.notify();
                },
            ))
            .child(separator())
            .child(
                Button::new("export")
                    .icon(Icon::new(I::Download))
                    .label(ui.export)
                    .small()
                    .disabled(self.work.selected().is_none())
                    .on_click(cx.listener(|s, _, w, cx| s.export(w, cx))),
            )
    }
}

impl Studio {
    /// True when a text field has keyboard focus, so Del/Backspace edit text.
    fn typing(&self, window: &Window, cx: &App) -> bool {
        let inputs = [
            Some(self.prompt.read(cx).focus_handle(cx)),
            Some(self.custom.read(cx).focus_handle(cx)),
            self.name.as_ref().map(|n| n.read(cx).focus_handle(cx)),
            Some(self.original.read(cx).focus_handle(cx)),
            Some(self.detail.read(cx).focus_handle(cx)),
        ];
        inputs
            .into_iter()
            .flatten()
            .any(|focus| focus.is_focused(window))
    }

    /// Esc closes the canvas menu; Del/Backspace remove the selected layer
    /// unless the user is typing in a text field.
    fn canvas_key(&mut self, e: &KeyDownEvent, window: &Window, cx: &mut Context<Self>) {
        let key = e.keystroke.key.as_str();
        if key == "escape" {
            if self.close_canvas_menu() {
                cx.notify();
            }
            return;
        }
        if !matches!(key, "delete" | "backspace")
            || e.keystroke.modifiers.modified()
            || self.page != Page::Canvas
            || self.preview.is_some()
            || self.confirm.is_some()
            || self.pending_import.is_some()
            || self.typing(window, cx)
        {
            return;
        }
        self.view.menu = None;
        if let Some(id) = self.session().selected {
            self.delete_layer(id);
            cx.stop_propagation();
            cx.notify();
        }
    }
}

impl Render for Studio {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = tr(cx);
        let root = col()
            .track_focus(&self.text_focus)
            .on_key_down(cx.listener(|s, e: &KeyDownEvent, w, cx| s.canvas_key(e, w, cx)))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|s, _, _, cx| {
                    // Presses elsewhere bubble here unless the menu stopped them.
                    if s.close_canvas_menu() {
                        cx.notify();
                    }
                }),
            )
            .size_full()
            .overflow_hidden()
            .bg(rgb(BG))
            .text_color(rgb(TEXT))
            .text_size(px(13.))
            .relative();
        if self.page == Page::Settings {
            return root
                .child(self.settings(window, cx))
                .children(self.update_overlays(cx));
        }
        if self.preview.is_some() {
            return root.child(self.preview_panel(window, cx));
        }
        let center = match self.page {
            Page::Library => self.library(cx),
            _ => self.canvas(window, cx),
        };
        root.child(self.header(cx))
            .child(
                row()
                    .items_stretch()
                    .flex_1()
                    .min_h_0()
                    .child(self.sidebar(cx))
                    .child(col().flex_1().min_w_0().child(center).when(
                        !self.message.is_empty(),
                        |v| {
                            v.child(
                                row()
                                    .gap(px(8.))
                                    .p(px(9.))
                                    .bg(rgb(BLUSH))
                                    .child(icon(I::CircleAlert, 15., WARNING))
                                    .child(
                                        selectable("status-message", ui.message(&self.message), cx)
                                            .flex_1()
                                            .min_w_0()
                                            .text_color(rgb(WARNING)),
                                    )
                                    .child(icon_button(
                                        "dismiss",
                                        I::X,
                                        ui.close,
                                        cx,
                                        |s, _, _| s.message.clear(),
                                    )),
                            )
                        },
                    ))
                    .child(self.chat(cx)),
            )
            .child(self.import_dialog(cx))
            .children(self.update_overlays(cx))
    }
}
