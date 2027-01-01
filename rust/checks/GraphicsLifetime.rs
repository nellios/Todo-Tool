use std::{cell::RefCell, process::ExitCode};
use windows::{
    core::w,
    Win32::{
        Graphics::{
            Direct2D::{Common::*, *},
            DirectWrite::*,
            Dxgi::Common::*,
        },
        System::Com::*,
        UI::WindowsAndMessaging::*,
    },
};
thread_local! { static FACTORIES: RefCell<Option<(ID2D1Factory, IDWriteFactory)>> = const { RefCell::new(None) }; }
struct Apartment;
impl Drop for Apartment {
    fn drop(&mut self) {
        let cached = FACTORIES.with(|cached| cached.borrow_mut().take());
        drop(cached);
        eprintln!("lifetime: factories released before COM");
        unsafe {
            CoUninitialize();
        }
        eprintln!("lifetime: COM released");
    }
}
struct Window(windows::Win32::Foundation::HWND);
impl Drop for Window {
    fn drop(&mut self) {
        unsafe {
            DestroyWindow(self.0).expect("diagnostic HWND destroy");
        }
    }
}
fn run(fail: bool) -> windows::core::Result<()> {
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
    }
    let _apartment = Apartment;
    unsafe {
        let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
        let write: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
        FACTORIES.with(|cached| *cached.borrow_mut() = Some((factory.clone(), write.clone())));
        let window = Window(CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("STATIC"),
            w!("Graphics lifetime check"),
            WS_POPUP,
            0,
            0,
            64,
            64,
            None,
            None,
            None,
            None,
        )?);
        let target = factory.CreateHwndRenderTarget(
            &D2D1_RENDER_TARGET_PROPERTIES {
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                ..Default::default()
            },
            &D2D1_HWND_RENDER_TARGET_PROPERTIES {
                hwnd: window.0,
                pixelSize: D2D_SIZE_U {
                    width: 64,
                    height: 64,
                },
                ..Default::default()
            },
        )?;
        let format = write.CreateTextFormat(
            w!("Segoe UI Variable Text"),
            None,
            DWRITE_FONT_WEIGHT_NORMAL,
            DWRITE_FONT_STYLE_NORMAL,
            DWRITE_FONT_STRETCH_NORMAL,
            15.0,
            w!("zh-CN"),
        )?;
        let value: Vec<u16> = "中文🙂𠮷".encode_utf16().collect();
        let layout = write.CreateTextLayout(&value, &format, 64.0, 64.0)?;
        let brush = target.CreateSolidColorBrush(
            &D2D1_COLOR_F {
                r: 1.0,
                g: 1.0,
                b: 1.0,
                a: 1.0,
            },
            None,
        )?;
        target.BeginDraw();
        target.DrawTextLayout(
            D2D_POINT_2F { x: 0.0, y: 0.0 },
            &layout,
            &brush,
            D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT,
        );
        target.EndDraw(None, None)?;
        eprintln!("lifetime: rendered without input controls or database");
        if fail {
            return Err(windows::core::Error::from_hresult(windows::core::HRESULT(
                0x80004005_u32 as i32,
            )));
        }
    }
    Ok(())
}
fn main() -> ExitCode {
    match run(std::env::args().nth(1).as_deref() == Some("fail")) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("lifetime: expected failure: {error}");
            ExitCode::from(2)
        }
    }
}
