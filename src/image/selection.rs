use super::*;
use std::collections::VecDeque;

#[derive(Clone, Default, Serialize, Deserialize)]
enum Mark {
    #[default]
    Brush,
    Erase,
    Clear,
    Invert,
    Region {
        size: [u32; 2],
        subtract: bool,
        runs: Vec<[u32; 2]>,
    },
}

#[derive(Clone, Serialize, Deserialize, Default)]
pub struct Stroke {
    pub radius: f32,
    pub points: Vec<[f32; 2]>,
    #[serde(default)]
    mark: Mark,
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Selection {
    pub strokes: Vec<Stroke>,
    #[serde(skip)]
    pub revision: uuid::Uuid,
    #[serde(skip)]
    pub redo: Vec<Stroke>,
}

impl Selection {
    pub fn push(&mut self, stroke: Stroke) {
        self.revision = uuid::Uuid::new_v4();
        self.redo.clear();
        self.strokes.push(stroke);
    }
    pub fn begin(&mut self, pos: [f32; 2], radius: f32) {
        self.push(Stroke {
            radius,
            points: vec![pos],
            mark: Mark::Brush,
        });
    }
    pub fn erase(&mut self, pos: [f32; 2], radius: f32) {
        self.push(Stroke {
            radius,
            points: vec![pos],
            mark: Mark::Erase,
        });
    }
    pub fn extend(&mut self, pos: [f32; 2]) {
        if let Some(s) = self.strokes.last_mut()
            && matches!(s.mark, Mark::Brush | Mark::Erase)
        {
            s.points.push(pos)
        }
    }
    pub fn undo(&mut self) {
        self.revision = uuid::Uuid::new_v4();
        if let Some(line) = self.strokes.pop() {
            self.redo.push(line)
        }
    }
    pub fn redo(&mut self) {
        self.revision = uuid::Uuid::new_v4();
        if let Some(line) = self.redo.pop() {
            self.strokes.push(line)
        }
    }
    pub fn clear(&mut self) {
        self.push(Stroke {
            mark: Mark::Clear,
            ..Default::default()
        });
    }
    pub fn invert(&mut self) {
        self.push(Stroke {
            mark: Mark::Invert,
            ..Default::default()
        });
    }
    pub fn wand(
        &mut self,
        img: &RgbaImage,
        point: [u32; 2],
        tolerance: u8,
        subtract: bool,
    ) -> Result<()> {
        let [x, y] = point;
        ensure!(x < img.width() && y < img.height(), "请在图片内选择");
        self.flood(img, vec![point], *img.get_pixel(x, y), tolerance, subtract)
    }
    pub fn background(&mut self, img: &RgbaImage, tolerance: u8, subtract: bool) -> Result<()> {
        use std::collections::BTreeMap;
        let (w, h) = img.dimensions();
        check_size(w, h)?;
        let edge: Vec<_> = (0..w)
            .flat_map(|x| [[x, 0], [x, h - 1]])
            .chain((0..h).flat_map(|y| [[0, y], [w - 1, y]]))
            .collect();
        // A dominant quantised border colour avoids starting the fill on a subject touching one edge.
        let mut buckets = BTreeMap::new();
        for &[x, y] in &edge {
            let c = *img.get_pixel(x, y);
            let entry = buckets.entry(c.0.map(|v| v / 16)).or_insert((0u32, c));
            entry.0 += 1;
        }
        let (_, color) = buckets
            .into_values()
            .max_by_key(|v| v.0)
            .context("无法识别边缘")?;
        self.flood(img, edge, color, tolerance, subtract)
    }
    fn flood(
        &mut self,
        img: &RgbaImage,
        seeds: Vec<[u32; 2]>,
        color: Rgba<u8>,
        tolerance: u8,
        subtract: bool,
    ) -> Result<()> {
        let (w, h) = img.dimensions();
        check_size(w, h)?;
        let mut seen = vec![0u8; (w * h) as usize];
        let mut queue = VecDeque::new();
        let mut visit = |x: u32, y: u32, q: &mut VecDeque<[u32; 2]>| {
            let p = &mut seen[(y * w + x) as usize];
            if *p != 0 {
                return;
            }
            let candidate = img.get_pixel(x, y);
            if candidate
                .0
                .iter()
                .zip(color.0)
                .all(|(&a, b)| a.abs_diff(b) <= tolerance)
            {
                *p = 1;
                q.push_back([x, y]);
            } else {
                *p = 2;
            }
        };
        for [x, y] in seeds {
            visit(x, y, &mut queue)
        }
        while let Some([x, y]) = queue.pop_front() {
            if x > 0 {
                visit(x - 1, y, &mut queue)
            }
            if y > 0 {
                visit(x, y - 1, &mut queue)
            }
            if x + 1 < w {
                visit(x + 1, y, &mut queue)
            }
            if y + 1 < h {
                visit(x, y + 1, &mut queue)
            }
        }
        let mut runs = vec![];
        let mut i = 0;
        while i < seen.len() {
            if seen[i] != 1 {
                i += 1;
                continue;
            }
            let start = i;
            while i < seen.len() && seen[i] == 1 {
                i += 1
            }
            ensure!(runs.len() < 1_000_000, "选区过于复杂，请调整容差");
            runs.push([start as u32, i as u32]);
        }
        self.push(Stroke {
            mark: Mark::Region {
                size: [w, h],
                subtract,
                runs,
            },
            ..Default::default()
        });
        Ok(())
    }
}

impl Stroke {
    pub fn sample(&self, mut f: impl FnMut(f32, f32)) {
        if let Some(&[x, y]) = self.points.first() {
            f(x, y)
        }
        for segment in self.points.windows(2) {
            let [x, y] = segment[0];
            let dx = segment[1][0] - x;
            let dy = segment[1][1] - y;
            let steps = (dx.hypot(dy) / (self.radius * 0.45).max(0.5))
                .ceil()
                .min(24000.) as usize;
            for i in 1..=steps {
                let t = i as f32 / steps as f32;
                f(x + dx * t, y + dy * t);
            }
        }
    }
}

/// A single source-resolution coverage map drives both the overlay and edit PNG.
pub fn coverage(w: u32, h: u32, strokes: &[Stroke]) -> Result<Vec<u8>> {
    check_size(w, h)?;
    let mut pixels = vec![0u8; (w * h) as usize];
    // Earlier operations can be invalid after repairing a workspace, but must remain undoable.
    let start = strokes
        .iter()
        .rposition(|s| matches!(s.mark, Mark::Clear))
        .map_or(0, |i| i + 1);
    for stroke in &strokes[start..] {
        match &stroke.mark {
            Mark::Invert => pixels.iter_mut().for_each(|p| *p ^= 1),
            Mark::Clear => pixels.fill(0),
            Mark::Region {
                size,
                subtract,
                runs,
            } => {
                ensure!(*size == [w, h], "选区与源图尺寸不匹配");
                for &[a, b] in runs {
                    pixels
                        .get_mut(a as usize..b as usize)
                        .context("选区越界")?
                        .fill(u8::from(!subtract));
                }
            }
            Mark::Brush | Mark::Erase => {
                let r = stroke.radius;
                ensure!(
                    r > 0.
                        && r <= 8192.
                        && stroke
                            .points
                            .iter()
                            .flatten()
                            .all(|n| n.is_finite() && n.abs() <= 16384.),
                    "笔刷数据无效"
                );
                let value = u8::from(matches!(stroke.mark, Mark::Brush));
                stroke.sample(|x, y| {
                    for j in (y - r).max(0.) as u32..((y + r).ceil() as u32).min(h) {
                        let sq = r * r - (j as f32 + 0.5 - y).powi(2);
                        if sq < 0. {
                            continue;
                        }
                        let span = sq.sqrt();
                        let start = ((x - span - 0.5).ceil() as u32).min(w);
                        let end = ((x + span + 0.5).floor() as u32).min(w);
                        if end > start {
                            pixels[(j * w + start) as usize..(j * w + end) as usize].fill(value)
                        }
                    }
                })
            }
        }
    }
    Ok(pixels)
}

pub fn paint_mask(w: u32, h: u32, strokes: &[Stroke]) -> Result<Vec<u8>> {
    let pixels = coverage(w, h, strokes)?;
    ensure!(pixels.contains(&1), "选区为空，请先标记要处理的区域");
    let mut mask = RgbaImage::new(w, h);
    for (p, selected) in mask.pixels_mut().zip(pixels) {
        if selected == 0 {
            *p = Rgba([255; 4]);
        }
    }
    png(&mask)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wand_only_selects_connected_similar_pixels() {
        let img = RgbaImage::from_fn(5, 1, |x, _| Rgba([[10, 15, 90, 10, 10][x as usize]; 4]));
        let mut s = Selection::default();
        s.wand(&img, [0, 0], 5, false).unwrap();
        assert_eq!(coverage(5, 1, &s.strokes).unwrap(), [1, 1, 0, 0, 0]);
        s.wand(&img, [4, 0], 0, false).unwrap();
        s.wand(&img, [0, 0], 0, true).unwrap();
        assert_eq!(coverage(5, 1, &s.strokes).unwrap(), [0, 1, 0, 1, 1]);
    }
    #[test]
    fn edge_fill_excludes_enclosed_island() {
        let img = RgbaImage::from_fn(5, 5, |x, y| {
            if x == 0 || y == 0 || x == 4 || y == 4 || (x == 2 && y == 2) {
                Rgba([255; 4])
            } else {
                Rgba([0; 4])
            }
        });
        let mut s = Selection::default();
        s.background(&img, 1, false).unwrap();
        let c = coverage(5, 5, &s.strokes).unwrap();
        assert_eq!(c.iter().sum::<u8>(), 16);
        assert_eq!(c[12], 0);
        s.invert();
        assert_eq!(coverage(5, 5, &s.strokes).unwrap()[12], 1);
        s.clear();
        assert!(paint_mask(5, 5, &s.strokes).is_err());
        s.undo();
        assert_eq!(coverage(5, 5, &s.strokes).unwrap().iter().sum::<u8>(), 9);
        s.redo();
        assert!(!coverage(5, 5, &s.strokes).unwrap().contains(&1));
    }
    #[test]
    fn reject_empty_mismatch_and_outside_marks() {
        let img = RgbaImage::new(3, 2);
        let mut s = Selection::default();
        assert!(s.wand(&img, [3, 0], 0, false).is_err());
        assert!(s.background(&RgbaImage::new(0, 0), 0, false).is_err());
        assert!(paint_mask(2, 3, &[]).is_err());
        s.wand(&img, [1, 1], 0, false).unwrap();
        assert!(coverage(2, 3, &s.strokes).is_err());
    }
}
