use crate::platform::wide;
use std::cell::Cell;
use windows::{
    core::{w, PCWSTR, PWSTR},
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        UI::{Accessibility::*, Controls::*, HiDpi::*, Shell::*, WindowsAndMessaging::*},
    },
};

thread_local! { static APPEARANCE: Cell<(bool, u32)> = const { Cell::new((false, 96)) }; }
thread_local! { static DRAW_COUNT: Cell<u32> = const { Cell::new(0) }; }

pub const COMMANDS: &[(usize, &str)] = &[
    (1, "显示全部"),
    (2, "隐藏全部"),
    (0, ""),
    (3, "新建卡片"),
    (4, "卡片设置"),
    (0, ""),
    (5, "退出"),
];
pub struct Menu(pub HMENU);
pub fn high_contrast() -> bool {
    unsafe {
        let mut contrast = HIGHCONTRASTW {
            cbSize: std::mem::size_of::<HIGHCONTRASTW>() as u32,
            ..Default::default()
        };
        SystemParametersInfoW(
            SPI_GETHIGHCONTRAST,
            contrast.cbSize,
            Some(&mut contrast as *mut _ as _),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS::default(),
        )
        .is_err()
            || contrast.dwFlags.0 & HCF_HIGHCONTRASTON.0 != 0
    }
}
impl Menu {
    pub fn smoke_show(&self, owner: HWND, dark: bool) -> windows::core::Result<(u32, u32)> {
        DRAW_COUNT.with(|count| count.set(0));
        unsafe {
            if SetTimer(owner, 2, 200, None) == 0 {
                return Err(windows::core::Error::from_win32());
            }
            let command = self.show(owner, dark);
            let _ = KillTimer(owner, 2);
            Ok((command, DRAW_COUNT.with(Cell::get)))
        }
    }
    pub fn new() -> windows::core::Result<Self> {
        unsafe {
            let menu = Self(CreatePopupMenu()?);
            for &(id, name) in COMMANDS {
                let name = wide(name);
                AppendMenuW(
                    menu.0,
                    if id == 0 { MF_SEPARATOR } else { MF_STRING },
                    id,
                    PCWSTR(name.as_ptr()),
                )?;
            }
            Ok(menu)
        }
    }
    pub fn show(&self, owner: HWND, dark: bool) -> u32 {
        unsafe {
            let dpi = GetDpiForWindow(owner).max(96);
            APPEARANCE.with(|appearance| appearance.set((dark, dpi)));
            let high_contrast = high_contrast();
            if !high_contrast && GetMenuItemCount(self.0) == 7 {
                for (position, &(id, name)) in COMMANDS.iter().enumerate() {
                    let mut name = wide(name);
                    let info = MENUITEMINFOW {
                        cbSize: std::mem::size_of::<MENUITEMINFOW>() as u32,
                        fMask: MIIM_FTYPE | MIIM_DATA | MIIM_STRING,
                        fType: if id == 0 {
                            MFT_SEPARATOR | MFT_OWNERDRAW
                        } else {
                            MFT_OWNERDRAW
                        },
                        dwItemData: id,
                        dwTypeData: PWSTR(name.as_mut_ptr()),
                        ..Default::default()
                    };
                    let _ = SetMenuItemInfoW(self.0, position as u32, true, &info);
                }
            }
            let mut cursor = POINT::default();
            let _ = GetCursorPos(&mut cursor);
            let _ = SetForegroundWindow(owner);
            let selected = TrackPopupMenu(
                self.0,
                TPM_RETURNCMD | TPM_RIGHTBUTTON,
                cursor.x,
                cursor.y,
                0,
                owner,
                None,
            );
            let _ = PostMessageW(owner, WM_NULL, WPARAM(0), LPARAM(0));
            selected.0 as u32
        }
    }
}

pub unsafe fn draw_message(_hwnd: HWND, message: u32, data: LPARAM) -> Option<LRESULT> {
    if data.0 == 0 {
        return None;
    }
    let (dark, dpi) = APPEARANCE.with(Cell::get);
    let scale = |value| crate::docking::pixels(value, dpi);
    if message == WM_MEASUREITEM {
        let measure = &mut *(data.0 as *mut MEASUREITEMSTRUCT);
        if measure.CtlType != ODT_MENU {
            return None;
        }
        measure.itemWidth = scale(180) as u32;
        measure.itemHeight = scale(if measure.itemData == 0 { 8 } else { 32 }) as u32;
        return Some(LRESULT(1));
    }
    if message != WM_DRAWITEM {
        return None;
    }
    let draw = &*(data.0 as *const DRAWITEMSTRUCT);
    if draw.CtlType != ODT_MENU {
        return None;
    }
    DRAW_COUNT.with(|count| count.set(count.get().saturating_add(1)));
    let background = if dark {
        COLORREF(0x002b2b2b)
    } else {
        COLORREF(0x00f9f9f9)
    };
    let brush = CreateSolidBrush(background);
    FillRect(draw.hDC, &draw.rcItem, brush);
    let _ = DeleteObject(brush);
    if draw.itemData == 0 {
        let line = CreateSolidBrush(if dark {
            COLORREF(0x00454545)
        } else {
            COLORREF(0x00d8d8d8)
        });
        let middle = (draw.rcItem.top + draw.rcItem.bottom) / 2;
        FillRect(
            draw.hDC,
            &RECT {
                left: draw.rcItem.left + scale(14),
                top: middle,
                right: draw.rcItem.right - scale(14),
                bottom: middle + 1,
            },
            line,
        );
        let _ = DeleteObject(line);
        return Some(LRESULT(1));
    }
    if draw.itemState.0 & ODS_SELECTED.0 != 0 {
        let hover = CreateSolidBrush(if dark {
            COLORREF(0x003d3d3d)
        } else {
            COLORREF(0x00eeeeee)
        });
        let previous_brush = SelectObject(draw.hDC, hover);
        let previous_pen = SelectObject(draw.hDC, GetStockObject(NULL_PEN));
        let _ = RoundRect(
            draw.hDC,
            draw.rcItem.left + scale(6),
            draw.rcItem.top + scale(2),
            draw.rcItem.right - scale(6),
            draw.rcItem.bottom - scale(2),
            scale(8),
            scale(8),
        );
        SelectObject(draw.hDC, previous_pen);
        SelectObject(draw.hDC, previous_brush);
        let _ = DeleteObject(hover);
    }
    let name = COMMANDS
        .iter()
        .find(|&&(id, _)| id == draw.itemData)
        .map(|&(_, name)| name)
        .unwrap_or("");
    let mut text = wide(name);
    let font = CreateFontW(
        -scale(14),
        0,
        0,
        0,
        FW_NORMAL.0 as i32,
        0,
        0,
        0,
        DEFAULT_CHARSET.0 as u32,
        0,
        0,
        CLEARTYPE_QUALITY.0 as u32,
        0,
        w!("Microsoft YaHei UI"),
    );
    let previous_font = SelectObject(draw.hDC, font);
    let previous_mode = SetBkMode(draw.hDC, TRANSPARENT);
    let disabled = draw.itemState.0 & ODS_DISABLED.0 != 0;
    let previous_color = SetTextColor(
        draw.hDC,
        if disabled {
            COLORREF(0x009c9c9c)
        } else if dark {
            COLORREF(0x00f5f5f5)
        } else {
            COLORREF(0x001a1a1a)
        },
    );
    let mut bounds = draw.rcItem;
    bounds.left += scale(14);
    bounds.right -= scale(14);
    DrawTextW(
        draw.hDC,
        &mut text,
        &mut bounds,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
    );
    SetTextColor(draw.hDC, previous_color);
    SetBkMode(draw.hDC, BACKGROUND_MODE(previous_mode as u32));
    SelectObject(draw.hDC, previous_font);
    let _ = DeleteObject(font);
    Some(LRESULT(1))
}
impl Drop for Menu {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyMenu(self.0);
        }
    }
}

pub struct Tray {
    data: NOTIFYICONDATAW,
    added: bool,
}
impl Tray {
    pub fn new(owner: HWND) -> windows::core::Result<Self> {
        unsafe {
            let mut data = NOTIFYICONDATAW {
                cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: owner,
                uID: 0x5255,
                uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
                uCallbackMessage: WM_APP + 10,
                hIcon: LoadIconW(None, IDI_APPLICATION)?,
                ..Default::default()
            };
            let tip = wide("Todo Rust · 隔离原型");
            data.szTip[..tip.len()].copy_from_slice(&tip);
            if !Shell_NotifyIconW(NIM_ADD, &data).as_bool() {
                return Err(windows::core::Error::from_win32());
            }
            data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
            let _ = Shell_NotifyIconW(NIM_SETVERSION, &data);
            Ok(Self { data, added: true })
        }
    }
}
impl Drop for Tray {
    fn drop(&mut self) {
        if self.added {
            unsafe {
                let _ = Shell_NotifyIconW(NIM_DELETE, &self.data);
            }
        }
    }
}

pub fn show_error(message: &str) {
    let message = wide(message);
    unsafe {
        MessageBoxW(
            None,
            PCWSTR(message.as_ptr()),
            w!("Todo Rust 原型"),
            MB_OK | MB_ICONERROR,
        );
    }
}
