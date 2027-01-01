use crate::{
    drawing::{Canvas, Text},
    platform::{self, Event},
    style::{self, Palette},
};
use std::{cell::RefCell, collections::HashMap};
use windows::{
    core::PCWSTR,
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::Com::*,
        UI::{
            Accessibility::*, Controls::*, Input::KeyboardAndMouse::*, Shell::*,
            WindowsAndMessaging::*,
        },
    },
};
pub const TRACKBAR_POSITION: u32 = WM_USER;
pub fn name(hwnd: HWND, value: &str) -> Result<(), String> {
    unsafe {
        let service: IAccPropServices =
            CoCreateInstance(&CLSID_AccPropServices, None, CLSCTX_INPROC_SERVER)
                .map_err(|error| error.to_string())?;
        let value = platform::wide(value);
        service
            .SetHwndPropStr(
                hwnd,
                OBJID_CLIENT.0 as u32,
                0,
                PROPID_ACC_NAME,
                PCWSTR(value.as_ptr()),
            )
            .map_err(|error| error.to_string())
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Button,
    Glyph,
    Check,
    Star,
    Body,
    Save,
    Danger,
    Label,
    Slider,
    Scroll,
    Wheel,
    Edit,
    Panel,
}
#[derive(Clone)]
pub struct Style {
    pub palette: Palette,
    pub kind: Kind,
    pub size: f32,
    pub checked: bool,
    pub subtitle: String,
    pub glyph: String,
    pub selected: bool,
    pub today: bool,
    pub inactive: bool,
    pub sheet: bool,
}
impl Style {
    pub fn new(palette: Palette, kind: Kind) -> Self {
        Self {
            palette,
            kind,
            size: 14.0,
            checked: false,
            subtitle: String::new(),
            glyph: String::new(),
            selected: false,
            today: false,
            inactive: false,
            sheet: false,
        }
    }
}
struct Node {
    style: Style,
    canvas: Canvas,
    brush: HBRUSH,
    hover: bool,
    down: bool,
    drag: i32,
    wheel_start: isize,
    press_y: i32,
    body_drag: bool,
}
thread_local! {static NODES:RefCell<HashMap<isize,Node>>=RefCell::new(HashMap::new());}
pub fn resource_count() -> usize {
    NODES.with(|nodes| nodes.borrow().len())
}
pub fn attach(hwnd: HWND, style: Style) -> Result<(), String> {
    let canvas = Canvas::new().map_err(|error| error.to_string())?;
    let brush = unsafe { CreateSolidBrush(style::colorref(style.palette.field)) };
    if brush.0.is_null() {
        return Err("无法创建控件背景".into());
    }
    NODES.with(|nodes| {
        nodes.borrow_mut().insert(
            hwnd.0 as isize,
            Node {
                style,
                canvas,
                brush,
                hover: false,
                down: false,
                drag: -1,
                wheel_start: 0,
                press_y: 0,
                body_drag: false,
            },
        )
    });
    unsafe {
        SetWindowSubclass(hwnd, Some(control_proc), 2, 0)
            .ok()
            .map_err(|error| error.to_string())
    }
}
pub fn update(hwnd: HWND, style: Style) {
    NODES.with(|nodes| {
        if let Some(node) = nodes.borrow_mut().get_mut(&(hwnd.0 as isize)) {
            unsafe {
                let _ = DeleteObject(node.brush);
            }
            node.brush = unsafe { CreateSolidBrush(style::colorref(style.palette.field)) };
            node.style = style;
        }
    });
    unsafe {
        let _ = InvalidateRect(hwnd, None, false);
    }
}
pub fn colors(hwnd: HWND, dc: HDC) -> Option<LRESULT> {
    NODES.with(|nodes| {
        nodes.borrow().get(&(hwnd.0 as isize)).map(|node| unsafe {
            SetTextColor(dc, style::colorref(node.style.palette.ink));
            SetBkColor(dc, style::colorref(node.style.palette.field));
            LRESULT(node.brush.0 as isize)
        })
    })
}
pub fn scroll(hwnd: HWND, view: i32, content: i32, offset: i32) {
    unsafe {
        SetScrollInfo(
            hwnd,
            SB_CTL,
            &SCROLLINFO {
                cbSize: std::mem::size_of::<SCROLLINFO>() as u32,
                fMask: SIF_RANGE | SIF_PAGE | SIF_POS,
                nMin: 0,
                nMax: (content - 1).max(0),
                nPage: view.max(0) as u32,
                nPos: offset,
                ..Default::default()
            },
            true,
        );
    }
}
pub fn scroll_info(hwnd: HWND) -> SCROLLINFO {
    let mut info = SCROLLINFO {
        cbSize: std::mem::size_of::<SCROLLINFO>() as u32,
        fMask: SIF_ALL,
        ..Default::default()
    };
    unsafe {
        let _ = GetScrollInfo(hwnd, SB_CTL, &mut info);
    }
    info
}
fn paint(hwnd: HWND, node: &mut Node) -> windows::core::Result<()> {
    let style = &node.style;
    let palette = style.palette;
    let background = if style.sheet {
        palette.sheet
    } else {
        palette.surface
    };
    let (width, height) = node.canvas.begin(hwnd, background)?;
    let enabled = unsafe { IsWindowEnabled(hwnd) }.as_bool();
    let focus = unsafe { GetFocus() } == hwnd;
    let ink = if enabled { palette.ink } else { palette.muted };
    let mut text = Text::new(style.size);
    text.center = true;
    match style.kind {
        Kind::Edit => {}
        Kind::Panel => {
            if [crate::view::CALENDAR as i32, crate::view::WHEEL as i32]
                .contains(&unsafe { GetDlgCtrlID(hwnd) })
            {
                node.canvas.round(
                    [0.5, 0.5, width - 1.0, height - 1.0],
                    12.0,
                    palette.line,
                    1.0,
                    true,
                )?;
            }
            if unsafe { GetDlgCtrlID(hwnd) } == crate::view::FORM as i32 {
                for id in [crate::view::DRAWER, crate::view::DATE, crate::view::TIME] {
                    unsafe {
                        let child = GetDlgItem(hwnd, id as i32).unwrap_or_default();
                        if IsWindowVisible(child).as_bool() {
                            let mut bounds = crate::platform::rect(child);
                            let mut origin = POINT {
                                x: bounds.left,
                                y: bounds.top,
                            };
                            let _ = ScreenToClient(hwnd, &mut origin);
                            let scale = 96.0
                                / windows::Win32::UI::HiDpi::GetDpiForWindow(hwnd).max(96) as f32;
                            bounds.right -= bounds.left;
                            bounds.bottom -= bounds.top;
                            let frame = [
                                origin.x as f32 * scale - 9.0,
                                origin.y as f32 * scale - 8.0,
                                bounds.right as f32 * scale
                                    + 18.0
                                    + if id == crate::view::DRAWER { 0.0 } else { 39.0 },
                                bounds.bottom as f32 * scale + 16.0,
                            ];
                            node.canvas.round(frame, 7.0, palette.field, 1.0, false)?;
                            node.canvas.round(
                                frame,
                                7.0,
                                if GetFocus() == child {
                                    palette.tone
                                } else {
                                    palette.line
                                },
                                1.0,
                                true,
                            )?;
                        }
                    }
                }
            }
        }
        Kind::Wheel => {
            let selected = unsafe { SendMessageW(hwnd, LB_GETCURSEL, WPARAM(0), LPARAM(0)) }.0;
            let count = unsafe { SendMessageW(hwnd, LB_GETCOUNT, WPARAM(0), LPARAM(0)) }.0;
            node.canvas
                .round([0.0, 30.0, width, 30.0], 6.0, palette.tint, 1.0, false)?;
            for row in 0..3 {
                let value = selected + row - 1;
                if value >= 0 && value < count {
                    let mut label = Text::new(if row == 1 { 16.0 } else { 14.0 });
                    label.center = true;
                    label.bold = row == 1;
                    node.canvas.text(
                        &format!("{value:02}"),
                        [0.0, row as f32 * 30.0, width, 30.0],
                        if row == 1 {
                            palette.tone
                        } else {
                            palette.muted
                        },
                        label,
                    )?;
                }
            }
        }
        Kind::Slider => {
            let value =
                unsafe { SendMessageW(hwnd, TRACKBAR_POSITION, WPARAM(0), LPARAM(0)) }.0 as f32;
            let position = 12.0 + (width - 24.0) * (value - 40.0) / 58.0;
            node.canvas.round(
                [12.0, height / 2.0 - 2.0, width - 24.0, 4.0],
                2.0,
                palette.line,
                1.0,
                false,
            )?;
            node.canvas.round(
                [12.0, height / 2.0 - 2.0, position - 12.0, 4.0],
                2.0,
                palette.tone,
                1.0,
                false,
            )?;
            node.canvas
                .ellipse([position, height / 2.0], 8.0, palette.sheet, false)?;
            node.canvas
                .ellipse([position, height / 2.0], 8.0, palette.tone, true)?;
            node.canvas
                .ellipse([position, height / 2.0], 3.0, palette.tone, false)?;
            if focus || node.down {
                node.canvas
                    .ellipse([position, height / 2.0], 12.0, palette.tone, true)?;
            }
        }
        Kind::Scroll => {
            let info = scroll_info(hwnd);
            if let Some((top, length)) = style::thumb(info.nPage as i32, info.nMax + 1, info.nPos) {
                let visible = if node.hover || node.down { 6.0 } else { 4.0 };
                node.canvas.round(
                    [(width - visible) / 2.0, top as f32, visible, length as f32],
                    visible / 2.0,
                    if node.down {
                        palette.tone
                    } else {
                        palette.muted
                    },
                    0.55,
                    false,
                )?;
            }
        }
        Kind::Check => {
            node.canvas.ellipse(
                [width / 2.0, 16.0],
                9.0,
                if style.checked {
                    palette.tone
                } else {
                    palette.line
                },
                !style.checked,
            )?;
            if style.checked {
                text.glyph = true;
                text.size = 12.0;
                node.canvas
                    .text("", [0.0, 0.0, width, 32.0], 0xffffff, text)?;
            }
        }
        Kind::Body => {
            node.canvas
                .round([0.0, 0.0, width, 1.0], 0.0, palette.line, 1.0, false)?;
            if node.hover {
                node.canvas.round(
                    [0.0, 1.0, width, height - 1.0],
                    5.0,
                    palette.tint,
                    1.0,
                    false,
                )?;
            }
            text.center = false;
            text.wrap = true;
            text.strike = style.checked;
            text.size = 15.0;
            let subtitle = if style.subtitle.is_empty() { 0.0 } else { 22.0 };
            node.canvas.text(
                &platform::text(hwnd),
                [3.0, 7.0, width - 6.0, height - 14.0 - subtitle],
                if style.checked { palette.muted } else { ink },
                text,
            )?;
            if subtitle > 0.0 {
                let mut auxiliary = Text::new(12.0);
                auxiliary.wrap = true;
                node.canvas.text(
                    &style.subtitle,
                    [3.0, height - 29.0, width - 6.0, 22.0],
                    palette.tone,
                    auxiliary,
                )?;
            }
        }
        Kind::Label => {
            text.center = false;
            node.canvas.text(
                &platform::text(hwnd),
                [0.0, 0.0, width, height],
                palette.muted,
                text,
            )?;
        }
        _ => {
            let calendar = (crate::view::DAY_BASE..crate::view::DAY_BASE + 42)
                .contains(&(unsafe { GetDlgCtrlID(hwnd) } as u16));
            let fill = if style.kind == Kind::Save || calendar && style.selected {
                palette.solid
            } else if node.hover || node.down || style.selected {
                palette.tint
            } else {
                background
            };
            node.canvas.round(
                [0.5, 0.5, width - 1.0, height - 1.0],
                if style.kind == Kind::Glyph { 6.0 } else { 7.0 },
                fill,
                1.0,
                false,
            )?;
            if (style.kind == Kind::Button || style.kind == Kind::Wheel) && !calendar
                || calendar && (node.hover || style.today)
            {
                node.canvas.round(
                    [0.5, 0.5, width - 1.0, height - 1.0],
                    7.0,
                    if calendar { palette.tone } else { palette.line },
                    1.0,
                    true,
                )?;
            }
            let value = if !style.glyph.is_empty() {
                text.glyph = true;
                style.glyph.clone()
            } else {
                platform::text(hwnd)
            };
            let color = if !enabled {
                palette.muted
            } else if style.kind == Kind::Save || calendar && style.selected {
                0xffffff
            } else if style.kind == Kind::Danger {
                palette.danger
            } else if style.kind == Kind::Star {
                if style.checked {
                    0xe69b17
                } else {
                    0x889ab3
                }
            } else if style.inactive {
                palette.muted
            } else if text.glyph || style.selected {
                palette.tone
            } else {
                ink
            };
            node.canvas
                .text(&value, [3.0, 0.0, width - 6.0, height], color, text)?;
        }
    }
    if focus && style.kind != Kind::Slider {
        node.canvas.round(
            [1.0, 1.0, width - 2.0, height - 2.0],
            5.0,
            palette.tone,
            1.0,
            true,
        )?;
    }
    node.canvas.end()
}
unsafe extern "system" fn control_proc(
    hwnd: HWND,
    message: u32,
    parameter: WPARAM,
    data: LPARAM,
    _id: usize,
    _reference: usize,
) -> LRESULT {
    std::panic::catch_unwind(|| control_message(hwnd, message, parameter, data)).unwrap_or_else(
        |_| {
            platform::enqueue(Event::ControlError(
                GetAncestor(hwnd, GA_ROOT),
                "原生控件回调异常".into(),
            ));
            DefSubclassProc(hwnd, message, parameter, data)
        },
    )
}
unsafe fn control_message(hwnd: HWND, message: u32, parameter: WPARAM, data: LPARAM) -> LRESULT {
    if message == WM_NCDESTROY {
        if let Ok(service) = CoCreateInstance::<_, IAccPropServices>(
            &CLSID_AccPropServices,
            None,
            CLSCTX_INPROC_SERVER,
        ) {
            let _ = service.ClearHwndProps(hwnd, OBJID_CLIENT.0 as u32, 0, &[PROPID_ACC_NAME]);
        }
        if let Some(node) = NODES.with(|nodes| nodes.borrow_mut().remove(&(hwnd.0 as isize))) {
            let _ = DeleteObject(node.brush);
        }
        let _ = RemoveWindowSubclass(hwnd, Some(control_proc), 2);
        return DefSubclassProc(hwnd, message, parameter, data);
    }
    if message == WM_COMMAND || message == WM_VSCROLL || message == WM_HSCROLL {
        let root = GetAncestor(hwnd, GA_ROOT);
        return SendMessageW(root, message, parameter, data);
    }
    if message == WM_GETDLGCODE
        && [VK_RETURN.0 as usize, VK_ESCAPE.0 as usize].contains(&parameter.0)
    {
        return LRESULT(DLGC_WANTALLKEYS as isize);
    }
    if message == WM_KEYDOWN && parameter.0 == VK_RETURN.0 as usize {
        let button = NODES.with(|nodes| {
            nodes.borrow().get(&(hwnd.0 as isize)).is_some_and(|node| {
                matches!(
                    node.style.kind,
                    Kind::Button
                        | Kind::Glyph
                        | Kind::Save
                        | Kind::Danger
                        | Kind::Check
                        | Kind::Star
                        | Kind::Body
                        | Kind::Label
                )
            })
        });
        if button {
            if data.0 & (1 << 30) == 0 {
                SendMessageW(hwnd, BM_CLICK, WPARAM(0), LPARAM(0));
            }
            return LRESULT(0);
        }
    }
    if message == WM_CTLCOLOREDIT || message == WM_CTLCOLORSTATIC {
        if let Some(result) = colors(HWND(data.0 as *mut _), HDC(parameter.0 as *mut _)) {
            return result;
        }
    }
    if message == WM_KEYDOWN && parameter.0 == VK_ESCAPE.0 as usize {
        platform::enqueue(Event::Escape(GetAncestor(hwnd, GA_ROOT)));
        return LRESULT(0);
    }
    if message == WM_MOUSEWHEEL {
        platform::enqueue(Event::Scroll(
            GetAncestor(hwnd, GA_ROOT),
            GetDlgCtrlID(hwnd) as u16,
            -((parameter.0 >> 16) as i16 as i32) / 120 * 44,
        ));
        return LRESULT(0);
    }
    if message == WM_SETFOCUS && !crate::menu::tracking() {
        platform::enqueue(Event::Recent(GetAncestor(hwnd, GA_ROOT)));
    }
    if message == WM_SETFOCUS || message == WM_KILLFOCUS {
        let _ = InvalidateRect(GetAncestor(hwnd, GA_ROOT), None, false);
        let _ = InvalidateRect(GetParent(hwnd).unwrap_or_default(), None, false);
    }
    let kind = NODES.with(|nodes| {
        nodes
            .borrow()
            .get(&(hwnd.0 as isize))
            .map(|node| node.style.kind)
    });
    let native = kind.is_none() || kind == Some(Kind::Edit);
    if message == WM_KEYDOWN
        && (crate::view::DAY_BASE..crate::view::DAY_BASE + 42)
            .contains(&(GetDlgCtrlID(hwnd) as u16))
    {
        let delta = match parameter.0 as u16 {
            value if value == VK_LEFT.0 => -1,
            value if value == VK_RIGHT.0 => 1,
            value if value == VK_UP.0 => -7,
            value if value == VK_DOWN.0 => 7,
            _ => 0,
        };
        if delta != 0 {
            if let Ok(target) = GetDlgItem(
                GetParent(hwnd).unwrap_or_default(),
                GetDlgCtrlID(hwnd) + delta,
            ) {
                if IsWindowEnabled(target).as_bool() {
                    let _ = SetFocus(target);
                }
            }
            return LRESULT(0);
        }
    }
    if kind == Some(Kind::Slider) && [WM_LBUTTONDOWN, WM_MOUSEMOVE, WM_LBUTTONUP].contains(&message)
    {
        if message == WM_LBUTTONDOWN {
            let _ = SetFocus(hwnd);
            SetCapture(hwnd);
        }
        if message == WM_LBUTTONDOWN || GetCapture() == hwnd {
            let dpi = windows::Win32::UI::HiDpi::GetDpiForWindow(hwnd).max(96) as f32;
            let mut bounds = RECT::default();
            let _ = GetClientRect(hwnd, &mut bounds);
            let width = bounds.right as f32 * 96.0 / dpi;
            let horizontal = data.0 as i16 as f32 * 96.0 / dpi;
            let value = (40.0 + (horizontal - 12.0) * 58.0 / (width - 24.0).max(1.0))
                .round()
                .clamp(40.0, 98.0) as u32;
            SendMessageW(hwnd, TBM_SETPOS, WPARAM(1), LPARAM(value as isize));
            platform::enqueue(Event::Slider(
                GetAncestor(hwnd, GA_ROOT),
                GetDlgCtrlID(hwnd) as u16,
                value,
            ));
            if message == WM_LBUTTONUP {
                let _ = ReleaseCapture();
            }
            let _ = InvalidateRect(hwnd, None, false);
            return LRESULT(0);
        }
    }
    if kind == Some(Kind::Wheel) && message == WM_LBUTTONDOWN {
        let _ = SetFocus(hwnd);
        let selected = SendMessageW(hwnd, LB_GETCURSEL, WPARAM(0), LPARAM(0)).0;
        let count = SendMessageW(hwnd, LB_GETCOUNT, WPARAM(0), LPARAM(0)).0;
        let vertical = ((data.0 >> 16) as i16 as i32) * 96
            / windows::Win32::UI::HiDpi::GetDpiForWindow(hwnd).max(96) as i32;
        let value = (selected + (vertical / 30 - 1) as isize).clamp(0, (count - 1).max(0));
        SetCapture(hwnd);
        NODES.with(|nodes| {
            if let Some(node) = nodes.borrow_mut().get_mut(&(hwnd.0 as isize)) {
                node.drag = vertical;
                node.wheel_start = value;
            }
        });
        SendMessageW(hwnd, LB_SETCURSEL, WPARAM(value as usize), LPARAM(0));
        platform::enqueue(Event::Command(
            GetAncestor(hwnd, GA_ROOT),
            GetDlgCtrlID(hwnd) as u16,
            LBN_SELCHANGE as u16,
        ));
        let _ = InvalidateRect(hwnd, None, false);
        return LRESULT(0);
    }
    if kind == Some(Kind::Wheel)
        && [WM_MOUSEMOVE, WM_LBUTTONUP].contains(&message)
        && GetCapture() == hwnd
    {
        let vertical = ((data.0 >> 16) as i16 as i32) * 96
            / windows::Win32::UI::HiDpi::GetDpiForWindow(hwnd).max(96) as i32;
        let count = SendMessageW(hwnd, LB_GETCOUNT, WPARAM(0), LPARAM(0)).0;
        let value = NODES
            .with(|nodes| {
                nodes.borrow().get(&(hwnd.0 as isize)).map(|node| {
                    (node.wheel_start + ((node.drag - vertical) / 30) as isize)
                        .clamp(0, (count - 1).max(0))
                })
            })
            .unwrap_or(0);
        SendMessageW(hwnd, LB_SETCURSEL, WPARAM(value as usize), LPARAM(0));
        platform::enqueue(Event::Command(
            GetAncestor(hwnd, GA_ROOT),
            GetDlgCtrlID(hwnd) as u16,
            LBN_SELCHANGE as u16,
        ));
        if message == WM_LBUTTONUP {
            let _ = ReleaseCapture();
        }
        let _ = InvalidateRect(hwnd, None, false);
        return LRESULT(0);
    }
    if kind == Some(Kind::Body) {
        let vertical = (data.0 >> 16) as i16 as i32;
        if message == WM_LBUTTONDOWN {
            NODES.with(|nodes| {
                if let Some(node) = nodes.borrow_mut().get_mut(&(hwnd.0 as isize)) {
                    node.press_y = vertical;
                    node.body_drag = false;
                }
            });
        }
        if message == WM_MOUSEMOVE && GetCapture() == hwnd {
            NODES.with(|nodes| {
                if let Some(node) = nodes.borrow_mut().get_mut(&(hwnd.0 as isize)) {
                    node.body_drag |= (vertical - node.press_y).abs() > 4;
                }
            });
        }
        if message == WM_LBUTTONUP
            && NODES.with(|nodes| {
                nodes
                    .borrow()
                    .get(&(hwnd.0 as isize))
                    .is_some_and(|node| node.body_drag)
            })
        {
            let parent = GetParent(hwnd).unwrap_or_default();
            let mut point = POINT {
                x: data.0 as i16 as i32,
                y: vertical,
            };
            let _ = ClientToScreen(hwnd, &mut point);
            let _ = ScreenToClient(parent, &mut point);
            let target =
                ChildWindowFromPointEx(parent, point, CWP_SKIPINVISIBLE | CWP_SKIPDISABLED);
            platform::enqueue(Event::Reorder(
                GetAncestor(hwnd, GA_ROOT),
                GetDlgCtrlID(hwnd) as u16,
                GetDlgCtrlID(target) as u16,
            ));
            let _ = ReleaseCapture();
            SendMessageW(hwnd, BM_SETSTATE, WPARAM(0), LPARAM(0));
            return LRESULT(0);
        }
    }
    if message == WM_LBUTTONDOWN || message == WM_SETFOCUS {
        platform::enqueue(Event::PopupOutside(
            GetAncestor(hwnd, GA_ROOT),
            GetDlgCtrlID(hwnd) as u16,
        ));
    }
    if !native && message == WM_PAINT {
        let mut paint_struct = PAINTSTRUCT::default();
        let _ = BeginPaint(hwnd, &mut paint_struct);
        let node = NODES.with(|nodes| nodes.borrow_mut().remove(&(hwnd.0 as isize)));
        let result = if let Some(mut node) = node {
            let result = paint(hwnd, &mut node);
            NODES.with(|nodes| nodes.borrow_mut().insert(hwnd.0 as isize, node));
            result
        } else {
            Ok(())
        };
        let _ = EndPaint(hwnd, &paint_struct);
        if let Err(error) = result {
            platform::enqueue(Event::ControlError(
                GetAncestor(hwnd, GA_ROOT),
                error.to_string(),
            ));
        }
        return LRESULT(0);
    }
    if !native && message == WM_ERASEBKGND {
        return LRESULT(1);
    }
    if [
        WM_MOUSEMOVE,
        WM_MOUSELEAVE,
        WM_LBUTTONDOWN,
        WM_LBUTTONUP,
        WM_SETFOCUS,
        WM_KILLFOCUS,
    ]
    .contains(&message)
    {
        if message == WM_MOUSEMOVE {
            let mut track = TRACKMOUSEEVENT {
                cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: hwnd,
                ..Default::default()
            };
            let _ = TrackMouseEvent(&mut track);
        }
        NODES.with(|nodes| {
            if let Some(node) = nodes.borrow_mut().get_mut(&(hwnd.0 as isize)) {
                match message {
                    WM_MOUSEMOVE => {
                        node.hover = true;
                    }
                    WM_MOUSELEAVE => node.hover = false,
                    WM_LBUTTONDOWN => node.down = true,
                    WM_LBUTTONUP => node.down = false,
                    _ => {}
                }
                let _ = InvalidateRect(hwnd, None, false);
            }
        });
    }
    if kind == Some(Kind::Scroll) && [WM_LBUTTONDOWN, WM_MOUSEMOVE, WM_LBUTTONUP].contains(&message)
    {
        if message == WM_LBUTTONDOWN {
            SetCapture(hwnd);
        }
        if message == WM_LBUTTONUP {
            let _ = ReleaseCapture();
        }
        let info = scroll_info(hwnd);
        let position = ((data.0 >> 16) as i16 as i32) * 96
            / windows::Win32::UI::HiDpi::GetDpiForWindow(hwnd).max(96) as i32;
        let mut destination = None;
        NODES.with(|nodes| {
            if let Some(node) = nodes.borrow_mut().get_mut(&(hwnd.0 as isize)) {
                if let Some((top, length)) =
                    style::thumb(info.nPage as i32, info.nMax + 1, info.nPos)
                {
                    if message == WM_LBUTTONDOWN {
                        node.drag = if position >= top && position < top + length {
                            position - top
                        } else {
                            length / 2
                        };
                    }
                    if (message == WM_MOUSEMOVE || message == WM_LBUTTONDOWN) && node.drag >= 0 {
                        destination = Some(
                            ((position - node.drag) * (info.nMax + 1 - info.nPage as i32)
                                / (info.nPage as i32 - length).max(1))
                            .clamp(0, info.nMax + 1 - info.nPage as i32),
                        );
                    }
                    if message == WM_LBUTTONUP {
                        node.drag = -1;
                    }
                }
            }
        });
        if let Some(destination) = destination {
            platform::enqueue(Event::ScrollTo(
                GetAncestor(hwnd, GA_ROOT),
                GetDlgCtrlID(hwnd) as u16,
                destination,
            ));
        }
        return LRESULT(0);
    }
    DefSubclassProc(hwnd, message, parameter, data)
}
