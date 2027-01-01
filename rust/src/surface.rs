use crate::{
    domain::Card,
    drawing::{Canvas, Text},
    style::{self, Layout, Palette, ICONS},
};
use windows::Win32::{
    Foundation::*,
    Graphics::Dwm::*,
    UI::{Controls::MARGINS, Input::KeyboardAndMouse::GetFocus, WindowsAndMessaging::*},
};
pub struct Renderer {
    canvas: Canvas,
    pub frames: u32,
    pub backdrop: bool,
}
pub struct Scene {
    pub offset: [f32; 2],
    pub list_offset: i32,
    pub list_overflow: bool,
    pub hovered: bool,
    pub drawer_offset: f32,
}
impl Renderer {
    pub fn new() -> windows::core::Result<Self> {
        Ok(Self {
            canvas: Canvas::new()?,
            frames: 0,
            backdrop: false,
        })
    }
    pub fn release_target(&mut self) {
        self.canvas.target = None;
    }
    pub fn measure(&self, value: &str, width: f32, text: Text) -> windows::core::Result<f32> {
        self.canvas.measure(value, width, text)
    }
    pub fn text_family(&self) -> &'static str {
        self.canvas.text_family
    }
    pub fn appearance(&mut self, hwnd: HWND, card: &Card, effects: bool) {
        let effects = effects && crate::platform::effects_enabled();
        unsafe {
            let dark = i32::from(card.dark);
            let corner = DWMWCP_ROUND;
            let material = if effects {
                DWMSBT_TRANSIENTWINDOW
            } else {
                DWMSBT_NONE
            };
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_USE_IMMERSIVE_DARK_MODE,
                &dark as *const _ as _,
                4,
            );
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                &corner as *const _ as _,
                4,
            );
            self.backdrop = effects
                && DwmSetWindowAttribute(
                    hwnd,
                    DWMWA_SYSTEMBACKDROP_TYPE,
                    &material as *const _ as _,
                    4,
                )
                .is_ok();
            if !self.backdrop {
                let _ = DwmSetWindowAttribute(
                    hwnd,
                    DWMWA_SYSTEMBACKDROP_TYPE,
                    &DWMSBT_NONE as *const _ as _,
                    4,
                );
            }
            let margin = if self.backdrop { -1 } else { 0 };
            let _ = DwmExtendFrameIntoClientArea(
                hwnd,
                &MARGINS {
                    cxLeftWidth: margin,
                    cxRightWidth: margin,
                    cyTopHeight: margin,
                    cyBottomHeight: margin,
                },
            );
            self.canvas.target = None;
        }
    }
    pub fn paint(
        &mut self,
        hwnd: HWND,
        card: &Card,
        drawer: Option<&str>,
        folded: bool,
        error: Option<&str>,
        scene: Scene,
    ) -> windows::core::Result<()> {
        if crate::smoke::take_fault(crate::smoke::Fault::Paint) {
            return Err(windows::core::Error::new(
                windows::core::HRESULT(0x80004005_u32 as i32),
                "injected render failure",
            ));
        }
        let palette = Palette::new(card);
        let Scene {
            offset,
            list_offset,
            list_overflow,
            hovered,
            drawer_offset,
        } = scene;
        let (width, height) = self.canvas.begin(hwnd, palette.surface)?;
        if self.backdrop {
            unsafe {
                self.canvas
                    .target
                    .as_ref()
                    .unwrap()
                    .Clear(Some(&style::color(0, 0.0)));
            }
        }
        let canvas = &self.canvas;
        unsafe {
            canvas.target.as_ref().unwrap().SetTransform(
                &windows::Foundation::Numerics::Matrix3x2 {
                    M11: 1.0,
                    M12: 0.0,
                    M21: 0.0,
                    M22: 1.0,
                    M31: offset[0],
                    M32: offset[1],
                },
            );
        }
        let mut title = Text::new(18.0);
        title.bold = true;
        let mut glyph = Text::new(19.0);
        glyph.glyph = true;
        glyph.center = true;
        if folded {
            let overflow = card.name.starts_with('+');
            let horizontal = width > height;
            let cross = if horizontal {
                height / 2.0
            } else {
                width / 2.0
            };
            let length = if horizontal { width } else { height };
            let radius = 11.5_f32.min(cross - 1.0);
            if card.progress_mode < 2 || overflow {
                let bounds = if horizontal {
                    [0.5, cross - radius, length - 1.0, radius * 2.0]
                } else {
                    [cross - radius, 0.5, radius * 2.0, length - 1.0]
                };
                canvas.gradient(
                    bounds,
                    radius,
                    style::mix(palette.surface, palette.tone, 0.04),
                    style::mix(palette.surface, palette.tone, 0.13),
                )?;
                canvas.round(bounds, radius, palette.line, 1.0, true)?;
            }
            if overflow {
                let mut label = Text::new(12.0);
                label.center = true;
                canvas.text(&card.name, [0.0, 0.0, width, height], palette.ink, label)?;
            } else {
                if card.progress_mode < 2 {
                    let bounds = if horizontal {
                        [2.0, cross - 12.0, 24.0, 24.0]
                    } else {
                        [cross - 12.0, 2.0, 24.0, 24.0]
                    };
                    glyph.size = 15.0;
                    canvas.text(
                        ICONS[card.icon.min(4) as usize],
                        bounds,
                        palette.tone,
                        glyph,
                    )?;
                }
                if card.progress_mode != 1 {
                    let start = if card.progress_mode >= 2 { 4.0 } else { 29.0 };
                    let end = length - 8.0;
                    let thickness = if hovered { 8.0 } else { 6.0 };
                    let track = if horizontal {
                        [
                            start,
                            cross - thickness / 2.0,
                            (end - start).max(0.0),
                            thickness,
                        ]
                    } else {
                        [
                            cross - thickness / 2.0,
                            start,
                            thickness,
                            (end - start).max(0.0),
                        ]
                    };
                    canvas.round(track, 3.0, palette.tint, 1.0, false)?;
                    if card.progress_mode != 3 && !card.items.is_empty() {
                        let ratio = card.items.iter().filter(|entry| entry.done).count() as f32
                            / card.items.len() as f32;
                        let mut fill = track;
                        if horizontal {
                            fill[2] *= ratio
                        } else {
                            fill[1] += fill[3] * (1.0 - ratio);
                            fill[3] *= ratio
                        }
                        canvas.round(
                            fill,
                            3.0,
                            if ratio == 1.0 { 0x249b68 } else { palette.tone },
                            1.0,
                            false,
                        )?;
                    }
                }
                let now = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs() as i64;
                if card.progress_mode % 2 == 0
                    && card
                        .items
                        .iter()
                        .any(|entry| !entry.done && entry.due_seconds.is_some_and(|due| due < now))
                {
                    canvas.ellipse(
                        if horizontal {
                            [5.0, cross + 8.0]
                        } else {
                            [cross + 8.0, 5.0]
                        },
                        3.6,
                        0xeb434f,
                        false,
                    )?;
                }
            }
        } else {
            canvas.round(
                [0.5, 0.5, width - 1.0, height - 1.0],
                9.0,
                palette.surface,
                if self.backdrop {
                    card.alpha as f32 / 100.0
                } else {
                    1.0
                },
                false,
            )?;
            canvas.round(
                [0.5, 0.5, width - 1.0, height - 1.0],
                9.0,
                palette.border,
                1.0,
                true,
            )?;
            canvas.round([17.0, 16.0, 34.0, 34.0], 11.0, palette.tint, 1.0, false)?;
            canvas.text(
                ICONS[card.icon.min(4) as usize],
                [17.0, 16.0, 34.0, 34.0],
                palette.tone,
                glyph,
            )?;
            let remaining = card.items.iter().filter(|entry| !entry.done).count();
            let remaining = remaining.to_string();
            let count_width = canvas.measure_width(&remaining, Text::new(12.0))?.ceil();
            let count_left = width - 115.0 - count_width;
            canvas.text(
                &card.name,
                [61.0, 16.0, (count_left - 69.0).max(1.0), 34.0],
                palette.ink,
                title,
            )?;
            canvas.text(
                &remaining,
                [count_left, 18.0, count_width, 32.0],
                palette.muted,
                Text::new(12.0),
            )?;
            let spec = Layout::new(width as i32, height as i32);
            if card.items.iter().all(|entry| entry.done)
                && (!card.expanded || card.items.is_empty())
            {
                let mut empty = Text::new(13.0);
                empty.center = true;
                canvas.text(
                    if card.items.is_empty() {
                        "还没有待办，写下第一件事"
                    } else {
                        "待办已完成"
                    },
                    [17.0, 100.0, width - 34.0, 80.0],
                    palette.muted,
                    empty,
                )?;
            }
            let quick = spec.quick.map(|value| value as f32);
            canvas.round(quick, 11.0, palette.field, 1.0, false)?;
            let focus = unsafe { GetFocus() };
            let root_focus = unsafe { GetDlgCtrlID(focus) };
            canvas.round(
                quick,
                11.0,
                if root_focus == 100 {
                    palette.tone
                } else {
                    palette.line
                },
                1.0,
                true,
            )?;
            if let Some(drawer) = drawer {
                self.drawer_backdrop(card, spec, list_offset, list_overflow)?;
                canvas.round(
                    [0.0, 0.0, width, height],
                    9.0,
                    0x0a1931,
                    67.0 / 255.0,
                    false,
                )?;
                let top = spec.panel as f32 + drawer_offset;
                canvas.panel(
                    [0.5, top, width - 1.0, height - top - 0.5],
                    17.0,
                    9.0,
                    palette.sheet,
                    false,
                )?;
                canvas.panel(
                    [0.5, top, width - 1.0, height - top - 0.5],
                    17.0,
                    9.0,
                    palette.line,
                    true,
                )?;
                let mut text = Text::new(16.0);
                text.bold = true;
                canvas.text(
                    drawer,
                    [16.0, top + 9.0, width - 67.0, 30.0],
                    palette.tone,
                    text,
                )?;
            }
            if let Some(error) = error {
                let mut text = Text::new(12.0);
                text.wrap = true;
                canvas.text(
                    error,
                    [
                        17.0,
                        height - if drawer.is_some() { 84.0 } else { 124.0 },
                        width - 34.0,
                        32.0,
                    ],
                    palette.danger,
                    text,
                )?;
            }
        }
        let result = self.canvas.end();
        if result.is_ok() {
            self.frames += 1;
        }
        result
    }
    fn drawer_backdrop(
        &self,
        card: &Card,
        spec: Layout,
        offset: i32,
        overflow: bool,
    ) -> windows::core::Result<()> {
        let canvas = &self.canvas;
        let palette = Palette::new(card);
        let mut glyph = Text::new(16.0);
        glyph.glyph = true;
        glyph.center = true;
        for (value, left) in [
            ("", spec.width - 107),
            ("", spec.width - 77),
            ("", spec.width - 47),
        ] {
            canvas.text(value, [left as f32, 17.0, 30.0, 30.0], palette.tone, glyph)?;
        }
        let target = canvas.target.as_ref().unwrap();
        unsafe {
            target.PushAxisAlignedClip(
                &crate::drawing::rect(spec.list.map(|value| value as f32)),
                windows::Win32::Graphics::Direct2D::D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
            );
        }
        let result = (|| {
            let width = (spec.list[2] - if overflow { 12 } else { 0 }) as f32;
            let mut top = (spec.list[1] - offset) as f32;
            for done in [false, true] {
                for entry in card
                    .items
                    .iter()
                    .filter(|entry| entry.done == done && (!done || card.expanded))
                {
                    let mut text = Text::new(15.0);
                    text.wrap = true;
                    text.strike = done;
                    let height = canvas.measure(&entry.name, width - 68.0, text)?.ceil()
                        + 22.0
                        + if entry.due_seconds.is_some() {
                            22.0
                        } else {
                            0.0
                        };
                    if top + height > spec.list[1] as f32
                        && top < (spec.list[1] + spec.list[3]) as f32
                    {
                        canvas.ellipse(
                            [31.0, top + 23.0],
                            9.0,
                            if done { palette.tone } else { palette.line },
                            !done,
                        )?;
                        if done {
                            canvas.text("", [17.0, top + 7.0, 28.0, 32.0], 0xffffff, glyph)?;
                        }
                        let subtitle = if entry.due_seconds.is_some() {
                            22.0
                        } else {
                            0.0
                        };
                        canvas.text(
                            &entry.name,
                            [50.0, top + 7.0, width - 68.0, height - 14.0 - subtitle],
                            if done { palette.muted } else { palette.ink },
                            text,
                        )?;
                        if let Some(seconds) = entry.due_seconds {
                            let (date, time) = crate::deadline::fields(Some(seconds));
                            canvas.text(
                                &format!("{date} {time}"),
                                [50.0, top + height - 29.0, width - 68.0, 22.0],
                                palette.tone,
                                Text::new(12.0),
                            )?;
                        }
                        let mut star = Text::new(20.0);
                        star.center = true;
                        canvas.text(
                            if entry.star { "★" } else { "☆" },
                            [17.0 + width - 30.0, top + 5.0, 30.0, 32.0],
                            if entry.star { 0xe69b17 } else { palette.muted },
                            star,
                        )?;
                    }
                    top += height;
                }
            }
            Ok(())
        })();
        unsafe {
            target.PopAxisAlignedClip();
        }
        result
    }
}
