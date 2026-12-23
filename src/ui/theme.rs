//! Dark work surfaces and shared controls. Keep colour on small, meaningful accents.
use gpui_kit::{
    component::{Theme, ThemeMode},
    *,
};

pub const BG: u32 = 0x101116;
pub const PANEL: u32 = 0x191a21;
pub const STRIP: u32 = 0x17181f;
pub const BAR: u32 = 0x15161c;
pub const SURFACE: u32 = 0x22232d;
pub const HOVER: u32 = 0x2b2c39;
pub const LINE: u32 = 0x30313d;
pub const GRID: u32 = 0x292b35;
pub const TEXT: u32 = 0xf1f0fa;
pub const MUTED: u32 = 0xa9abbe;
pub const ACCENT: u32 = 0x8ccaf6;
pub const TINT: u32 = 0x203547;
pub const BORDER: u32 = 0x4b88ad;
pub const JADE: u32 = 0x6bd6b4;
pub const CINNABAR: u32 = 0xbc4739;
const PRIMARY_HOVER: u32 = 0xc74d3e;
const PRIMARY_PRESSED: u32 = 0xa33b30;
pub const WHITE: u32 = 0xffffff;
pub const WARNING: u32 = 0xffb49f;
pub const BLUSH: u32 = 0x39272c;
pub const MASK: [u8; 4] = [165, 116, 255, 150];

pub fn install(cx: &mut App) {
    Theme::change(ThemeMode::Dark, None, cx);
    Theme::update(cx, |t| {
        // Linux keeps the desktop font and its installed CJK fallback.
        if cfg!(target_os = "windows") {
            t.font_family = "Microsoft YaHei UI".into();
        } else if cfg!(target_os = "macos") {
            t.font_family = "PingFang SC".into();
        }
        t.primary = rgb(CINNABAR).into();
        t.primary_hover = rgb(PRIMARY_HOVER).into();
        t.primary_active = rgb(PRIMARY_PRESSED).into();
        t.primary_foreground = rgb(WHITE).into();
        t.button_primary = t.primary;
        t.button_primary_foreground = t.primary_foreground;
        t.button_primary_hover = t.primary_hover;
        t.button_primary_active = t.primary_active;
        t.background = rgb(PANEL).into();
        t.foreground = rgb(TEXT).into();
        t.border = rgb(LINE).into();
        t.input = rgb(0x3e4151).into();
        t.muted = rgb(SURFACE).into();
        t.muted_foreground = rgb(MUTED).into();
        t.popover = rgb(PANEL).into();
        t.popover_foreground = t.foreground;
        t.accent = rgb(HOVER).into();
        t.accent_foreground = rgb(ACCENT).into();
        t.button = rgb(SURFACE).into();
        t.button_foreground = t.foreground;
        t.button_hover = t.accent;
        t.button_active = rgb(TINT).into();
        t.secondary = t.muted;
        t.secondary_foreground = t.foreground;
        t.slider_bar = rgb(JADE).into();
        t.slider_thumb = rgb(ACCENT).into();
        t.ring = rgb(BORDER).into();
        t.radius = px(8.);
    });
}

#[cfg(test)]
mod tests {
    use super::{
        ACCENT, BAR, BG, BLUSH, CINNABAR, HOVER, JADE, MUTED, PANEL, PRIMARY_HOVER,
        PRIMARY_PRESSED, STRIP, SURFACE, TEXT, TINT, WARNING, WHITE,
    };

    fn luminance(rgb: u32) -> f64 {
        let [_, red, green, blue] = rgb.to_be_bytes();
        let linear = |v: u8| {
            let c = f64::from(v) / 255.;
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * linear(red) + 0.7152 * linear(green) + 0.0722 * linear(blue)
    }

    fn assert_contrast(fg: u32, bg: u32) {
        let ratio = (luminance(fg) + 0.05) / (luminance(bg) + 0.05);
        assert!(ratio >= 4.5, "{fg:x} on {bg:x} = {ratio}");
    }

    #[test]
    fn text_and_button_contrast() {
        for fg in [TEXT, MUTED, ACCENT, JADE, WARNING] {
            for bg in [PANEL, BG, STRIP, BAR, SURFACE, TINT, HOVER, BLUSH] {
                assert_contrast(fg, bg);
            }
        }
        for bg in [CINNABAR, PRIMARY_HOVER, PRIMARY_PRESSED] {
            assert_contrast(WHITE, bg);
        }
    }
}
