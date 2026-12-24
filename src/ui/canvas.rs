use super::*;
use crate::{
    image::{Expansion, Rect, Transform},
    storage::{Asset, Layer},
};
use std::{cell::RefCell, rc::Rc, sync::Arc};

#[derive(Clone, Copy, Default, PartialEq)]
pub(super) enum Pointer {
    #[default]
    Select,
    Pan,
    Brush,
    Eraser,
    Wand,
}

#[derive(Clone, Copy)]
enum Motion {
    Pan,
    Move(Uuid),
    Resize {
        layer: Uuid,
        rect: Rect,
        corner: usize,
        pixels: [u32; 2],
    },
    Paint(Uuid),
}
#[derive(Clone, Copy)]
pub(super) struct Drag {
    motion: Motion,
    pos: [f32; 2],
    zoom: f32,
}

type CacheKey = (Uuid, Uuid, Uuid, Uuid);
pub(super) struct View {
    pub pointer: Pointer,
    pub drag: Option<Drag>,
    zoom: f32,
    pan: [f32; 2],
    hits: Rc<RefCell<Vec<(Uuid, Rect)>>>,
    mask: Option<(CacheKey, Arc<RenderImage>)>,
    preparing: Option<CacheKey>,
    selecting: Option<CacheKey>,
    /// Right-click menu bound to the layer that was under the pointer.
    pub menu: Option<CanvasMenu>,
}

#[derive(Clone, Copy)]
pub(super) struct CanvasMenu {
    pub layer: Uuid,
    pub position: Point<Pixels>,
}

impl Default for View {
    fn default() -> Self {
        Self {
            pointer: Pointer::Select,
            drag: None,
            zoom: 1.,
            pan: [0.; 2],
            hits: Default::default(),
            mask: None,
            preparing: None,
            selecting: None,
            menu: None,
        }
    }
}
impl View {
    pub(super) fn reset(&mut self) {
        self.zoom = 1.;
        self.pan = [0.; 2];
        self.drag = None
    }
    pub(super) fn release_mask(&mut self, cx: &mut App) {
        if let Some((_, old)) = self.mask.take() {
            cx.drop_image(old, None);
        }
    }
    fn zoom(&mut self, factor: f32) {
        self.zoom = (self.zoom * factor).clamp(0.1, 12.);
    }
}
fn xy(p: Point<Pixels>) -> [f32; 2] {
    [p.x.into(), p.y.into()]
}
fn grid() -> impl IntoElement {
    canvas(
        |_, _, _| (),
        |bounds, _, window, _| {
            let w = f32::from(bounds.size.width) as usize;
            let h = f32::from(bounds.size.height) as usize;
            for x in (11..w).step_by(22) {
                for y in (11..h).step_by(22) {
                    let start = bounds.origin + point(px(x as f32), px(y as f32));
                    window.paint_quad(
                        fill(Bounds::new(start, size(px(1.5), px(1.5))), rgb(GRID))
                            .corner_radii(px(1.)),
                    );
                }
            }
        },
    )
    .absolute()
    .size_full()
}

impl Studio {
    fn expansion(&self) -> Option<Expansion> {
        (self.tool == Some(Tool::Outpaint)).then_some(self.draft().expansion)
    }
    fn scale(&self, w: &Window) -> f32 {
        let dims = if let Some(l) = &self.session().layout {
            l.size
        } else if let Some(a) = self.work.selected() {
            let [w, h, ..] = self
                .expansion()
                .map_or([a.w, a.h, 0, 0], |e| e.frame(a.w, a.h));
            [w, h]
        } else {
            return self.view.zoom;
        };
        let viewport = w.viewport_size();
        let extra = match self.tool {
            Some(Tool::LocalReplace | Tool::TextReplace) => 225.,
            Some(t) if t.brush() => 178.,
            Some(_) => 132.,
            None => 0.,
        };
        let fit_w = (f32::from(viewport.width) - LEFT - RIGHT - 60.) / dims[0] as f32;
        let more = if self.compact_tools(w) && self.more_tools {
            toolbar::EXTRA_HEIGHT
        } else {
            0.
        };
        let fit_h = (f32::from(viewport.height) - 246. - extra - more) / dims[1] as f32;
        fit_w.min(fit_h).clamp(0.005, 1.) * self.view.zoom
    }

    fn mask_key(&self) -> Option<CacheKey> {
        Some((
            self.session().selected?,
            self.work.selected()?.id,
            self.session().selection.revision,
            self.session().id,
        ))
    }
    pub(super) fn region(&mut self, pos: Option<[u32; 2]>, cx: &mut Context<Self>) {
        let Some(key) = self.mask_key() else {
            self.message = "请先选择图片".into();
            return;
        };
        if self.view.selecting.is_some() {
            return;
        }
        let path = self.store.path(key.1);
        let tolerance = self.tolerance.read(cx).value().start() as u8;
        let subtract = self.subtract;
        self.view.selecting = Some(key);
        let job = self.runtime.spawn_blocking(move || {
            let img = image::read_pixels(&path)?;
            let mut selection = image::Selection::default();
            match pos {
                Some(pt) => selection.wand(&img, pt, tolerance, subtract)?,
                None => selection.background(&img, tolerance, subtract)?,
            }
            selection.strokes.pop().context("选区为空")
        });
        cx.spawn(async move |this, cx| {
            let result = job.await.context("识别已中断").and_then(|r| r);
            let _ = this.update(cx, |s, cx| {
                if s.view.selecting != Some(key) {
                    return;
                }
                s.view.selecting = None;
                if s.mask_key() == Some(key) && s.tool.is_some_and(Tool::brush) {
                    match result {
                        Ok(stroke) => {
                            s.work.current_mut().selection.push(stroke);
                            s.save()
                        }
                        Err(e) => {
                            diagnostics::report("图片选区识别失败", &e);
                            s.message = e.to_string()
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach()
    }

    fn sync_mask(&mut self, cx: &mut Context<Self>) {
        let painting = self
            .view
            .drag
            .is_some_and(|d| matches!(d.motion, Motion::Paint(_)));
        if painting {
            return;
        }
        let key = self.mask_key().filter(|_| {
            self.tool.is_some_and(Tool::brush) && !self.session().selection.strokes.is_empty()
        });
        if self.view.mask.as_ref().map(|v| v.0) == key {
            return;
        }
        self.view.release_mask(cx);
        let Some(key) = key else { return };
        // Keep at most one full-resolution mask in flight while the user draws quickly.
        if self.view.preparing.is_some() {
            return;
        }
        let Some(a) = self.work.selected() else {
            return;
        };
        let (w, h) = (a.w, a.h);
        let strokes = self.session().selection.strokes.clone();
        self.view.preparing = Some(key);
        let job = self.runtime.spawn_blocking(move || {
            let map = image::coverage(w, h, &strokes)?;
            let mut overlay = ::image::RgbaImage::new(w, h);
            for (p, covered) in overlay.pixels_mut().zip(map) {
                if covered != 0 {
                    *p = ::image::Rgba(MASK);
                }
            }
            Ok::<_, anyhow::Error>(preview::render_pixels(overlay))
        });
        cx.spawn(async move |this, cx| {
            let r = job.await;
            let _ = this.update(cx, |s, cx| {
                if s.view.preparing != Some(key) {
                    return;
                }
                if s.mask_key() != Some(key) || !s.tool.is_some_and(Tool::brush) {
                    s.view.preparing = None;
                    cx.notify();
                    return;
                }
                if let Ok(Ok(frame)) = r {
                    s.view.preparing = None;
                    s.view.mask = Some((key, frame));
                } else {
                    s.view.preparing = None;
                    // A failed raster must not be scheduled again every frame.
                    s.view.mask =
                        Some((key, preview::render_pixels(::image::RgbaImage::new(1, 1))));
                    diagnostics::event("选区蒙版生成失败");
                    s.message = "选区损坏，请清空后重试".into()
                }
                cx.notify()
            });
        })
        .detach()
    }

    fn pointer_down(&mut self, ev: &MouseDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        // A left press anywhere on the canvas dismisses the right-click menu.
        self.view.menu = None;
        focus_canvas(self, w, cx);
        let pos = xy(ev.position);
        let selected = self.session().selected;
        let zoom = self.scale(w);
        let hit = self
            .view
            .hits
            .borrow()
            .iter()
            .rev()
            .find(|(id, r)| {
                (self.view.pointer == Pointer::Select || Some(*id) == selected)
                    && r.source(pos, [1, 1]).is_some()
            })
            .copied();
        let motion = match self.view.pointer {
            Pointer::Brush | Pointer::Eraser | Pointer::Wand => {
                let Some((id, r)) = hit else { return };
                let Some(a) = self.work.selected() else {
                    return;
                };
                let Some(p) = r.source(pos, [a.w, a.h]) else {
                    return;
                };
                if self.view.pointer == Pointer::Wand {
                    self.region(Some(p.map(|v| v as u32)), cx);
                    cx.notify();
                    return;
                }
                let radius = self.brush.read(cx).value().start() / 2.;
                let sel = &mut self.work.current_mut().selection;
                if self.view.pointer == Pointer::Eraser {
                    sel.erase(p, radius)
                } else {
                    sel.begin(p, radius)
                }
                Motion::Paint(id)
            }
            Pointer::Pan => Motion::Pan,
            Pointer::Select => {
                let handle = self
                    .view
                    .hits
                    .borrow()
                    .iter()
                    .find(|(id, _)| Some(*id) == selected)
                    .and_then(|(_, r)| {
                        r.corners().iter().position(|p| {
                            (pos[0] - p[0]).abs() <= 8. && (pos[1] - p[1]).abs() <= 8.
                        })
                    });
                if let Some(corner) = handle
                    && let Some(l) = self.session().selected_layer()
                    && let Some(a) = self.work.selected()
                    && self.expansion().is_none()
                {
                    let pixels = [a.w, a.h];
                    Motion::Resize {
                        layer: l.id,
                        rect: Rect::centered(l.offset, pixels, l.scale),
                        corner,
                        pixels,
                    }
                } else if let Some((id, _)) = hit {
                    if selected != Some(id) {
                        self.work.current_mut().select(Some(id));
                        self.view.zoom = (self.view.zoom * zoom / self.scale(w)).clamp(0.1, 12.);
                    }
                    if ev.click_count >= 2
                        && let Some(a) = self.work.selected()
                    {
                        self.view_image(a.id);
                        cx.notify();
                        return;
                    }
                    Motion::Move(id)
                } else {
                    Motion::Pan
                }
            }
        };
        self.view.drag = Some(Drag { motion, pos, zoom });
        cx.notify()
    }

    fn hit_layer(&self, pos: [f32; 2]) -> Option<Uuid> {
        let selected = self.session().selected;
        self.view
            .hits
            .borrow()
            .iter()
            .rev()
            .find(|(id, r)| {
                (self.view.pointer == Pointer::Select || Some(*id) == selected)
                    && r.source(pos, [1, 1]).is_some()
            })
            .map(|(id, _)| *id)
    }

    /// Right-click on an image selects it and opens the layer menu bound to it.
    /// Right-click on empty canvas only closes an open menu.
    fn context_down(&mut self, ev: &MouseDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        self.view.drag = None;
        let hit = self.hit_layer(xy(ev.position));
        self.view.menu = hit.map(|layer| CanvasMenu {
            layer,
            position: ev.position,
        });
        if let Some(id) = hit {
            if self.session().selected != Some(id) {
                let zoom = self.scale(w);
                self.work.current_mut().select(Some(id));
                self.view.zoom = (self.view.zoom * zoom / self.scale(w)).clamp(0.1, 12.);
            }
            focus_canvas(self, w, cx);
        }
        cx.notify()
    }

    pub(super) fn close_canvas_menu(&mut self) -> bool {
        self.view.menu.take().is_some()
    }

    fn canvas_menu(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let menu = self.view.menu?;
        // The bound layer may have been removed meanwhile.
        let layer = menu.layer;
        if !self.session().layers.iter().any(|l| l.id == layer) {
            return None;
        }
        let ui = tr(cx);
        let item = |id: &'static str, label: &'static str, danger: bool| {
            click(id, cx, |_, _, _| {})
                .h(px(28.))
                .px(px(10.))
                .rounded(px(6.))
                .text_size(px(12.))
                .text_color(rgb(if danger { WARNING } else { TEXT }))
                .child(label)
        };
        let panel = col()
            .id("canvas-menu")
            .occlude()
            .min_w(px(140.))
            .p(px(4.))
            .gap(px(2.))
            .bg(rgb(PANEL))
            .border_1()
            .border_color(rgb(LINE))
            .rounded(px(8.))
            .shadow_lg()
            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                item("canvas-menu-copy", ui.copy_image, false).on_click(cx.listener(
                    move |s, _, _, cx| {
                        cx.stop_propagation();
                        s.view.menu = None;
                        s.copy_layer_image(layer, cx);
                        cx.notify();
                    },
                )),
            )
            .child(
                item("canvas-menu-export", ui.save_image_as, false).on_click(cx.listener(
                    move |s, _, w, cx| {
                        cx.stop_propagation();
                        s.view.menu = None;
                        s.export_layer(layer, w, cx);
                        cx.notify();
                    },
                )),
            )
            .child(rule())
            .child(
                item("canvas-menu-delete", ui.delete, true).on_click(cx.listener(
                    move |s, _, _, cx| {
                        cx.stop_propagation();
                        s.view.menu = None;
                        s.delete_layer(layer);
                        cx.notify();
                    },
                )),
            );
        Some(
            deferred(
                anchored()
                    .position(menu.position)
                    .snap_to_window_with_margin(px(8.))
                    .child(panel),
            )
            .with_priority(1),
        )
    }

    fn pointer_move(&mut self, ev: &MouseMoveEvent, cx: &mut Context<Self>) {
        let Some(drag) = self.view.drag else { return };
        let pos = xy(ev.position);
        let delta = [pos[0] - drag.pos[0], pos[1] - drag.pos[1]];
        match drag.motion {
            Motion::Pan => {
                self.view.pan[0] += delta[0];
                self.view.pan[1] += delta[1];
            }
            Motion::Move(id) => {
                if let Some(l) = self
                    .work
                    .current_mut()
                    .selected_mut()
                    .filter(|l| l.id == id)
                {
                    l.offset[0] += delta[0] / drag.zoom;
                    l.offset[1] += delta[1] / drag.zoom;
                }
            }
            Motion::Resize {
                layer,
                rect,
                corner,
                pixels,
            } => {
                let [x, y] = rect.corners()[corner];
                if let Some((center, k)) = rect.resize(
                    corner,
                    [x + delta[0] / drag.zoom, y + delta[1] / drag.zoom],
                    pixels,
                ) && let Some(l) = self
                    .work
                    .current_mut()
                    .selected_mut()
                    .filter(|l| l.id == layer)
                {
                    l.offset = center;
                    l.scale = k;
                }
                cx.notify();
                return;
            }
            Motion::Paint(id) => {
                let hit = self
                    .view
                    .hits
                    .borrow()
                    .iter()
                    .find(|(layer, _)| *layer == id)
                    .copied();
                if self.session().selected == Some(id)
                    && let Some((_, r)) = hit
                    && let Some(a) = self.work.selected()
                    && let Some(p) = r.source(pos, [a.w, a.h])
                {
                    self.work.current_mut().selection.extend(p);
                } else {
                    self.view.drag = None;
                    self.save()
                }
            }
        }
        if let Some(d) = &mut self.view.drag {
            d.pos = pos
        }
        cx.notify()
    }
    fn pointer_up(&mut self, _: &MouseUpEvent, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(d) = self.view.drag.take() {
            if !matches!(d.motion, Motion::Pan) {
                self.save()
            }
            cx.notify();
        }
    }

    fn render_layer(&self, l: &Layer, a: &Asset, view: Transform, cx: &App) -> Div {
        let id = l.id;
        let selected = self.session().selected == Some(id);
        let scale = l.scale * view.zoom;
        let [mut x, mut y] = view.screen(l.offset);
        let mut wrapper = row().size_full().absolute().justify_center();
        let expanding = self.expansion();
        if selected && let Some(e) = expanding {
            let [w, h, dx, dy] = e.frame(a.w, a.h);
            wrapper = wrapper.child(
                row().absolute().size_full().justify_center().child(
                    div()
                        .flex_shrink_0()
                        .relative()
                        .left(px(x))
                        .top(px(y))
                        .w(px(w as f32 * scale))
                        .h(px(h as f32 * scale))
                        .border_2()
                        .border_dashed()
                        .border_color(rgb(ACCENT))
                        .bg(rgba((JADE << 8) | 0x32)),
                ),
            );
            x += (dx as f32 - w.saturating_sub(a.w) as f32 / 2.) * scale;
            y += (dy as f32 - h.saturating_sub(a.h) as f32 / 2.) * scale;
        }
        let hits = self.view.hits.clone();
        let highlight = selected && self.view.pointer == Pointer::Select && expanding.is_none();
        let overlay = self
            .view
            .mask
            .as_ref()
            .filter(|(key, _)| key.0 == id && key.1 == a.id)
            .map(|(_, img)| img.clone());
        let live = selected
            && self
                .view
                .drag
                .is_some_and(|d| matches!(d.motion, Motion::Paint(_)));
        let stroke = if live {
            self.session().selection.strokes.last().cloned()
        } else {
            None
        };
        let erasing = self.view.pointer == Pointer::Eraser;
        wrapper.child(
            div()
                .relative()
                .flex_shrink_0()
                .left(px(x))
                .top(px(y))
                .w(px(a.w as f32 * scale))
                .h(px(a.h as f32 * scale))
                .child(
                    self.full_image(a.id, ("canvas-layer", id.as_u64_pair().0), cx)
                        .size_full()
                        .object_fit(ObjectFit::Fill),
                )
                .when_some(overlay, |v, overlay| {
                    v.child(
                        div()
                            .absolute()
                            .inset_0()
                            .child(img(overlay).size_full().object_fit(ObjectFit::Fill)),
                    )
                })
                .child(
                    div().absolute().inset_0().child(
                        canvas(
                            move |b, _, _| {
                                hits.borrow_mut().push((
                                    id,
                                    Rect {
                                        origin: xy(b.origin),
                                        size: [b.size.width.into(), b.size.height.into()],
                                    },
                                ));
                            },
                            move |bounds, _, w, _| {
                                if highlight {
                                    w.paint_quad(outline(bounds, rgb(ACCENT), BorderStyle::Solid));
                                    for p in [
                                        bounds.origin,
                                        bounds.top_right(),
                                        bounds.bottom_right(),
                                        bounds.bottom_left(),
                                    ] {
                                        w.paint_quad(
                                            fill(
                                                Bounds::centered_at(p, size(px(10.), px(10.))),
                                                rgb(ACCENT),
                                            )
                                            .corner_radii(px(3.)),
                                        );
                                        w.paint_quad(
                                            fill(
                                                Bounds::centered_at(p, size(px(6.), px(6.))),
                                                rgb(PANEL),
                                            )
                                            .corner_radii(px(2.)),
                                        );
                                    }
                                }
                                if let Some(line) = stroke {
                                    let r = px(line.radius * scale);
                                    line.sample(|x, y| {
                                        let p = bounds.origin + point(px(x * scale), px(y * scale));
                                        w.paint_quad(
                                            fill(
                                                Bounds::centered_at(p, size(r * 2., r * 2.)),
                                                rgba(if erasing {
                                                    0xffffff77
                                                } else {
                                                    u32::from_be_bytes(MASK)
                                                }),
                                            )
                                            .corner_radii(r),
                                        )
                                    })
                                }
                            },
                        )
                        .size_full(),
                    ),
                ),
        )
    }

    pub(super) fn canvas(&mut self, window: &Window, cx: &mut Context<Self>) -> Div {
        let ui = tr(cx);
        self.sync_mask(cx);
        let zoom = self.scale(window);
        let view = Transform::new([0., 0.], self.view.pan, zoom);
        self.view.hits.borrow_mut().clear();
        let mut stage = div()
            .flex_1()
            .min_h_0()
            .relative()
            .overflow_hidden()
            .bg(rgb(BG))
            .cursor(match self.view.pointer {
                Pointer::Select => CursorStyle::Arrow,
                Pointer::Pan => CursorStyle::OpenHand,
                _ => CursorStyle::Crosshair,
            })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|s, e, w, cx| s.pointer_down(e, w, cx)),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|s, e, w, cx| s.context_down(e, w, cx)),
            )
            .on_mouse_move(cx.listener(|s, e, _, cx| s.pointer_move(e, cx)))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::pointer_up))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::pointer_up))
            .on_scroll(cx.listener(|s, e: &ScrollEvent, _, cx| {
                if s.view.drag.is_none() {
                    let delta = f32::from(e.delta.pixel_delta(px(22.)).y);
                    s.view.zoom((delta * 0.004).clamp(-0.4, 0.4).exp());
                    cx.notify();
                }
            }))
            .on_drop(cx.listener(|s, files: &ExternalPaths, _, cx| {
                s.import_files(files.paths().to_vec(), false, cx)
            }))
            .child(grid());
        let layout = self.session().layout.as_ref();
        if let Some(l) = layout {
            let [w, h] = l.size;
            let [r, g, b, a] = l.background;
            stage = stage.child(
                row().absolute().size_full().justify_center().child(
                    div()
                        .flex_shrink_0()
                        .relative()
                        .left(px(self.view.pan[0]))
                        .top(px(self.view.pan[1]))
                        .w(px(w as f32 * zoom))
                        .h(px(h as f32 * zoom))
                        .bg(rgba(u32::from_be_bytes([r, g, b, a])))
                        .border_1()
                        .border_color(rgb(ACCENT)),
                ),
            );
        }
        let isolate = self.tool.is_some_and(|t| t.brush() || t == Tool::Outpaint);
        for l in self
            .session()
            .layers
            .iter()
            .filter(|l| l.visible && (!isolate || self.session().selected == Some(l.id)))
        {
            if let Some(a) = self.work.asset(l.asset) {
                stage = stage.child(self.render_layer(l, a, view, cx))
            }
        }
        if self.work.selected().is_none() {
            let collaging = layout.is_some();
            stage = stage.child(
                col().size_full().justify_center().items_center().child(
                    col()
                        .items_center()
                        // Keep both languages readable over the white collage sheet.
                        .when(collaging, |v| v.bg(rgb(PANEL)).p(px(16.)).rounded(px(10.)))
                        .gap(px(13.))
                        .child(icon(I::ImagePlus, 40., ACCENT))
                        .child(
                            title(if collaging { ui.add_tiles } else { ui.start })
                                .text_size(px(18.)),
                        )
                        .child(small(if collaging {
                            ui.collage_hint
                        } else if self.tool.is_some() {
                            ui.tool_hint
                        } else {
                            ui.start_hint
                        }))
                        .child(
                            row()
                                .pt(px(6.))
                                .gap(px(10.))
                                .child(
                                    Button::new("upload").label(ui.import_local).on_click(
                                        cx.listener(|s, _, w, cx| s.import(false, w, cx)),
                                    ),
                                )
                                .child(Button::new("browse").ghost().label(ui.browse).on_click(
                                    cx.listener(|s, _, _, cx| {
                                        s.page(Page::Library);
                                        s.library_page = 0;
                                        cx.notify();
                                    }),
                                )),
                        ),
                ),
            );
        }
        let dims = if layout.is_some() {
            "2048 × 1536".into()
        } else {
            self.work.selected().map_or_else(
                || ui.blank.into(),
                |a| {
                    let [w, h, ..] = self
                        .expansion()
                        .map_or([a.w, a.h, 0, 0], |e| e.frame(a.w, a.h));
                    format!("{w} × {h} px")
                },
            )
        };
        let layer = self.session().selected_layer();
        let footer = row()
            .h(px(43.))
            .flex_shrink_0()
            .gap(px(5.))
            .px(px(12.))
            .bg(rgb(BAR))
            .border_t_1()
            .border_color(rgb(LINE))
            .child(small(dims))
            .when(
                !self.compact_tools(window) && self.view.selecting.is_none(),
                |v| {
                    v.child(spacer())
                        .child(small(if self.work.selected().is_some() {
                            ui.canvas_hint
                        } else {
                            ui.hover_hint
                        }))
                },
            )
            .when(self.view.selecting.is_some(), |v| {
                v.child(badge(ui.detecting))
            })
            .child(spacer())
            .child(icon_button(
                "zoom-out",
                I::Minus,
                ui.zoom_out,
                cx,
                |s, _, _| s.view.zoom(0.8),
            ))
            .child(
                small(format!("{:.0}%", zoom * 100.))
                    .w(px(42.))
                    .text_center(),
            )
            .child(icon_button(
                "zoom-in",
                I::Plus,
                ui.zoom_in,
                cx,
                |s, _, _| s.view.zoom(1.25),
            ))
            .child(icon_button(
                "fit",
                I::Maximize2,
                ui.fit,
                cx,
                move |s, _, _| {
                    let fit = zoom / s.view.zoom;
                    s.view.reset();
                    if s.session().layout.is_none()
                        && let Some(l) = s.session().selected_layer()
                    {
                        let scale = l.scale;
                        let zoom = (1. / scale).clamp(0.1, 12.);
                        s.view.pan = l.offset.map(|x| -x * fit * zoom);
                        s.view.zoom = zoom;
                    }
                },
            ));
        let actions = row()
            .h(px(40.))
            .px(px(9.))
            .gap(px(4.))
            .flex_shrink_0()
            .bg(rgb(BAR))
            .child(chip(
                "select",
                ui.select,
                self.view.pointer == Pointer::Select,
                cx,
                |s, _, _| s.view.pointer = Pointer::Select,
            ))
            .child(chip(
                "pan",
                ui.pan,
                self.view.pointer == Pointer::Pan,
                cx,
                |s, _, _| s.view.pointer = Pointer::Pan,
            ))
            .child(separator())
            .child(chip(
                "undo",
                ui.undo,
                layout.is_none() && layer.is_some_and(|l| !l.undo.is_empty()),
                cx,
                |s, _, _| {
                    s.work.current_mut().step_layer(false);
                    s.save()
                },
            ))
            .child(chip(
                "redo",
                ui.redo,
                layout.is_none() && layer.is_some_and(|l| !l.redo.is_empty()),
                cx,
                |s, _, _| {
                    s.work.current_mut().step_layer(true);
                    s.save()
                },
            ))
            .child(spacer())
            .child(chip("preview", ui.preview, false, cx, |s, _, _| {
                if let Some(a) = s.work.selected() {
                    s.view_image(a.id)
                }
            }))
            .child(chip("import", ui.import, false, cx, |s, w, cx| {
                s.import(false, w, cx)
            }));
        col()
            .flex_1()
            .min_h_0()
            .relative()
            .children(self.canvas_menu(cx))
            .child(self.ai_toolbar(window, cx))
            .child(actions)
            .child(stage)
            .child(footer)
    }
}

/// Give the studio surface keyboard focus after a canvas press, so Del reaches
/// it. A text input that had focus loses it, as when clicking away from a field.
fn focus_canvas(s: &Studio, w: &mut Window, cx: &mut App) {
    if !s.text_focus.is_focused(w) {
        w.focus(&s.text_focus, cx);
    }
}
