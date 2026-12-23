//! Small original stills. Static handles let GPUI share asynchronous decodes
//! between previews and keep the image cache cold until the first hover.
use gpui_kit::{Image, ImageFormat};
use std::sync::{Arc, OnceLock};

macro_rules! layers {
    ($($name:ident),+ $(,)?) => {
        $(pub fn $name() -> Arc<Image> {
            static IMAGE: OnceLock<Arc<Image>> = OnceLock::new();
            IMAGE.get_or_init(|| Arc::new(Image::from_bytes(
                ImageFormat::Png,
                include_bytes!(concat!("../../assets/demos/",stringify!($name),".png")).to_vec(),
            ))).clone()
        })+

        #[cfg(test)]
        #[test]
        fn layers_are_cached_small_decodable_stills() {
            let mut total = 0;
            $(
                let layer = $name();
                assert!(Arc::ptr_eq(&layer, &$name()));
                let decoded = ::image::load_from_memory(layer.bytes()).unwrap();
                assert!(decoded.width() <= 432 && decoded.height() <= 216);
                total += layer.bytes().len();
            )+
            assert!(total < 192 * 1024);
        }
    };
}

layers!(
    cat, soft, beach, umbrella, night, phones, road, desk, mug, cactus, shop, tram, cracks, sun,
    moon, sketch, rocket, daisy, poppy, sunflower, camera, outline,
);
