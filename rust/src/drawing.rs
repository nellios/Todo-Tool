use crate::{platform, style};
use windows::{
    core::{w, PCWSTR},
    Win32::{
        Foundation::*,
        Graphics::{
            Direct2D::{Common::*, *},
            DirectWrite::*,
            Dxgi::Common::*,
        },
        UI::{HiDpi::GetDpiForWindow, WindowsAndMessaging::GetClientRect},
    },
};

pub struct Canvas {
    factory: ID2D1Factory,
    write: IDWriteFactory,
    pub text_family: &'static str,
    icon_family: &'static str,
    pub target: Option<ID2D1HwndRenderTarget>,
}
thread_local! {static FACTORIES:std::cell::RefCell<Option<(ID2D1Factory,IDWriteFactory)>>=const{std::cell::RefCell::new(None)};}
pub fn release_factories() {
    let cached = FACTORIES.with(|factories| factories.borrow_mut().take());
    drop(cached);
}
#[derive(Clone, Copy)]
pub struct Text {
    pub size: f32,
    pub bold: bool,
    pub glyph: bool,
    pub center: bool,
    pub wrap: bool,
    pub strike: bool,
}
impl Text {
    pub fn new(size: f32) -> Self {
        Self {
            size,
            bold: false,
            glyph: false,
            center: false,
            wrap: false,
            strike: false,
        }
    }
}
pub fn rect(bounds: [f32; 4]) -> D2D_RECT_F {
    D2D_RECT_F {
        left: bounds[0],
        top: bounds[1],
        right: bounds[0] + bounds[2],
        bottom: bounds[1] + bounds[3],
    }
}
impl Canvas {
    pub fn new() -> windows::core::Result<Self> {
        if let Some((factory, write)) = FACTORIES.with(|factories| factories.borrow().clone()) {
            return Self::with_factories(factory, write);
        }
        unsafe {
            let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let write: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            FACTORIES
                .with(|factories| *factories.borrow_mut() = Some((factory.clone(), write.clone())));
            Self::with_factories(factory, write)
        }
    }
    fn with_factories(factory: ID2D1Factory, write: IDWriteFactory) -> windows::core::Result<Self> {
        let mut collection = None;
        unsafe {
            write.GetSystemFontCollection(&mut collection, false)?;
        }
        let collection = collection.unwrap();
        let family = |primary: &'static str,
                      fallback: &'static str|
         -> windows::core::Result<&'static str> {
            let name = platform::wide(primary);
            let mut index = 0;
            let mut exists = BOOL(0);
            unsafe {
                collection.FindFamilyName(PCWSTR(name.as_ptr()), &mut index, &mut exists)?;
            }
            Ok(if exists.as_bool() { primary } else { fallback })
        };
        Ok(Self {
            text_family: family(style::FONT, "Microsoft YaHei UI")?,
            icon_family: family("Segoe Fluent Icons", "Segoe MDL2 Assets")?,
            factory,
            write,
            target: None,
        })
    }
    pub fn begin(&mut self, hwnd: HWND, background: u32) -> windows::core::Result<(f32, f32)> {
        unsafe {
            let mut bounds = RECT::default();
            GetClientRect(hwnd, &mut bounds)?;
            let dpi = GetDpiForWindow(hwnd).max(96) as f32;
            let size = D2D_SIZE_U {
                width: bounds.right.max(1) as u32,
                height: bounds.bottom.max(1) as u32,
            };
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
                )?)
            }
            let target = self.target.as_ref().unwrap();
            target.Resize(&size)?;
            target.SetDpi(dpi, dpi);
            target.BeginDraw();
            target.Clear(Some(&style::color(background, 1.0)));
            Ok((
                size.width as f32 * 96.0 / dpi,
                size.height as f32 * 96.0 / dpi,
            ))
        }
    }
    pub fn end(&mut self) -> windows::core::Result<()> {
        let result = unsafe { self.target.as_ref().unwrap().EndDraw(None, None) };
        if result.is_err() {
            self.target = None
        }
        result
    }
    pub fn round(
        &self,
        bounds: [f32; 4],
        radius: f32,
        color: u32,
        alpha: f32,
        outline: bool,
    ) -> windows::core::Result<()> {
        unsafe {
            let target = self.target.as_ref().unwrap();
            let brush = target.CreateSolidColorBrush(&style::color(color, alpha), None)?;
            let shape = D2D1_ROUNDED_RECT {
                rect: rect(bounds),
                radiusX: radius,
                radiusY: radius,
            };
            if outline {
                target.DrawRoundedRectangle(&shape, &brush, 1.0, None)
            } else {
                target.FillRoundedRectangle(&shape, &brush)
            }
            Ok(())
        }
    }
    pub fn ellipse(
        &self,
        center: [f32; 2],
        radius: f32,
        color: u32,
        outline: bool,
    ) -> windows::core::Result<()> {
        unsafe {
            let target = self.target.as_ref().unwrap();
            let brush = target.CreateSolidColorBrush(&style::color(color, 1.0), None)?;
            let shape = D2D1_ELLIPSE {
                point: D2D_POINT_2F {
                    x: center[0],
                    y: center[1],
                },
                radiusX: radius,
                radiusY: radius,
            };
            if outline {
                target.DrawEllipse(&shape, &brush, 1.3, None)
            } else {
                target.FillEllipse(&shape, &brush)
            }
            Ok(())
        }
    }
    pub fn panel(
        &self,
        bounds: [f32; 4],
        top: f32,
        bottom: f32,
        color: u32,
        outline: bool,
    ) -> windows::core::Result<()> {
        unsafe {
            let [left, upper, width, height] = bounds;
            let right = left + width;
            let lower = upper + height;
            let shape = self.factory.CreatePathGeometry()?;
            let sink = shape.Open()?;
            sink.BeginFigure(
                D2D_POINT_2F {
                    x: left + top,
                    y: upper,
                },
                D2D1_FIGURE_BEGIN_FILLED,
            );
            for (line, point, radius) in [
                ([right - top, upper], [right, upper + top], top),
                ([right, lower - bottom], [right - bottom, lower], bottom),
                ([left + bottom, lower], [left, lower - bottom], bottom),
                ([left, upper + top], [left + top, upper], top),
            ] {
                sink.AddLine(D2D_POINT_2F {
                    x: line[0],
                    y: line[1],
                });
                sink.AddArc(&D2D1_ARC_SEGMENT {
                    point: D2D_POINT_2F {
                        x: point[0],
                        y: point[1],
                    },
                    size: D2D_SIZE_F {
                        width: radius,
                        height: radius,
                    },
                    rotationAngle: 0.0,
                    sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
                    arcSize: D2D1_ARC_SIZE_SMALL,
                });
            }
            sink.EndFigure(D2D1_FIGURE_END_CLOSED);
            sink.Close()?;
            let target = self.target.as_ref().unwrap();
            let brush = target.CreateSolidColorBrush(&style::color(color, 1.0), None)?;
            if outline {
                target.DrawGeometry(&shape, &brush, 1.0, None)
            } else {
                target.FillGeometry(&shape, &brush, None)
            }
            Ok(())
        }
    }
    pub fn gradient(
        &self,
        bounds: [f32; 4],
        radius: f32,
        first: u32,
        last: u32,
    ) -> windows::core::Result<()> {
        unsafe {
            let target = self.target.as_ref().unwrap();
            let stops = target.CreateGradientStopCollection(
                &[
                    D2D1_GRADIENT_STOP {
                        position: 0.0,
                        color: style::color(first, 0.93),
                    },
                    D2D1_GRADIENT_STOP {
                        position: 1.0,
                        color: style::color(last, 0.93),
                    },
                ],
                D2D1_GAMMA_2_2,
                D2D1_EXTEND_MODE_CLAMP,
            )?;
            let brush = target.CreateLinearGradientBrush(
                &D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                    startPoint: D2D_POINT_2F {
                        x: bounds[0],
                        y: bounds[1],
                    },
                    endPoint: D2D_POINT_2F {
                        x: bounds[0] + bounds[2],
                        y: bounds[1] + bounds[3],
                    },
                },
                None,
                &stops,
            )?;
            target.FillRoundedRectangle(
                &D2D1_ROUNDED_RECT {
                    rect: rect(bounds),
                    radiusX: radius,
                    radiusY: radius,
                },
                &brush,
            );
            Ok(())
        }
    }
    fn layout(
        &self,
        value: &str,
        width: f32,
        height: f32,
        text: Text,
    ) -> windows::core::Result<IDWriteTextLayout> {
        unsafe {
            let family = platform::wide(if text.glyph {
                self.icon_family
            } else {
                self.text_family
            });
            let format = self.write.CreateTextFormat(
                PCWSTR(family.as_ptr()),
                None,
                if text.bold {
                    DWRITE_FONT_WEIGHT_SEMI_BOLD
                } else {
                    DWRITE_FONT_WEIGHT_NORMAL
                },
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                text.size,
                w!("zh-CN"),
            )?;
            format.SetWordWrapping(if text.wrap {
                DWRITE_WORD_WRAPPING_WRAP
            } else {
                DWRITE_WORD_WRAPPING_NO_WRAP
            })?;
            format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            if text.center {
                format.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?
            }
            if text.wrap {
                format.SetLineSpacing(DWRITE_LINE_SPACING_METHOD_UNIFORM, 22.0, 17.0)?
            }
            let utf16: Vec<_> = value.encode_utf16().collect();
            let layout =
                self.write
                    .CreateTextLayout(&utf16, &format, width.max(1.0), height.max(1.0))?;
            if text.strike {
                layout.SetStrikethrough(
                    true,
                    DWRITE_TEXT_RANGE {
                        startPosition: 0,
                        length: utf16.len() as u32,
                    },
                )?
            }
            if !text.wrap {
                let ellipsis = self.write.CreateEllipsisTrimmingSign(&format)?;
                layout.SetTrimming(
                    &DWRITE_TRIMMING {
                        granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                        ..Default::default()
                    },
                    &ellipsis,
                )?
            }
            Ok(layout)
        }
    }
    pub fn measure(&self, value: &str, width: f32, text: Text) -> windows::core::Result<f32> {
        let layout = self.layout(value, width, 100000.0, text)?;
        let mut metrics = DWRITE_TEXT_METRICS::default();
        unsafe {
            layout.GetMetrics(&mut metrics)?;
        }
        Ok(metrics.height)
    }
    pub fn measure_width(&self, value: &str, text: Text) -> windows::core::Result<f32> {
        let layout = self.layout(value, 100000.0, 1000.0, text)?;
        let mut metrics = DWRITE_TEXT_METRICS::default();
        unsafe {
            layout.GetMetrics(&mut metrics)?;
        }
        Ok(metrics.widthIncludingTrailingWhitespace)
    }
    pub fn text(
        &self,
        value: &str,
        bounds: [f32; 4],
        color: u32,
        text: Text,
    ) -> windows::core::Result<()> {
        unsafe {
            let layout = self.layout(value, bounds[2], bounds[3], text)?;
            let target = self.target.as_ref().unwrap();
            let brush = target.CreateSolidColorBrush(&style::color(color, 1.0), None)?;
            target.DrawTextLayout(
                D2D_POINT_2F {
                    x: bounds[0],
                    y: bounds[1],
                },
                &layout,
                &brush,
                D2D1_DRAW_TEXT_OPTIONS_CLIP | D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT,
            );
            Ok(())
        }
    }
}
