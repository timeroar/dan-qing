use super::*;
use std::sync::Arc;

pub(super) struct Preview {
    instance: Uuid,
    id: Uuid,
    turns: u8,
    zoom: f32,
    image: Option<Arc<RenderImage>>,
    loading: bool,
}

/// GPUI uploads BGRA, whereas the image module stores straight RGBA pixels.
pub(super) fn render_pixels(mut pixels: ::image::RgbaImage) -> Arc<RenderImage> {
    for p in pixels.pixels_mut() {
        p.0.swap(0, 2)
    }
    Arc::new(RenderImage::new([::image::Frame::new(pixels)]))
}

// Rotate the GPUI cache's BGRA bytes in place of decoding the source file again.
// The input is borrowed on a worker and the output retains GPUI's channel order.
fn rotate_frame(source: &RenderImage) -> Option<Arc<RenderImage>> {
    let size = source.size(0);
    let view = ::image::ImageBuffer::<::image::Rgba<u8>, _>::from_raw(
        size.width.0.try_into().ok()?,
        size.height.0.try_into().ok()?,
        source.as_bytes(0)?,
    )?;
    let pixels = ::image::imageops::rotate90(&view);
    Some(Arc::new(RenderImage::new([::image::Frame::new(pixels)])))
}

impl Studio {
    // Use the cached thumbnail while a larger original is still decoding.
    pub(super) fn full_image(
        &self,
        id: Uuid,
        element: impl Into<ElementId>,
        cx: &App,
    ) -> Stateful<Img> {
        let preview = self.store.preview(id);
        let ui = tr(cx);
        img(self.store.path(id))
            .with_loading(move || {
                img(preview.clone())
                    .size_full()
                    .object_fit(ObjectFit::Contain)
                    .into_any_element()
            })
            .with_fallback(move || {
                row()
                    .size_full()
                    .justify_center()
                    .child(small(ui.load_failed).text_color(rgb(WARNING)))
                    .into_any_element()
            })
            .id(element)
    }
    pub(super) fn view_image(&mut self, id: Uuid) {
        if self.work.asset(id).is_none() {
            return;
        }
        self.message.clear();
        self.preview = Some(Preview {
            instance: Uuid::new_v4(),
            id,
            turns: 0,
            zoom: 1.,
            image: None,
            loading: false,
        });
    }
    fn rotate_preview(&mut self, cx: &mut Context<Self>) {
        let Some(p) = &mut self.preview else { return };
        if p.loading {
            return;
        }
        let instance = p.instance;
        let next = (p.turns + 1) % 4;
        let source = if let Some(frame) = &p.image {
            frame.clone()
        } else {
            match cx.fetch_asset::<ImgResourceLoader>(&self.store.path(p.id).into()) {
                Some(Ok(frame)) => frame,
                Some(Err(_)) => {
                    diagnostics::event("大图预览解码失败");
                    self.message = "图片加载失败".into();
                    return;
                }
                None => {
                    self.message = "正在载入图片，请稍后再旋转".into();
                    return;
                }
            }
        };
        self.message.clear();
        p.loading = true;
        let job = self.runtime.spawn_blocking(move || rotate_frame(&source));
        cx.spawn(async move |this, cx| {
            let result = job.await;
            let _ = this.update(cx, |s, cx| {
                if let Some(p) = &mut s.preview
                    && p.instance == instance
                    && p.loading
                {
                    p.loading = false;
                    if let Ok(Some(img)) = result {
                        if let Some(old) = p.image.replace(img) {
                            cx.drop_image(old, None);
                        }
                        p.turns = next;
                    } else {
                        diagnostics::event("无法旋转预览");
                        s.message = "无法旋转预览".into()
                    }
                    cx.notify()
                }
            });
        })
        .detach();
    }
    pub(super) fn preview_panel(&self, w: &Window, cx: &Context<Self>) -> Div {
        let ui = tr(cx);
        let Some(p) = &self.preview else { return div() };
        let (id, turns) = (p.id, p.turns);
        let display = if let Some(frame) = p.image.clone() {
            img(frame).id("rotated-preview")
        } else {
            self.full_image(id, "full-preview", cx)
        };
        let size = w.viewport_size();
        let bar = masthead(cx)
            .child(title(ui.preview))
            .child(small("PNG / JPEG / WebP"))
            .child(spacer())
            .child(
                small(ui.message(&self.message))
                    .text_color(rgb(WARNING))
                    .min_w_0()
                    .truncate(),
            )
            .child(icon_button(
                "smaller",
                I::Minus,
                ui.zoom_out,
                cx,
                |s, _, _| {
                    if let Some(p) = &mut s.preview {
                        p.zoom = (p.zoom / 1.25).max(0.2)
                    }
                },
            ))
            .child(label(format!("{:.0}%", p.zoom * 100.)))
            .child(icon_button("larger", I::Plus, ui.zoom_in, cx, |s, _, _| {
                if let Some(p) = &mut s.preview {
                    p.zoom = (p.zoom * 1.25).min(8.)
                }
            }))
            .child(chip(
                "rotate",
                if p.loading { ui.rotating } else { ui.rotate },
                false,
                cx,
                |s, _, cx| s.rotate_preview(cx),
            ))
            .children(self.preview_compare_chip(id, cx))
            .child(chip(
                "download-preview",
                ui.download,
                true,
                cx,
                move |s, w, cx| s.download(id, turns, w, cx),
            ))
            .child(chip("close-preview", ui.close, false, cx, |s, _, cx| {
                if let Some(image) = s.preview.take().and_then(|p| p.image) {
                    cx.drop_image(image, None)
                }
                s.message.clear()
            }));
        if let Some(view) = self.preview_compare(id, cx) {
            return col().size_full().child(bar).child(view);
        }
        col().size_full().child(bar).child(
            div()
                .id("preview-area")
                .overflow_scroll()
                .flex_1()
                .min_h_0()
                .child(
                    row()
                        .justify_center()
                        .w(size.width * p.zoom.max(1.))
                        .h((size.height - px(62.)) * p.zoom.max(1.))
                        .child(
                            display
                                .object_fit(ObjectFit::Contain)
                                .w((size.width - px(48.)) * p.zoom)
                                .h((size.height - px(110.)) * p.zoom),
                        ),
                ),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{DevicePixels, render_pixels, rotate_frame, size};

    #[test]
    fn rotate_cached_frame_preserves_bgra_and_returns_to_source() {
        let rgba =
            ::image::RgbaImage::from_fn(2, 3, |x, y| ::image::Rgba([x as u8, y as u8, 183, 255]));
        let original = render_pixels(rgba);
        let mut rotated = rotate_frame(&original).unwrap();
        assert_eq!(rotated.size(0), size(DevicePixels(3), DevicePixels(2)));
        assert_eq!(&rotated.as_bytes(0).unwrap()[..4], &[183, 2, 0, 255]);
        for _ in 0..3 {
            rotated = rotate_frame(&rotated).unwrap();
        }
        assert_eq!(rotated.as_bytes(0), original.as_bytes(0));
    }
}
