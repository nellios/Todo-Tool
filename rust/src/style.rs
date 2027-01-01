use crate::domain::Card;
use windows::Win32::{
    Foundation::COLORREF,
    Graphics::{Direct2D::Common::D2D1_COLOR_F, Gdi::*},
};

pub const LIGHT: [u32; 4] = [0x2359c9, 0x087866, 0x7143bd, 0xb23c63];
pub const DARK: [u32; 4] = [0x98bcff, 0x69d9b6, 0xceacff, 0xff99b9];
pub const ICONS: [&str; 5] = ["", "", "", "", ""];
pub const FONT: &str = "Segoe UI Variable Text";

#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub surface: u32,
    pub border: u32,
    pub ink: u32,
    pub muted: u32,
    pub line: u32,
    pub field: u32,
    pub sheet: u32,
    pub danger: u32,
    pub tone: u32,
    pub solid: u32,
    pub tint: u32,
    pub contrast: bool,
}
impl Palette {
    pub fn new(card: &Card) -> Self {
        let mut palette = Self::colors(card.dark, card.tone);
        if crate::menu::high_contrast() {
            let system = |index| unsafe { from_colorref(COLORREF(GetSysColor(index))) };
            palette.surface = system(COLOR_WINDOW);
            palette.field = palette.surface;
            palette.sheet = palette.surface;
            palette.ink = system(COLOR_WINDOWTEXT);
            palette.muted = palette.ink;
            palette.line = palette.ink;
            palette.border = palette.ink;
            palette.tone = system(COLOR_HIGHLIGHT);
            palette.solid = palette.tone;
            palette.tint = system(COLOR_BTNFACE);
            palette.danger = palette.ink;
            palette.contrast = true;
        }
        palette
    }
    pub fn colors(dark: bool, tone: u8) -> Self {
        let tone = usize::from(tone.min(3));
        let (surface, ink, muted, sheet, danger, line, field) = if dark {
            (
                0x182337, 0xf0f5ff, 0xb7c7df, 0x202b3c, 0xff989e, 0xdfe8ff, 0x374357,
            )
        } else {
            (
                0xf6faff, 0x162847, 0x50617b, 0xf7faff, 0xb53243, 0x415d82, 0xffffff,
            )
        };
        let accent = if dark { DARK[tone] } else { LIGHT[tone] };
        Self {
            surface,
            border: mix(
                surface,
                0xffffff,
                if dark { 67.0 / 255.0 } else { 208.0 / 255.0 },
            ),
            ink,
            muted,
            sheet,
            danger,
            line: mix(
                surface,
                line,
                if dark { 52.0 / 255.0 } else { 36.0 / 255.0 },
            ),
            field: mix(
                sheet,
                field,
                if dark { 166.0 / 255.0 } else { 189.0 / 255.0 },
            ),
            tone: accent,
            solid: LIGHT[tone],
            tint: mix(surface, accent, 0.13),
            contrast: false,
        }
    }
}
pub fn mix(first: u32, second: u32, ratio: f32) -> u32 {
    [16, 8, 0].into_iter().fold(0, |result, shift| {
        let start = ((first >> shift) & 255) as f32;
        let end = ((second >> shift) & 255) as f32;
        result | (((start + (end - start) * ratio).round() as u32) << shift)
    })
}
pub fn color(value: u32, alpha: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: ((value >> 16) & 255) as f32 / 255.0,
        g: ((value >> 8) & 255) as f32 / 255.0,
        b: (value & 255) as f32 / 255.0,
        a: alpha,
    }
}
pub fn colorref(value: u32) -> COLORREF {
    COLORREF((value >> 16) | (value & 0xff00) | ((value & 255) << 16))
}
fn from_colorref(value: COLORREF) -> u32 {
    (value.0 >> 16) | (value.0 & 0xff00) | ((value.0 & 255) << 16)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    pub width: i32,
    pub height: i32,
    pub list: [i32; 4],
    pub quick: [i32; 4],
    pub panel: i32,
    pub form: [i32; 4],
}
impl Layout {
    pub fn new(width: i32, height: i32) -> Self {
        let panel = 40.max(height - 424);
        Self {
            width,
            height,
            list: [17, 62, width - 34, (height - 62 - 98).max(0)],
            quick: [17, height - 88, width - 34, 44],
            panel,
            form: [16, panel + 49, width - 32, (height - panel - 108).max(0)],
        }
    }
}
pub fn thumb(view: i32, content: i32, offset: i32) -> Option<(i32, i32)> {
    if view <= 0 || content <= view {
        return None;
    }
    let length = (view * view / content).max(24).min(view);
    Some((
        (view - length) * offset.clamp(0, content - view) / (content - view),
        length,
    ))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn geometry_and_palettes() {
        for dpi in [96, 120, 192] {
            let layout = Layout::new(354, 464);
            assert_eq!(layout.quick, [17, 376, 320, 44]);
            assert_eq!(layout.list, [17, 62, 320, 304]);
            assert!(layout.form[1] + layout.form[3] <= 464 - 59);
            assert_eq!(
                crate::docking::pixels(354, dpi),
                (354 * dpi as i32 + 48) / 96
            );
        }
        for dark in [false, true] {
            for tone in 0..4 {
                let palette = Palette::colors(dark, tone);
                assert_eq!(
                    palette.tone,
                    if dark {
                        DARK[tone as usize]
                    } else {
                        LIGHT[tone as usize]
                    }
                );
                assert_ne!(palette.field, palette.ink);
                assert_ne!(palette.ink, palette.muted);
            }
        }
        assert_eq!(thumb(100, 100, 0), None);
        assert_eq!(thumb(100, 10000, 9900), Some((76, 24)));
    }
    #[test]
    fn resized_geometry_stays_inside_each_dpi() {
        for dpi in [96, 120, 192] {
            for (width, height) in [(300, 280), (354, 464), (480, 800)] {
                let layout = Layout::new(width, height);
                for bounds in [layout.list, layout.quick, layout.form] {
                    assert!(bounds[0] >= 0 && bounds[1] >= 0 && bounds[2] > 0 && bounds[3] >= 0);
                    assert!(
                        crate::docking::pixels(bounds[0] + bounds[2], dpi)
                            <= crate::docking::pixels(width, dpi)
                    );
                    assert!(
                        crate::docking::pixels(bounds[1] + bounds[3], dpi)
                            <= crate::docking::pixels(height, dpi)
                    );
                }
                assert_eq!(thumb(100, 100, 0), None);
                assert_eq!(thumb(100, 200, -1), Some((0, 50)));
                assert_eq!(thumb(100, 200, 1000), Some((50, 50)));
            }
        }
    }
}
