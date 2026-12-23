use image::{Rgba, RgbaImage};
use shadewisp::image::*;
fn tile(
    root: &std::path::Path,
    color: [u8; 4],
    size: [u32; 2],
    offset: [f32; 2],
    scale: f32,
) -> Tile {
    let path = root.join(format!("tile-{}.png", color[0]));
    RgbaImage::from_pixel(size[0], size[1], Rgba(color))
        .save(&path)
        .unwrap();
    Tile {
        path,
        offset,
        scale,
    }
}
#[test]
fn collage_order_scale_and_negative_clipping() {
    let d = tempfile::tempdir().unwrap();
    let a = tile(d.path(), [255, 0, 0, 255], [3, 2], [-3., 0.], 2.);
    let b = tile(d.path(), [0, 100, 0, 255], [4, 2], [0., 0.], 1.);
    let out = compose([8, 4], [255; 4], &[a, b]).unwrap();
    let pixels = decode(&out.bytes).unwrap();
    assert_eq!(pixels.get_pixel(0, 0).0, [255, 0, 0, 255]);
    assert_eq!(pixels.get_pixel(3, 1).0, [0, 100, 0, 255]);
    assert_eq!(pixels.get_pixel(6, 2).0, [255; 4]);
}
#[test]
fn single_collage_preserves_alpha() {
    let d = tempfile::tempdir().unwrap();
    let a = tile(d.path(), [18, 20, 32, 128], [1, 1], [0., 0.], 1.);
    let out = compose([3, 3], [0; 4], &[a]).unwrap();
    assert_eq!(decode(&out.bytes).unwrap().get_pixel(1, 1)[3], 128);
}
#[test]
fn collage_rejects_empty_zero_nonfinite_and_outside() {
    let d = tempfile::tempdir().unwrap();
    let mut a = tile(d.path(), [255; 4], [5, 6], [100., 0.], 1.);
    assert!(compose([2, 4], [0; 4], &[]).is_err());
    for scale in [1., 0., f32::NAN, 1e20] {
        a.scale = scale;
        assert!(compose([5, 6], [0; 4], &[a.clone()]).is_err());
    }
    assert!(compose([0, 5], [0; 4], &[a]).is_err());
}
#[test]
fn grid_centres_and_spacing_match_geometry() {
    assert_eq!(
        grid_cell([206, 104], 2, 2, 0, [100, 100]).unwrap(),
        ([-51., 0.], 1.)
    );
    assert_eq!(
        grid_cell([206, 104], 2, 2, 1, [200, 100]).unwrap(),
        ([51., 0.], 0.5)
    );
    assert!(grid_cell([10, 10], 100, 1, 0, [10, 10]).is_err());
}
#[test]
fn each_resize_handle_keeps_opposite_corner_fixed() {
    let rect = Rect::centered([0., 0.], [100, 50], 1.);
    for (i, p) in rect.corners().into_iter().enumerate() {
        let (offset, k) = rect.resize(i, p.map(|v| v * 3.), [100, 50]).unwrap();
        assert_eq!(k, 2.);
        let corner = (i + 2) % 4;
        assert_eq!(
            Rect::centered(offset, [100, 50], k).corners()[corner],
            rect.corners()[corner]
        );
    }
}
#[test]
fn screen_bounds_guard_layer_edges() {
    let r = Rect::centered([2., 1.], [4, 2], 1.);
    assert!(r.source([4., 0.], [4, 2]).is_none());
    assert!(r.source([0., 1.], [0, 2]).is_none());
    assert_eq!(r.source([0., 0.], [4, 2]), Some([0., 0.]));
}
#[test]
fn oriented_jpeg_is_upright_before_masking() {
    let source = image::RgbImage::from_pixel(7, 3, image::Rgb([254, 0, 0]));
    let mut jpeg = vec![];
    image::codecs::jpeg::JpegEncoder::new(&mut jpeg)
        .encode_image(&source)
        .unwrap();
    // APP1 EXIF with little-endian Orientation=6 (90 degrees clockwise).
    let app1=b"\xff\xe1\x00\x22Exif\0\0II\x2a\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0\x06\0\0\0\0\0\0\0";
    jpeg.splice(2..2, app1.iter().copied());
    let photo = Picture::parse(&jpeg).unwrap();
    assert_eq!((photo.width, photo.height), (3, 7));
    let mut s = Selection::default();
    s.begin([1.5, 5.5], 0.75);
    let mask = decode(&paint_mask(photo.width, photo.height, &s.strokes).unwrap()).unwrap();
    assert_eq!(
        mask.dimensions(),
        decode(&photo.bytes).unwrap().dimensions()
    );
    assert_eq!(mask.get_pixel(1, 5)[3], 0);
    assert_eq!(mask.get_pixel(1, 4)[3], 255);
}
#[test]
fn rotated_exports_and_jpeg_matte() {
    let d = tempfile::tempdir().unwrap();
    let a = tile(d.path(), [250, 0, 0, 0], [8, 12], [0.; 2], 1.);
    for ext in ["png", "webp", "JPG", "jpeg"] {
        let path = d.path().join(format!("export.{ext}"));
        export(&a.path, &path, 1).unwrap();
        let p = read_pixels(&path).unwrap();
        assert_eq!(p.dimensions(), (12, 8));
        if ext == "png" || ext == "webp" {
            assert_eq!(p.get_pixel(0, 0)[3], 0)
        } else {
            assert!(p.get_pixel(0, 0).0.iter().all(|&v| v >= 254))
        }
    }
    assert!(export(&a.path, &d.path().join("bad.tif"), 0).is_err());
}

#[test]
fn clear_recovers_a_mask_whose_saved_dimensions_are_wrong() {
    let mut s = Selection::default();
    s.wand(&RgbaImage::new(5, 3), [4, 1], 0, false).unwrap();
    assert!(coverage(3, 5, &s.strokes).is_err());
    s.clear();
    s.begin([1.5, 2.5], 0.75);
    assert_eq!(coverage(3, 5, &s.strokes).unwrap().iter().sum::<u8>(), 1);
}
