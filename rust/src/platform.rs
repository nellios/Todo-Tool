use std::{cell::RefCell, collections::VecDeque};
use windows::{
    core::{w, PCWSTR},
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::{LibraryLoader::*, Threading::*},
        UI::{HiDpi::*, WindowsAndMessaging::*},
    },
};

#[derive(Clone, Debug)]
pub enum Event {
    Paint(HWND),
    Command(HWND, u16, u16),
    Submit(HWND),
    Escape(HWND),
    Close(HWND),
    Click(HWND),
    Timer,
    Bounds(HWND),
    Dpi(HWND, RECT),
    Menu(HWND),
    TrayMenu(HWND),
    Recent(HWND),
    ShowAll,
    Interaction(bool),
}
thread_local! { static EVENTS: RefCell<VecDeque<Event>> = const { RefCell::new(VecDeque::new()) }; }
pub fn enqueue(event: Event) {
    EVENTS.with(|queue| queue.borrow_mut().push_back(event));
}
pub fn drain() -> Vec<Event> {
    EVENTS.with(|queue| queue.borrow_mut().drain(..).collect())
}
pub fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}

pub fn cursor_position() -> Result<POINT, String> {
    if crate::smoke::take_fault(crate::smoke::Fault::Cursor) {
        return Err("injected cursor failure".into());
    }
    let mut point = POINT::default();
    unsafe {
        GetCursorPos(&mut point).map_err(|error| error.to_string())?;
    }
    Ok(point)
}

pub unsafe fn place(
    hwnd: HWND,
    after: Option<HWND>,
    left: i32,
    top: i32,
    width: i32,
    height: i32,
    flags: SET_WINDOW_POS_FLAGS,
) -> windows::core::Result<()> {
    if crate::smoke::take_fault(crate::smoke::Fault::WindowPosition) {
        return Err(windows::core::Error::from_hresult(windows::core::HRESULT(
            0x80004005_u32 as i32,
        )));
    }
    SetWindowPos(
        hwnd,
        after.unwrap_or_default(),
        left,
        top,
        width,
        height,
        flags,
    )
}

pub fn effects_enabled() -> bool {
    use windows::Win32::System::Registry::*;
    if crate::menu::high_contrast() {
        return false;
    }
    let key = wide(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
    let mut value = 1_u32;
    let mut bytes = 4_u32;
    unsafe {
        let status = RegGetValueW(
            HKEY_CURRENT_USER,
            PCWSTR(key.as_ptr()),
            w!("EnableTransparency"),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut value as *mut _ as _),
            Some(&mut bytes),
        );
        status != ERROR_SUCCESS || value != 0
    }
}

pub struct Instance(HANDLE);
pub struct ComApartment;
impl ComApartment {
    pub fn initialize() -> Result<Self, String> {
        unsafe {
            windows::Win32::System::Com::CoInitializeEx(
                None,
                windows::Win32::System::Com::COINIT_APARTMENTTHREADED,
            )
            .ok()
            .map_err(|error| error.to_string())?;
        }
        Ok(Self)
    }
}
impl Drop for ComApartment {
    fn drop(&mut self) {
        unsafe {
            windows::Win32::System::Com::CoUninitialize();
        }
    }
}
impl Instance {
    pub fn acquire(name: &str) -> Result<Self, String> {
        let name = wide(name);
        unsafe {
            let handle = CreateMutexW(None, false, PCWSTR(name.as_ptr()))
                .map_err(|error| error.to_string())?;
            if GetLastError() == ERROR_ALREADY_EXISTS {
                let _ = CloseHandle(handle);
                return Err("已有同名 Rust 实例".into());
            }
            Ok(Self(handle))
        }
    }
}
impl Drop for Instance {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

pub fn initialize() -> Result<(), String> {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let instance = GetModuleHandleW(None).map_err(|error| error.to_string())?;
        let class = WNDCLASSW {
            hInstance: instance.into(),
            lpszClassName: w!("TodoTool.Rust.Prototype.V1"),
            lpfnWndProc: Some(window_proc),
            hCursor: LoadCursorW(None, IDC_ARROW).map_err(|error| error.to_string())?,
            ..Default::default()
        };
        if RegisterClassW(&class) == 0 {
            return Err(windows::core::Error::from_win32().to_string());
        }
    }
    Ok(())
}

pub fn create_window(index: usize) -> Result<HWND, String> {
    unsafe {
        CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_CONTROLPARENT,
            w!("TodoTool.Rust.Prototype.V1"),
            w!("Todo Rust · 隔离原型"),
            WS_POPUP | WS_THICKFRAME | WS_CLIPCHILDREN,
            100 + (index % 5) as i32 * 380,
            100 + (index / 5) as i32 * 70,
            354,
            464,
            None,
            None,
            GetModuleHandleW(None).map_err(|error| error.to_string())?,
            None,
        )
        .map_err(|error| error.to_string())
    }
}

pub fn text(hwnd: HWND) -> String {
    unsafe {
        let length = GetWindowTextLengthW(hwnd).max(0) as usize;
        let mut buffer = vec![0; length + 1];
        let copied = GetWindowTextW(hwnd, &mut buffer).max(0) as usize;
        String::from_utf16_lossy(&buffer[..copied])
    }
}
pub fn set_text(hwnd: HWND, text: &str) -> Result<(), String> {
    let buffer = wide(text);
    unsafe { SetWindowTextW(hwnd, PCWSTR(buffer.as_ptr())).map_err(|error| error.to_string()) }
}

pub fn rect(hwnd: HWND) -> RECT {
    let mut rect = RECT::default();
    unsafe {
        let _ = GetWindowRect(hwnd, &mut rect);
    }
    rect
}
pub fn workarea(hwnd: HWND) -> RECT {
    let mut info = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    unsafe {
        let _ = GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut info);
    }
    info.rcWork
}

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    message: u32,
    parameter: WPARAM,
    data: LPARAM,
) -> LRESULT {
    std::panic::catch_unwind(|| window_message(hwnd, message, parameter, data)).unwrap_or_else(
        |_| {
            eprintln!("Rust 窗口回调异常，交回系统处理");
            DefWindowProcW(hwnd, message, parameter, data)
        },
    )
}

unsafe fn window_message(hwnd: HWND, message: u32, parameter: WPARAM, data: LPARAM) -> LRESULT {
    if message == WM_MENUCHAR {
        if let Some(result) = crate::menu::smoke_menu_char() {
            return result;
        }
    }
    crate::menu::observe_message(message);
    if let Some(result) = crate::menu::draw_message(hwnd, message, data) {
        return result;
    }
    match message {
        WM_PAINT => {
            let mut paint = PAINTSTRUCT::default();
            let _ = BeginPaint(hwnd, &mut paint);
            let _ = EndPaint(hwnd, &paint);
            enqueue(Event::Paint(hwnd));
            LRESULT(0)
        }
        WM_ERASEBKGND => LRESULT(1),
        WM_COMMAND => {
            enqueue(Event::Command(
                hwnd,
                parameter.0 as u16,
                (parameter.0 >> 16) as u16,
            ));
            LRESULT(0)
        }
        WM_CLOSE => {
            enqueue(Event::Close(hwnd));
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            enqueue(Event::Click(hwnd));
            LRESULT(0)
        }
        WM_LBUTTONDOWN | WM_NCLBUTTONDOWN => {
            enqueue(Event::Recent(hwnd));
            DefWindowProcW(hwnd, message, parameter, data)
        }
        WM_GETMINMAXINFO => {
            if data.0 != 0 {
                let limits = &mut *(data.0 as *mut MINMAXINFO);
                let dpi = GetDpiForWindow(hwnd).max(96);
                limits.ptMinTrackSize = POINT {
                    x: crate::docking::pixels(354, dpi),
                    y: crate::docking::pixels(464, dpi),
                };
            }
            LRESULT(0)
        }
        WM_TIMER => {
            if parameter.0 == 2 {
                crate::menu::smoke_timer(hwnd);
                return LRESULT(0);
            }
            enqueue(Event::Timer);
            LRESULT(0)
        }
        WM_ENTERMENULOOP | WM_ENTERSIZEMOVE => {
            enqueue(Event::Interaction(true));
            LRESULT(0)
        }
        WM_EXITMENULOOP => {
            enqueue(Event::Interaction(false));
            LRESULT(0)
        }
        WM_EXITSIZEMOVE => {
            enqueue(Event::Interaction(false));
            enqueue(Event::Bounds(hwnd));
            LRESULT(0)
        }
        WM_SIZE => {
            enqueue(Event::Paint(hwnd));
            DefWindowProcW(hwnd, message, parameter, data)
        }
        WM_DPICHANGED => {
            if data.0 != 0 {
                enqueue(Event::Dpi(hwnd, *(data.0 as *const RECT)));
            }
            LRESULT(0)
        }
        WM_CONTEXTMENU => {
            enqueue(Event::Menu(hwnd));
            LRESULT(0)
        }
        WM_NCHITTEST => {
            let hit = DefWindowProcW(hwnd, message, parameter, data);
            if hit.0 != HTCLIENT as isize {
                return hit;
            }
            let mut point = POINT {
                x: data.0 as i16 as i32,
                y: (data.0 >> 16) as i16 as i32,
            };
            let _ = ScreenToClient(hwnd, &mut point);
            let scale = GetDpiForWindow(hwnd) as i32;
            let mut client = RECT::default();
            let _ = GetClientRect(hwnd, &mut client);
            if client.right < 42 * scale / 96 || client.bottom < 42 * scale / 96 {
                return LRESULT(HTCLIENT as isize);
            }
            if point.y < 42 * scale / 96 && point.x < 160 * scale / 96 {
                LRESULT(HTCAPTION as isize)
            } else {
                hit
            }
        }
        value if value == WM_APP + 10 => {
            let kind = data.0 as u16 as u32;
            if kind == WM_CONTEXTMENU || kind == WM_RBUTTONUP {
                enqueue(Event::TrayMenu(hwnd));
            }
            if kind == WM_LBUTTONDBLCLK || kind == windows::Win32::UI::Shell::NIN_SELECT {
                enqueue(Event::ShowAll);
            }
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, message, parameter, data),
    }
}
