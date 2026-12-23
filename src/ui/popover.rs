//! One transient, non-interactive preview shared by the entire tool strip.
use super::*;
use std::{
    cell::Cell,
    rc::Rc,
    time::{Duration, Instant},
};

mod scenes;

const WIDTH: f32 = 306.;
const HEIGHT: f32 = 198.;
const MARGIN: f32 = 12.;
const GAP: f32 = 10.;
const HOLD: Duration = Duration::from_millis(200);
const FRAME: Duration = Duration::from_millis(60);
const DURATION: Duration = Duration::from_millis(1200);

// A software renderer composites the entire window for every change.
// Use fewer, distinct steps for a single slider or fade than for a moving brush.
fn frame_interval(tool: Tool, software: bool) -> Duration {
    if !software {
        return FRAME;
    }
    match tool {
        Tool::Enhance | Tool::LineArt | Tool::ChangeStyle | Tool::Watermark => DURATION / 3,
        _ => DURATION / 5,
    }
}

// Keep the whole card in the canvas column, including the two outer tools.
// Do not let a transient, undersized viewport spill the card into Chat.
fn position(button: Bounds<Pixels>, viewport: Size<Pixels>) -> Option<Point<Pixels>> {
    let left = px(LEFT + MARGIN);
    let right = viewport.width - px(RIGHT + WIDTH + MARGIN);
    let bottom = viewport.height - px(HEIGHT + MARGIN);
    if button.size.width <= px(0.) || right < left || bottom < px(MARGIN) {
        return None;
    }
    Some(point(
        (button.center().x - px(WIDTH / 2.)).clamp(left, right),
        (button.bottom() + px(GAP)).clamp(px(MARGIN), bottom),
    ))
}

#[derive(Default)]
struct Playback {
    active: Option<Tool>,
    progress: f32,
}

impl Playback {
    fn change(&mut self, tool: Tool, show: bool) -> bool {
        if show {
            if self.active == Some(tool) {
                return false;
            }
            self.active = Some(tool);
        } else if self.active == Some(tool) {
            self.active = None;
        } else {
            // A late leave or blur from the last button cannot close its successor.
            return false;
        }
        self.progress = 0.;
        true
    }

    fn advance(&mut self, elapsed: Duration) -> bool {
        if self.active.is_none() || self.progress >= 1. {
            return false;
        }
        self.progress = (elapsed.as_secs_f32() / DURATION.as_secs_f32()).min(1.);
        true
    }
}

type Anchor = Rc<Cell<Bounds<Pixels>>>;

pub(super) struct Demo {
    playback: Playback,
    anchor: Anchor,
    timer: Option<Task<()>>,
    software: bool,
}

impl Demo {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        cx.observe_window_activation(window, |s, w, cx| {
            if !w.is_window_active() {
                s.dismiss(cx)
            }
        })
        .detach();
        cx.observe_window_visibility(window, |s, visibility, _, cx| {
            if !visibility.is_visible() {
                s.dismiss(cx)
            }
        })
        .detach();
        cx.observe_window_bounds(window, |s, window, cx| {
            if s.playback.active.is_some() {
                // Let the strip measure its new buttons before reading their bounds.
                let this = cx.weak_entity();
                window.on_next_frame(move |_, cx| {
                    let _ = this.update(cx, |s, cx| {
                        if s.anchor.get().size.width == px(0.) {
                            s.dismiss(cx);
                        } else {
                            cx.notify();
                        }
                    });
                });
            }
        })
        .detach();
        Self {
            playback: Default::default(),
            anchor: Default::default(),
            timer: None,
            software: window
                .gpu_specs()
                .is_none_or(|gpu| gpu.is_software_emulated || gpu.device_name.contains("llvmpipe")),
        }
    }

    pub fn dismiss(&mut self, cx: &mut Context<Self>) {
        if let Some(tool) = self.playback.active {
            self.playback.change(tool, false);
            self.timer = None; // Dropping the GPUI task cancels the pending sleep.
            cx.notify();
        }
    }

    fn show(&mut self, tool: Tool, anchor: Anchor, cx: &mut Context<Self>) {
        if !self.playback.change(tool, true) {
            return;
        }
        self.anchor = anchor;
        self.timer = None;
        if cx.reduce_motion() {
            // A static result is preferable to a partly erased word or object.
            self.playback.progress = 1.;
        }
        cx.notify();
    }

    fn play(&mut self, tool: Tool, cx: &mut Context<Self>) {
        let interval = frame_interval(tool, self.software);
        self.timer = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(HOLD).await;
            let start = Instant::now();
            loop {
                cx.background_executor().timer(interval).await;
                let again = this.update(cx, |s, cx| {
                    if s.playback.active != Some(tool) || !s.playback.advance(start.elapsed()) {
                        return false;
                    }
                    cx.notify();
                    s.playback.progress < 1.
                });
                if !matches!(again, Ok(true)) {
                    break;
                }
            }
        }));
    }
}

impl Render for Demo {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(tool) = self.playback.active else {
            return div().absolute();
        };
        let Some(pos) = position(self.anchor.get(), window.viewport_size()) else {
            self.dismiss(cx);
            return div().absolute();
        };
        // Register all layers with the async GPUI asset cache before starting
        // playback. A slow first decode must not consume the "before" frame.
        let mut ready = true;
        let ui = tr(cx);
        let scene = scenes::draw(tool, self.playback.progress, ui, |asset| {
            if let Some(frame) = asset.clone().use_render_image(window, cx) {
                img(frame)
            } else {
                ready = false;
                img(asset)
            }
        });
        if !ready {
            return div().absolute();
        }
        if self.timer.is_none() && self.playback.progress < 1. {
            self.play(tool, cx);
        }
        col()
            .absolute()
            .left(pos.x)
            .top(pos.y)
            .w(px(WIDTH))
            .h(px(HEIGHT))
            .rounded(px(9.))
            .bg(rgb(PANEL))
            .shadow_md()
            .border_1()
            .border_color(rgb(BORDER))
            .p(px(8.))
            .child(scene)
            .child(
                row()
                    .flex_1()
                    .gap(px(7.))
                    .px(px(3.))
                    .pt(px(5.))
                    .child(icon(toolbar::tool_icon(tool), 16., JADE))
                    .child(title(ui.tool(tool)))
                    .child(spacer())
                    .child(small(ui.caption(tool))),
            )
    }
}

struct ButtonState {
    focus: FocusHandle,
    anchor: Anchor,
}

pub(super) struct Buttons {
    buttons: [ButtonState; Tool::ALL.len()],
    demo: Entity<Demo>,
}

impl Buttons {
    pub fn new(demo: Entity<Demo>, window: &mut Window, cx: &mut Context<Studio>) -> Self {
        let buttons = Tool::ALL.map(|tool| {
            let focus = cx.focus_handle().tab_stop(true);
            cx.on_focus(&focus, window, move |s, w, cx| {
                if w.last_input_was_keyboard() {
                    s.tool_buttons.toggle(tool, true, w, cx);
                    // Focus events arrive after paint. Schedule the changed overlay
                    // even when this is the last keystroke and no timer exists yet.
                    w.on_next_frame(|w, _| w.refresh());
                }
            })
            .detach();
            cx.on_blur(&focus, window, move |s, w, cx| {
                s.tool_buttons.toggle(tool, false, w, cx);
                w.on_next_frame(|w, _| w.refresh());
            })
            .detach();
            ButtonState {
                focus,
                anchor: Default::default(),
            }
        });
        Self { buttons, demo }
    }

    fn toggle(&self, tool: Tool, show: bool, w: &Window, cx: &mut App) {
        let anchor = &self.buttons[tool as usize].anchor;
        self.demo.update(cx, |demo, cx| {
            if show && w.is_visible() && anchor.get().size.width > px(0.) {
                demo.show(tool, anchor.clone(), cx)
            } else if demo.playback.active == Some(tool) {
                demo.dismiss(cx);
            }
        })
    }

    pub fn bind(
        &self,
        button: Stateful<Div>,
        tool: Tool,
        clearance: f32,
        cx: &Context<Studio>,
    ) -> Stateful<Div> {
        let state = &self.buttons[tool as usize];
        let anchor = state.anchor.clone();
        button
            .track_focus(&state.focus)
            .focus_visible(|v| v.bg(rgb(TINT)).border_1().border_color(rgb(ACCENT)))
            .on_hover(
                cx.listener(move |s, hover, w, cx| s.tool_buttons.toggle(tool, *hover, w, cx)),
            )
            .on_key_down(cx.listener(move |s, e: &KeyDownEvent, w, cx| {
                match e.keystroke.key.as_str() {
                    "escape" => s.tool_buttons.demo.update(cx, Demo::dismiss),
                    "enter" | "space" if !e.is_held => {
                        s.tool_buttons.demo.update(cx, Demo::dismiss);
                        s.apply_tool(tool, w, cx);
                        cx.notify();
                    }
                    _ => return,
                }
                w.prevent_default();
                cx.stop_propagation();
            }))
            .child(
                canvas(
                    move |mut bounds, _, _| {
                        // Keep previews of row one below the expanded overflow row too.
                        bounds.size.height += px(clearance);
                        anchor.set(bounds)
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0(),
            )
    }

    pub fn hide_overflow(&self) {
        for state in &self.buttons[toolbar::COMPACT_COUNT..] {
            state.anchor.set(Bounds::default());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Bounds, DURATION, FRAME, HEIGHT, LEFT, MARGIN, Playback, RIGHT, Tool, WIDTH, point,
        position, px, size,
    };
    #[test]
    fn hide_cancels_progress_and_reentry_restarts() {
        let mut p = Playback::default();
        assert!(!p.advance(FRAME));
        for t in Tool::ALL {
            assert!(p.change(t, true));
            assert_eq!(p.progress, 0.);
            assert!(p.advance(FRAME));
            assert!(!p.change(t, true));
            assert!(p.progress > 0.);
            assert!(p.change(t, false));
            assert_eq!(p.active, None);
            assert!(!p.advance(DURATION));
        }
    }

    #[test]
    fn late_leave_and_finished_animation_do_not_trigger_redraws() {
        let mut p = Playback::default();
        p.change(Tool::Erase, true);
        p.change(Tool::Watermark, true);
        assert!(!p.change(Tool::Erase, false));
        assert_eq!(p.active, Some(Tool::Watermark));
        assert!(p.advance(DURATION * 2));
        assert_eq!(p.progress, 1.);
        assert!(!p.advance(DURATION * 3));
    }

    #[test]
    fn clamp_to_canvas_for_both_rows_and_window_edges() {
        let anchor = |x, y| Bounds::new(point(px(x), px(y)), size(px(50.), px(48.)));
        for width in [1000., 1256., 1260., 1440., 1920.] {
            let view = size(px(width), px(650.));
            for y in [65., 121.] {
                let left = position(anchor(LEFT, y), view).unwrap();
                let right = position(anchor(width - RIGHT - 50., y), view).unwrap();
                assert_eq!(left.x, px(LEFT + MARGIN));
                assert_eq!(right.x + px(WIDTH + MARGIN), px(width - RIGHT));
                assert_eq!(left.y, px(y + 48. + super::GAP));
                let mid = (width + LEFT - RIGHT) / 2.;
                assert_eq!(
                    position(anchor(mid - 25., y), view).unwrap().x,
                    px(mid - WIDTH / 2.)
                );
            }
            assert_eq!(position(anchor(0., -80.), view).unwrap().y, px(MARGIN));
            assert_eq!(
                position(anchor(0., 625.), view).unwrap().y,
                px(650. - HEIGHT - MARGIN)
            );
        }
    }

    #[test]
    fn hidden_button_or_too_little_space_has_no_preview() {
        let view = size(px(1260.), px(786.));
        assert_eq!(position(Bounds::default(), view), None);
        let button = Bounds::new(point(px(250.), px(65.)), size(px(49.), px(49.)));
        for viewport in [size(px(800.), view.height), size(view.width, px(150.))] {
            assert_eq!(position(button, viewport), None);
        }
    }
}
