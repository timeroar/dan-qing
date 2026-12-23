//! All scenes share a 288 × 144 logical stage. Only the clips, transforms,
//! opacities, brush and localized lettering change during playback.
use super::*;

const W: f32 = 288.;
const H: f32 = 144.;

fn rect(x: f32, y: f32, w: f32, h: f32) -> Div {
    div().absolute().left(px(x)).top(px(y)).w(px(w)).h(px(h))
}

fn layer(image: Img, x: f32, y: f32, w: f32, h: f32) -> Div {
    rect(x, y, w, h).child(image.size_full().object_fit(ObjectFit::Fill))
}

fn full(image: Img) -> Div {
    layer(image, 0., 0., W, H)
}

// Reveal an unscaled section of the scene without re-decoding or resampling it.
fn clip(x: f32, y: f32, w: f32, h: f32, contents: Div) -> Div {
    rect(x, y, w, h)
        .overflow_hidden()
        .child(rect(-x, -y, W, H).child(contents))
}

fn ease(v: f32) -> f32 {
    let v = v.clamp(0., 1.);
    v * v * (3. - 2. * v)
}

fn nib(x: f32, y: f32) -> Div {
    rect(x - 13., y - 13., 26., 26.)
        .rounded_full()
        .bg(rgb(CINNABAR))
        .border_2()
        .border_color(rgb(WHITE))
        .flex()
        .items_center()
        .justify_center()
        .child(icon(I::Paintbrush, 14., WHITE))
}

// Leave the two halves visible at rest, including with reduced motion.
fn compare(before: Img, after: Img, p: f32) -> Div {
    let x = W * (1. - 0.55 * p);
    full(before)
        .child(clip(x, 0., W - x, H, full(after)))
        .when(p > 0., |v| {
            v.child(rect(x - 1., 0., 2., H).bg(rgb(WHITE))).child(
                row()
                    .absolute()
                    .left(px(x - 12.))
                    .top(px(H / 2. - 12.))
                    .size(px(24.))
                    .justify_center()
                    .bg(rgb(BG))
                    .rounded_full()
                    .border_1()
                    .border_color(rgb(WHITE))
                    .child(icon(I::ChevronLeft, 11., WHITE))
                    .child(icon(I::ChevronRight, 11., WHITE)),
            )
        })
}

fn checkerboard() -> impl IntoElement {
    canvas(
        |_, _, _| (),
        |bounds, _, window, _| {
            for j in 0..12 {
                for i in (j % 2..24).step_by(2) {
                    let origin = bounds.origin + point(px(i as f32 * 12.), px(j as f32 * 12.));
                    window.paint_quad(fill(
                        Bounds::new(origin, size(px(12.), px(12.))),
                        rgb(0x9399a9),
                    ));
                }
            }
        },
    )
    .absolute()
    .inset_0()
}

fn tile(image: Img, x: f32, y: f32, w: f32, h: f32) -> Div {
    rect(x, y, w, h)
        .border_2()
        .border_color(rgb(PANEL))
        .overflow_hidden()
        .child(image.size_full().object_fit(ObjectFit::Cover))
}

fn sign(p: f32, ui: &'static Text) -> Div {
    // Erase the old lettering from right to left, then type the replacement.
    let width = (2. * p - 1.).abs() * 90.;
    rect(99., 36., 90., 50.)
        .child(
            rect(0., 0., width, 50.).overflow_hidden().child(
                rect(0., 0., 90., 50.)
                    .flex()
                    .justify_center()
                    .items_center()
                    .font_weight(FontWeight::BOLD)
                    .text_size(px(if ui.language == Language::Zh {
                        31.
                    } else {
                        24.
                    }))
                    .text_color(rgb(0xfff2bc))
                    .child(if p < 0.5 { ui.cafe } else { ui.flowers }),
            ),
        )
        .when(p < 1., |v| v.child(rect(width, 8., 2., 34.).bg(rgb(JADE))))
}

pub(super) fn draw(
    tool: Tool,
    progress: f32,
    ui: &'static Text,
    mut load: impl FnMut(std::sync::Arc<Image>) -> Img,
) -> Div {
    let p = ease(progress);
    let scene = div()
        .relative()
        .flex_shrink_0()
        .w(px(W))
        .h(px(H))
        .bg(rgb(BG))
        .rounded(px(5.))
        .overflow_hidden();
    match tool {
        Tool::Enhance => scene.child(compare(load(art::soft()), load(art::cat()), p)),
        Tool::Erase => {
            let x = 78. + 132. * p;
            let y = 79. + 32. * (progress * std::f32::consts::TAU * 2.).sin();
            scene
                .child(full(load(art::beach())))
                .child(clip(
                    x,
                    0.,
                    W - x,
                    H,
                    layer(load(art::umbrella()), 78., 23., 130., 106.),
                ))
                .when(p < 1., |v| v.child(nib(x, y)))
        }
        Tool::Watermark => scene.child(full(load(art::night()))).child(
            rect(75., 50., 138., 44.)
                .flex()
                .items_center()
                .justify_center()
                .border_2()
                .border_color(rgb(WHITE))
                .rounded(px(5.))
                .text_color(rgb(WHITE))
                .text_size(px(26.))
                .font_weight(FontWeight::BOLD)
                .child("SAMPLE")
                .opacity(0.78 * (1. - p)),
        ),
        Tool::Cutout => scene
            .bg(rgb(0xcad0dc))
            .child(checkerboard())
            .child(rect(0., 0., W * (1. - p), H).bg(rgb(0x7761bb)))
            .child(layer(load(art::phones()), 80., 5., 128., 132.)),
        Tool::Outpaint => {
            let x = 78. * (1. - p);
            let y = 28. * (1. - p);
            scene
                .child(clip(x, y, W - 2. * x, H - 2. * y, full(load(art::road()))))
                .child(
                    rect(x, y, W - 2. * x, H - 2. * y)
                        .border_2()
                        .border_color(rgb(JADE)),
                )
                .child(
                    rect(78., 28., 132., 88.)
                        .border_1()
                        .border_dashed()
                        .border_color(rgb(WHITE)),
                )
        }
        Tool::Collage => scene
            .child(tile(
                load(art::night()),
                112. + 48. * p,
                8. * (1. - p),
                128.,
                72.,
            ))
            .child(tile(
                load(art::beach()),
                104. + 56. * p,
                59. + 13. * p,
                128.,
                72.,
            ))
            .child(tile(
                load(art::cat()),
                32. * (1. - p),
                16. * (1. - p),
                160.,
                112. + 32. * p,
            )),
        Tool::LocalReplace => {
            let swap = ease((p - 0.2) / 0.6);
            scene
                .child(full(load(art::desk())))
                .child(layer(load(art::mug()), 103., 25., 100., 94.).opacity(1. - swap))
                .child(layer(load(art::cactus()), 105., 25., 81., 94.).opacity(swap))
                .child(
                    rect(96., 19., 112., 108.)
                        .border_2()
                        .border_dashed()
                        .rounded(px(6.))
                        .border_color(rgb(0x23577a)),
                )
        }
        Tool::TextReplace => scene.child(full(load(art::shop()))).child(sign(p, ui)),
        Tool::Repair => {
            let y = p * H;
            scene
                .child(full(load(art::tram())))
                .child(clip(0., y, W, H - y, full(load(art::cracks()))))
                .when(p > 0. && p < 1., |v| {
                    v.child(rect(0., y - 1., W, 2.).bg(rgb(WHITE)).opacity(0.85))
                })
        }
        Tool::ChangeStyle => scene.child(compare(load(art::sun()), load(art::moon()), p)),
        Tool::Redraw => {
            let y = p * H;
            scene
                .child(full(load(art::sketch())))
                .child(clip(0., 0., W, y, full(load(art::rocket()))))
                .when(p < 1., |v| {
                    v.child(nib(
                        144. + 85. * (progress * std::f32::consts::TAU * 1.5).sin(),
                        y.clamp(14., 130.),
                    ))
                })
        }
        Tool::Similar => {
            let a = ease(progress * 1.55);
            let b = ease((progress - 0.32) * 1.55);
            scene
                .child(tile(load(art::daisy()), 96. - 96. * a, 10., 96., 124.))
                .child(tile(load(art::sunflower()), 96. + 96. * b, 10., 96., 124.))
                .child(tile(load(art::poppy()), 96., 4., 96., 136.))
        }
        Tool::LineArt => scene.child(compare(load(art::camera()), load(art::outline()), p)),
    }
}
