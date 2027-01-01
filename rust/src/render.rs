use crate::domain::Card;
use windows::{
    core::w,
    Win32::{
        Foundation::*,
        Graphics::{
            Direct2D::{Common::*, *},
            DirectWrite::*,
            Dwm::*,
            Dxgi::Common::*,
            Gdi::*,
        },
        UI::{Controls::MARGINS, HiDpi::*, WindowsAndMessaging::*},
    },
};

pub struct Renderer {
    factory: ID2D1Factory,
    write: IDWriteFactory,
    target: Option<ID2D1HwndRenderTarget>,
    pub frames: u32,
    pub backdrop: bool,
}

impl Renderer {
    pub fn release_target(&mut self) {
        self.target = None;
    }
    pub fn new() -> windows::core::Result<Self> {
        unsafe {
            Ok(Self {
                factory: D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?,
                write: DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?,
                target: None,
                frames: 0,
                backdrop: false,
            })
        }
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
            self.target = None;
        }
    }

    pub fn paint(
        &mut self,
        hwnd: HWND,
        card: &Card,
        drawer: bool,
        folded: bool,
        error: Option<&str>,
    ) -> windows::core::Result<()> {
        if crate::smoke::take_fault(crate::smoke::Fault::Paint) {
            return Err(windows::core::Error::new(
                windows::core::HRESULT(0x80004005_u32 as i32),
                "injected render failure",
            ));
        }
        unsafe {
            let mut rect = RECT::default();
            GetClientRect(hwnd, &mut rect)?;
            let size = D2D_SIZE_U {
                width: rect.right.max(1) as u32,
                height: rect.bottom.max(1) as u32,
            };
            let dpi = GetDpiForWindow(hwnd).max(96) as f32;
            if self.target.is_none() {
                self.target = Some(self.factory.CreateHwndRenderTarget(
                    &D2D1_RENDER_TARGET_PROPERTIES {
                        pixelFormat: D2D1_PIXEL_FORMAT {
                            format: DXGI_FORMAT_B8G8R8A8_UNORM,
                            alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                        },
                        dpiX: dpi,
                        dpiY: dpi,
                        ..Default::default()
                    },
                    &D2D1_HWND_RENDER_TARGET_PROPERTIES {
                        hwnd,
                        pixelSize: size,
                        presentOptions: D2D1_PRESENT_OPTIONS_NONE,
                    },
                )?);
            }
            let target = self.target.as_ref().unwrap();
            target.Resize(&size)?;
            target.SetDpi(dpi, dpi);
            let width = size.width as f32 * 96.0 / dpi;
            let height = size.height as f32 * 96.0 / dpi;
            let base = if card.dark { 0.14 } else { 0.97 };
            let alpha = if self.backdrop {
                card.alpha as f32 / 100.0
            } else {
                1.0
            };
            let contrast = crate::menu::high_contrast();
            let system_color = |color: COLORREF| D2D1_COLOR_F {
                r: (color.0 & 255) as f32 / 255.0,
                g: ((color.0 >> 8) & 255) as f32 / 255.0,
                b: ((color.0 >> 16) & 255) as f32 / 255.0,
                a: 1.0,
            };
            let background_color = if contrast {
                system_color(COLORREF(GetSysColor(COLOR_WINDOW)))
            } else {
                D2D1_COLOR_F {
                    r: base,
                    g: base,
                    b: base,
                    a: alpha,
                }
            };
            let background = target.CreateSolidColorBrush(&background_color, None)?;
            let ink = if card.dark { 0.96 } else { 0.10 };
            let foreground_color = if contrast {
                system_color(COLORREF(GetSysColor(COLOR_WINDOWTEXT)))
            } else {
                D2D1_COLOR_F {
                    r: ink,
                    g: ink,
                    b: ink,
                    a: 1.0,
                }
            };
            let foreground = target.CreateSolidColorBrush(&foreground_color, None)?;
            let accent = target.CreateSolidColorBrush(
                &D2D1_COLOR_F {
                    r: 0.20,
                    g: 0.40,
                    b: 0.90,
                    a: 1.0,
                },
                None,
            )?;
            let format = self.write.CreateTextFormat(
                w!("Microsoft YaHei UI"),
                None,
                DWRITE_FONT_WEIGHT_NORMAL,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                14.0,
                w!("zh-CN"),
            )?;
            format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            let heading: Vec<u16> = if folded && !card.name.starts_with('+') {
                "待办"
            } else {
                &card.name
            }
            .encode_utf16()
            .collect();
            target.BeginDraw();
            target.Clear(Some(&D2D1_COLOR_F {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.0,
            }));
            let only_progress = folded && card.progress_mode >= 2 && !card.name.starts_with('+');
            if !only_progress {
                target.FillRoundedRectangle(
                    &D2D1_ROUNDED_RECT {
                        rect: D2D_RECT_F {
                            left: 0.0,
                            top: 0.0,
                            right: width,
                            bottom: height,
                        },
                        radiusX: 9.0,
                        radiusY: 9.0,
                    },
                    &background,
                );
            }
            let inset = if folded { 3.0 } else { 14.0 };
            if !only_progress {
                target.DrawText(
                    &heading,
                    &format,
                    &D2D_RECT_F {
                        left: inset,
                        top: 0.0,
                        right: width - inset,
                        bottom: if folded { height } else { 42.0 },
                    },
                    &foreground,
                    D2D1_DRAW_TEXT_OPTIONS_CLIP,
                    DWRITE_MEASURING_MODE_NATURAL,
                );
            }
            if folded && card.progress_mode != 1 && !card.name.starts_with('+') {
                let vertical = width < height;
                let track = if vertical {
                    D2D_RECT_F {
                        left: width - 8.0,
                        top: 5.0,
                        right: width - 2.0,
                        bottom: height - 5.0,
                    }
                } else {
                    D2D_RECT_F {
                        left: 5.0,
                        top: height - 8.0,
                        right: width - 5.0,
                        bottom: height - 2.0,
                    }
                };
                target.DrawRectangle(&track, &foreground, 1.0, None);
                if card.progress_mode != 3 && !card.items.is_empty() {
                    let ratio = card.items.iter().filter(|entry| entry.done).count() as f32
                        / card.items.len() as f32;
                    let mut fill = track;
                    if vertical {
                        fill.top = fill.bottom - (fill.bottom - fill.top) * ratio;
                    } else {
                        fill.right = fill.left + (fill.right - fill.left) * ratio;
                    }
                    target.FillRectangle(&fill, &accent);
                }
            }
            if !folded {
                let status = error.map(str::to_owned).unwrap_or_else(|| {
                    format!(
                        "{} 项 · {}% · {}{}",
                        card.items.len(),
                        card.alpha,
                        if self.backdrop { "DWM" } else { "实色" },
                        if drawer { " · 编辑中" } else { "" }
                    )
                });
                let status: Vec<u16> = status.encode_utf16().collect();
                target.DrawText(
                    &status,
                    &format,
                    &D2D_RECT_F {
                        left: 14.0,
                        top: height - 30.0,
                        right: width - 14.0,
                        bottom: height,
                    },
                    &foreground,
                    D2D1_DRAW_TEXT_OPTIONS_CLIP,
                    DWRITE_MEASURING_MODE_NATURAL,
                );
                target.FillRectangle(
                    &D2D_RECT_F {
                        left: 14.0,
                        top: 45.0,
                        right: width - 14.0,
                        bottom: 47.0,
                    },
                    &accent,
                );
            }
            let result = target.EndDraw(None, None);
            if result.is_err() {
                self.target = None;
            } else {
                self.frames += 1;
            }
            result
        }
    }
}
