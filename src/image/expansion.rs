use super::*;

pub const RATIOS: [[u32; 2]; 7] = [[16, 9], [3, 2], [4, 3], [1, 1], [3, 4], [2, 3], [9, 16]];

#[derive(Clone, Copy, Default, Serialize, Deserialize, PartialEq, Debug)]
pub enum Axis {
    #[default]
    Auto,
    Horizontal,
    Vertical,
    All,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct Expansion {
    pub ratio: [u32; 2],
    #[serde(default)]
    pub axis: Axis,
}
impl Default for Expansion {
    fn default() -> Self {
        Self {
            ratio: RATIOS[0],
            axis: Axis::Auto,
        }
    }
}
impl Expansion {
    pub fn direction(self, w: u32, h: u32) -> Axis {
        if self.axis == Axis::All {
            return Axis::All;
        }
        let target = self.ratio[0] as f64 / self.ratio[1].max(1) as f64;
        let current = w as f64 / h.max(1) as f64;
        if (current - target).abs() <= 0.002 {
            Axis::Auto
        } else if current < target {
            Axis::Horizontal
        } else {
            Axis::Vertical
        }
    }
    pub fn frame(self, w: u32, h: u32) -> [u32; 4] {
        if check_size(w, h).is_err() || !RATIOS.contains(&self.ratio) {
            return [0; 4];
        }
        let axis = self.direction(w, h);
        let ratio = self.ratio[0] as f64 / self.ratio[1] as f64;
        let (width, height) = match axis {
            Axis::Horizontal => (h as f64 * ratio, h as f64),
            Axis::Vertical => (w as f64, w as f64 / ratio),
            Axis::All => {
                let height = (h as f64).max(w as f64 / ratio) * 1.2;
                (height * ratio, height)
            }
            Axis::Auto => (w as f64, h as f64),
        };
        let align = |value: f64| (value.round() as u32).div_ceil(16) * 16;
        self.offsets(axis, align(width).max(w), align(height).max(h), w, h)
    }
    fn offsets(self, axis: Axis, width: u32, height: u32, w: u32, h: u32) -> [u32; 4] {
        let x = if matches!(axis, Axis::Horizontal | Axis::All) {
            (width - w).div_ceil(2)
        } else {
            0
        };
        let y = if matches!(axis, Axis::Vertical | Axis::All) {
            (height - h).div_ceil(2)
        } else {
            0
        };
        [width, height, x, y]
    }
    pub fn request(self, w: u32, h: u32) -> Result<([u32; 4], [u32; 2])> {
        check_size(w, h)?;
        ensure!(RATIOS.contains(&self.ratio), "扩图比例无效");
        let axis = self.direction(w, h);
        ensure!(
            axis != Axis::Auto,
            "比例与原图相同，请选择四向扩图或其他比例"
        );
        ensure!(
            self.axis == Axis::Auto || self.axis == axis,
            "比例与扩展方向不符"
        );
        let [width, height, x, y] = self.frame(w, h);
        if width.max(height) <= 3840 {
            return Ok(([width, height, x, y], [w, h]));
        }
        let ratio = self.ratio[0] as f64 / self.ratio[1] as f64;
        let align = |v: f64| (v / 16.).round() as u32 * 16;
        let (tw, th) = if width >= height {
            (3840, align(3840. / ratio))
        } else {
            (align(3840. * ratio), 3840)
        };
        let k = (tw as f64 / width as f64).min(th as f64 / height as f64);
        let [sw, sh] = [w, h].map(|n| ((n as f64 * k).round() as u32).max(1));
        Ok((self.offsets(axis, tw, th, sw, sh), [sw, sh]))
    }
    pub fn prepare(self, bytes: &[u8]) -> Result<(Vec<u8>, Vec<u8>)> {
        let mut source = decode(bytes)?;
        let ([w, h, left, top], [sw, sh]) = self.request(source.width(), source.height())?;
        check_size(w, h)?;
        if source.dimensions() != (sw, sh) {
            source = imageops::resize(&source, sw, sh, imageops::FilterType::Lanczos3);
        }
        let mut padded = RgbaImage::new(w, h);
        imageops::replace(&mut padded, &source, left.into(), top.into());
        let mut mask = RgbaImage::new(w, h);
        let preserve = RgbaImage::from_pixel(sw, sh, Rgba([255; 4]));
        imageops::replace(&mut mask, &preserve, left.into(), top.into());
        Ok((png(&padded)?, png(&mask)?))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_presets_align_to_sixteen_without_cropping() {
        assert_eq!(
            RATIOS,
            [[16, 9], [3, 2], [4, 3], [1, 1], [3, 4], [2, 3], [9, 16]]
        );
        for (ratio, expected) in RATIOS.into_iter().zip([
            [1712, 960, 376, 0],
            [1440, 960, 240, 0],
            [1280, 960, 160, 0],
            [960, 960, 0, 0],
            [960, 1280, 0, 160],
            [960, 1440, 0, 240],
            [960, 1712, 0, 376],
        ]) {
            assert_eq!(
                Expansion {
                    ratio,
                    ..Default::default()
                }
                .frame(960, 960),
                expected
            )
        }
    }
    #[test]
    fn four_way_extends_even_same_aspect() {
        let mut e = Expansion {
            ratio: [1, 1],
            axis: Axis::Auto,
        };
        assert!(e.request(100, 100).is_err());
        e.axis = Axis::All;
        assert_eq!(e.frame(100, 100), [128, 128, 14, 14]);
    }
    #[test]
    fn large_request_scales_source_and_padding_together() {
        let e = Expansion::default();
        assert_eq!(
            e.request(3000, 3000).unwrap(),
            ([3840, 2160, 843, 0], [2154, 2154])
        );
    }
    #[test]
    fn invalid_dimensions_cannot_overflow() {
        for w in [0, u32::MAX] {
            assert!(Expansion::default().request(w, 100).is_err());
        }
    }
}
