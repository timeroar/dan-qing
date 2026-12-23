use super::*;
use std::path::PathBuf;

#[derive(Clone, Copy)]
pub struct Transform {
    origin: [f32; 2],
    pub zoom: f32,
}
impl Transform {
    pub fn new(center: [f32; 2], pan: [f32; 2], zoom: f32) -> Self {
        Self {
            origin: [center[0] + pan[0], center[1] + pan[1]],
            zoom,
        }
    }
    pub fn screen(self, point: [f32; 2]) -> [f32; 2] {
        [
            self.origin[0] + point[0] * self.zoom,
            self.origin[1] + point[1] * self.zoom,
        ]
    }
    pub fn local(self, point: [f32; 2]) -> [f32; 2] {
        [
            (point[0] - self.origin[0]) / self.zoom,
            (point[1] - self.origin[1]) / self.zoom,
        ]
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Rect {
    pub origin: [f32; 2],
    pub size: [f32; 2],
}
impl Rect {
    pub fn centered(center: [f32; 2], size: [u32; 2], scale: f32) -> Self {
        let size = size.map(|n| n as f32 * scale);
        Self {
            origin: [center[0] - size[0] * 0.5, center[1] - size[1] * 0.5],
            size,
        }
    }
    pub fn source(self, p: [f32; 2], pixels: [u32; 2]) -> Option<[f32; 2]> {
        let mut result = [0.; 2];
        for i in 0..2 {
            let t = (p[i] - self.origin[i]) / self.size[i];
            if pixels[i] == 0 || self.size[i] <= 0. || !(0.0..1.0).contains(&t) {
                return None;
            }
            result[i] = t * pixels[i] as f32;
        }
        Some(result)
    }
    pub fn corners(self) -> [[f32; 2]; 4] {
        let [x, y] = self.origin;
        let [w, h] = self.size;
        [[x, y], [x + w, y], [x + w, y + h], [x, y + h]]
    }
    /// Scale about the opposite corner, projecting the pointer onto the diagonal.
    pub fn resize(
        self,
        index: usize,
        point: [f32; 2],
        pixels: [u32; 2],
    ) -> Option<([f32; 2], f32)> {
        if index >= 4 || check_size(pixels[0], pixels[1]).is_err() {
            return None;
        }
        let fixed = self.corners()[(index + 2) % 4];
        let [w, h] = pixels.map(|v| v as f32);
        let dx = if index == 0 || index == 3 { -w } else { w };
        let dy = if index < 2 { -h } else { h };
        let scale = ((point[0] - fixed[0]) * dx + (point[1] - fixed[1]) * dy) / (w * w + h * h);
        if !scale.is_finite() {
            return None;
        }
        let limit = (8192. / w.max(h)).min((MAX_PIXELS as f32 / (w * h)).sqrt());
        let k = scale.clamp(1. / w.max(h), limit);
        Some(([fixed[0] + dx * k / 2., fixed[1] + dy * k / 2.], k))
    }
}

#[derive(Clone, PartialEq)]
pub struct Tile {
    pub path: PathBuf,
    pub offset: [f32; 2],
    pub scale: f32,
}

pub fn grid_cell(
    size: [u32; 2],
    gap: u32,
    count: usize,
    i: usize,
    pixels: [u32; 2],
) -> Result<([f32; 2], f32)> {
    ensure!(i < count, "没有可排版的图片");
    check_size(size[0], size[1])?;
    check_size(pixels[0], pixels[1])?;
    let cols = (count as f32).sqrt().ceil() as usize;
    let rows = count.div_ceil(cols);
    let [w, h] = size.map(|n| n as f32);
    let gap = gap as f32;
    let cw = (w - gap) / cols as f32;
    let ch = (h - gap) / rows as f32;
    ensure!(cw > gap && ch > gap, "间距过大，请减小间距");
    let scale = ((cw - gap) / pixels[0] as f32).min((ch - gap) / pixels[1] as f32);
    Ok((
        [
            gap / 2. + cw * (0.5 + (i % cols) as f32) - w / 2.,
            gap / 2. + ch * (0.5 + (i / cols) as f32) - h / 2.,
        ],
        scale,
    ))
}

pub fn compose(size: [u32; 2], background: [u8; 4], tiles: &[Tile]) -> Result<Picture> {
    let [w, h] = size;
    check_size(w, h)?;
    ensure!(!tiles.is_empty(), "请先添加拼图图片");
    let mut target = RgbaImage::from_pixel(w, h, Rgba(background));
    let mut placed = false;
    for tile in tiles {
        ensure!(
            tile.scale.is_finite()
                && tile.scale > 0.
                && tile.offset.iter().all(|n| n.is_finite() && n.abs() < 1e7),
            "图层位置或缩放无效"
        );
        let source = read_pixels(&tile.path)?;
        let rect = Rect::centered(
            [
                w as f32 / 2. + tile.offset[0],
                h as f32 / 2. + tile.offset[1],
            ],
            [source.width(), source.height()],
            tile.scale,
        );
        let [x, y] = rect.origin.map(|n| n.round() as i64);
        let [tw, th] = rect.size.map(|n| (n.round() as u32).max(1));
        check_size(tw, th)?;
        if x >= i64::from(w)
            || y >= i64::from(h)
            || x + i64::from(tw) <= 0
            || y + i64::from(th) <= 0
        {
            continue;
        }
        let resized = if source.dimensions() == (tw, th) {
            source
        } else {
            imageops::resize(&source, tw, th, imageops::FilterType::Lanczos3)
        };
        imageops::overlay(&mut target, &resized, x, y);
        placed = true;
    }
    ensure!(placed, "图片均在画布外，请重新排版");
    Picture::from_pixels(target)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn zoom_pan_and_offset_round_trip_in_source_space() {
        for zoom in [0.25, 0.5, 1., 2., 4.] {
            let t = Transform::new([600., 400.], [17., -12.], zoom);
            let center = t.screen([35., -6.]);
            let rect = Rect::centered(center, [800, 225], zoom * 1.5);
            let p = rect
                .source(t.screen([35. + 150., -6. + 75.]), [800, 225])
                .unwrap();
            assert_eq!(p, [500., 162.5]);
        }
    }
}
