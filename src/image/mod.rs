use ::image::{ImageFormat, ImageReader, Rgba, RgbaImage, imageops};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{io::Cursor, path::Path};

pub const MAX_BYTES: usize = 40 * 1024 * 1024;
const MAX_PIXELS: u64 = 24_000_000;

fn check_size(w: u32, h: u32) -> Result<()> {
    ensure!(
        w > 0 && h > 0 && w <= 8192 && h <= 8192 && u64::from(w) * u64::from(h) <= MAX_PIXELS,
        "图像过大或无效，最长边 8192 px，最多 2400 万像素"
    );
    Ok(())
}

pub fn decode(bytes: &[u8]) -> Result<RgbaImage> {
    ensure!(bytes.len() <= MAX_BYTES, "单张图片不能超过 40 MiB");
    let reader = ImageReader::new(Cursor::new(bytes)).with_guessed_format()?;
    let format = reader.format().context("无法识别图片格式")?;
    ensure!(
        matches!(
            format,
            ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::WebP
        ),
        "请使用 PNG、JPEG 或 WebP"
    );
    let (w, h) = reader.into_dimensions().context("图片尺寸无效")?;
    check_size(w, h)?;
    let mut img = ImageReader::with_format(Cursor::new(bytes), format)
        .decode()
        .context("图片内容无效")?;
    if format == ImageFormat::Jpeg {
        use ::image::ImageDecoder;
        let mut decoder = ImageReader::with_format(Cursor::new(bytes), format).into_decoder()?;
        if let Ok(orientation) = decoder.orientation() {
            img.apply_orientation(orientation);
        }
    }
    Ok(img.into_rgba8())
}

pub(crate) fn png(img: &RgbaImage) -> Result<Vec<u8>> {
    use ::image::ImageEncoder;
    let mut out = Vec::new();
    ::image::codecs::png::PngEncoder::new(&mut out).write_image(
        img.as_raw(),
        img.width(),
        img.height(),
        ::image::ExtendedColorType::Rgba8,
    )?;
    ensure!(out.len() <= MAX_BYTES, "转换后的 PNG 超过 40 MiB");
    Ok(out)
}

pub struct Picture {
    pub bytes: Vec<u8>,
    pub thumbnail: Option<Vec<u8>>,
    pub width: u32,
    pub height: u32,
}

impl Picture {
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        Self::from_pixels(decode(bytes)?)
    }
    pub fn icon(bytes: &[u8]) -> Result<Self> {
        let source = decode(bytes)?;
        let square = ::image::DynamicImage::ImageRgba8(source).resize_to_fill(
            512,
            512,
            imageops::FilterType::Lanczos3,
        );
        Self::from_pixels(square.into_rgba8())
    }
    pub fn from_pixels(rgba: RgbaImage) -> Result<Self> {
        check_size(rgba.width(), rgba.height())?;
        let side = rgba.width().max(rgba.height());
        let thumbnail = if side > 384 {
            let w = (rgba.width() * 384 / side).max(1);
            let h = (rgba.height() * 384 / side).max(1);
            Some(png(&imageops::thumbnail(&rgba, w, h))?)
        } else {
            None
        };
        Ok(Self {
            bytes: png(&rgba)?,
            thumbnail,
            width: rgba.width(),
            height: rgba.height(),
        })
    }

    pub fn read(path: &Path) -> Result<Self> {
        Self::from_pixels(read_pixels(path)?)
    }
}

mod selection;
pub use selection::*;
mod expansion;
pub use expansion::*;

mod layout;
pub use layout::*;

pub fn read_pixels(path: &Path) -> Result<RgbaImage> {
    let meta = path.metadata().context("无法访问图片")?;
    ensure!(
        meta.is_file() && meta.len() <= MAX_BYTES as u64,
        "请选择 40 MiB 以内的图片文件"
    );
    decode(&std::fs::read(path).context("无法访问图片")?)
}

pub fn rotate(source: RgbaImage, turns: u8) -> RgbaImage {
    match turns % 4 {
        1 => imageops::rotate90(&source),
        2 => imageops::rotate180(&source),
        3 => imageops::rotate270(&source),
        _ => source,
    }
}

pub fn export(source: &Path, dest: &Path, turns: u8) -> Result<()> {
    use ::image::{DynamicImage, codecs::jpeg::JpegEncoder};
    let ext = dest
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let pixels = rotate(read_pixels(source)?, turns);
    let mut bytes = Cursor::new(vec![]);
    match ext.as_str() {
        "jpg" | "jpeg" => {
            let mut white = RgbaImage::from_pixel(pixels.width(), pixels.height(), Rgba([255; 4]));
            imageops::overlay(&mut white, &pixels, 0, 0);
            let rgb = DynamicImage::ImageRgba8(white).into_rgb8();
            JpegEncoder::new_with_quality(&mut bytes, 94).encode_image(&rgb)?;
        }
        "png" => pixels.write_to(&mut bytes, ImageFormat::Png)?,
        "webp" => pixels.write_to(&mut bytes, ImageFormat::WebP)?,
        _ => anyhow::bail!("请使用 .png、.jpg、.jpeg 或 .webp 后缀"),
    }
    let parent = dest.parent().context("导出目录无效")?;
    let mut out = tempfile::NamedTempFile::new_in(parent).context("无法保存图片")?;
    use std::io::Write;
    out.write_all(bytes.get_ref()).context("无法保存图片")?;
    out.persist(dest)
        .map_err(|_| anyhow::anyhow!("无法保存图片"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn eraser_restores_opaque_mask() {
        let mut s = Selection::default();
        s.begin([5., 5.], 4.);
        s.erase([5., 5.], 1.);
        let mask = decode(&paint_mask(10, 10, &s.strokes).unwrap()).unwrap();
        assert_eq!(mask.get_pixel(5, 5)[3], 255);
        assert_eq!(mask.get_pixel(7, 5)[3], 0);
    }
    #[test]
    fn strokes_are_contiguous_and_transparent_only_inside() {
        let mut selection = Selection::default();
        selection.begin([3., 4.], 2.);
        selection.extend([17., 4.]);
        selection.undo();
        assert!(selection.strokes.is_empty());
        selection.redo();
        let mask = decode(&paint_mask(20, 10, &selection.strokes).unwrap()).unwrap();
        assert_eq!(mask.get_pixel(10, 4)[3], 0);
        assert_eq!(mask.get_pixel(10, 9)[3], 255);
        selection.undo();
        selection.begin([0., 0.], 2.);
        assert!(selection.redo.is_empty());
    }
    #[test]
    fn expansion_preserves_source_and_masks_gutters() {
        let photo = png(&RgbaImage::from_pixel(30, 30, Rgba([100; 4]))).unwrap();
        let expansion = Expansion::default();
        let [w, h, x, y] = expansion.frame(30, 30);
        let (img, mask) = expansion.prepare(&photo).unwrap();
        assert_eq!([w, h, x, y], [64, 32, 17, 0]);
        assert_eq!(decode(&img).unwrap().get_pixel(x, y)[3], 100);
        let mask = decode(&mask).unwrap();
        assert_eq!(mask.get_pixel(x, y)[3], 255);
        assert_eq!(mask.get_pixel(0, 0)[3], 0);
    }

    #[test]
    fn icon_and_thumbnail_are_local_png_images() {
        let icon = Picture::icon(include_bytes!("../../assets/style2.png")).unwrap();
        assert_eq!(decode(&icon.bytes).unwrap().dimensions(), (512, 512));
        assert_eq!(
            decode(&icon.thumbnail.unwrap()).unwrap().dimensions(),
            (384, 384)
        );
        assert!(Picture::parse(b"invalid").is_err());
    }
}
