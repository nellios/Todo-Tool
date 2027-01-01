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
thread_local! { static TRACKING: Cell<bool> = const { Cell::new(false) }; }
pub fn tracking() -> bool {
    TRACKING.with(Cell::get)
}
struct Tracking;
impl Drop for Tracking {
    fn drop(&mut self) {
        TRACKING.with(|tracking| tracking.set(false));
    }
}
thread_local! { static TRACE: Cell<MenuTrace> = const { Cell::new(MenuTrace { entered: 0, initialized: 0, exited: 0, draws: 0, cancelled_by_timer: 0 }) }; }
thread_local! { static AUTOMATION: Cell<Option<SmokeAction>> = const { Cell::new(None) }; }

#[derive(Clone, Copy, Default, Debug, serde::Serialize)]
pub struct MenuTrace {
    pub entered: u32,
    pub initialized: u32,
    pub exited: u32,
    pub draws: u32,
    pub cancelled_by_timer: u32,
}
#[derive(Clone, Copy)]
enum SmokeAction {
    Cancel,
    Select { position: usize, posted: bool },
}
#[derive(Clone, Copy, PartialEq)]
enum MenuKind {
    Tray,
    Overflow,
}
pub struct Menu {
    pub handle: HMENU,
    kind: MenuKind,
}
pub struct MenuOutcome {
    pub command: u32,
    pub trace: MenuTrace,
    pub owner_draw: bool,
}

pub const COMMANDS: &[(usize, &str)] = &[
    (1, "显示全部"),
    (2, "隐藏全部"),
    (0, ""),
    (3, "新建卡片"),
    (4, "卡片设置"),
    (0, ""),
    (5, "退出"),
];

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

pub fn observe_message(message: u32) {
    TRACE.with(|trace| {
        let mut value = trace.get();
        match message {
            WM_ENTERMENULOOP => value.entered += 1,
            WM_INITMENUPOPUP => value.initialized += 1,
            WM_EXITMENULOOP => value.exited += 1,
            _ => {}
        }
        trace.set(value);
    });
}

pub(super) fn arm_smoke_selection(position: usize) {
    AUTOMATION.with(|action| {
        action.set(Some(SmokeAction::Select {
            position,
            posted: false,
        }))
    });
}

pub fn smoke_timer(_owner: HWND) {
    let action = AUTOMATION.with(Cell::get);
    unsafe {
        if let Some(SmokeAction::Select {
            position,
            posted: false,
        }) = action
        {
            AUTOMATION.with(|action| {
                action.set(Some(SmokeAction::Select {
                    position,
                    posted: true,
                }))
            });
            let mut popup = HWND::default();
            let _ = EnumThreadWindows(
                windows::Win32::System::Threading::GetCurrentThreadId(),
                Some(find_menu_window),
                LPARAM(&mut popup as *mut _ as isize),
            );
            let _ = PostMessageW(popup, WM_CHAR, WPARAM('~' as usize), LPARAM(0));
        } else if action.is_some() && EndMenu().is_ok() {
            TRACE.with(|trace| {
                let mut value = trace.get();
                value.cancelled_by_timer += 1;
                trace.set(value);
            });
        }
    }
}

pub fn smoke_menu_char() -> Option<LRESULT> {
    match AUTOMATION.with(Cell::get) {
        Some(SmokeAction::Select {
            position,
            posted: true,
        }) => Some(LRESULT(((MNC_EXECUTE as usize) << 16 | position) as isize)),
        _ => None,
    }
}

unsafe extern "system" fn find_menu_window(hwnd: HWND, data: LPARAM) -> BOOL {
    let mut class = [0_u16; 32];
    let length = GetClassNameW(hwnd, &mut class) as usize;
    if class[..length] == [35, 51, 50, 55, 54, 56] && IsWindowVisible(hwnd).as_bool() {
        *(data.0 as *mut HWND) = hwnd;
        return false.into();
    }
    true.into()
}

struct SmokeTimer(HWND);
impl Drop for SmokeTimer {
    fn drop(&mut self) {
        unsafe {
            let _ = KillTimer(self.0, 2);
        }
        AUTOMATION.with(|action| action.set(None));
    }
}

impl Menu {
    pub fn tray() -> windows::core::Result<Self> {
        unsafe {
            let menu = Self {
                handle: CreatePopupMenu()?,
                kind: MenuKind::Tray,
            };
            for &(id, name) in COMMANDS {
                let name = wide(name);
                AppendMenuW(
                    menu.handle,
                    if id == 0 { MF_SEPARATOR } else { MF_STRING },
                    id,
                    PCWSTR(name.as_ptr()),
                )?;
            }
            Ok(menu)
        }
    }
    pub fn overflow(entries: &[(usize, String)]) -> windows::core::Result<Self> {
        unsafe {
            let menu = Self {
                handle: CreatePopupMenu()?,
                kind: MenuKind::Overflow,
            };
            for (id, name) in entries {
                let name = wide(name);
                AppendMenuW(menu.handle, MF_STRING, *id, PCWSTR(name.as_ptr()))?;
            }
            Ok(menu)
        }
    }
    pub fn smoke_show(&self, owner: HWND, dark: bool) -> Result<MenuOutcome, String> {
        AUTOMATION.with(|action| action.set(Some(SmokeAction::Cancel)));
        let outcome = self.show(owner, dark)?;
        if outcome.command != 0
            || outcome.trace.cancelled_by_timer != 1
            || outcome.owner_draw && outcome.trace.draws < COMMANDS.len() as u32
        {
            return Err("smoke 菜单绘制或关闭证据不足".into());
        }
        Ok(outcome)
    }
    pub fn smoke_select(
        &self,
        owner: HWND,
        dark: bool,
        position: usize,
    ) -> Result<MenuOutcome, String> {
        arm_smoke_selection(position);
        self.show(owner, dark)
    }
    pub fn show(&self, owner: HWND, dark: bool) -> Result<MenuOutcome, String> {
        TRACKING.with(|tracking| tracking.set(true));
        let _tracking = Tracking;
        unsafe {
            APPEARANCE.with(|appearance| appearance.set((dark, GetDpiForWindow(owner).max(96))));
            let owner_draw = self.kind == MenuKind::Tray && !high_contrast();
            if self.kind == MenuKind::Tray {
                for (position, &(id, name)) in COMMANDS.iter().enumerate() {
                    let mut name = wide(name);
                    let info = MENUITEMINFOW {
                        cbSize: std::mem::size_of::<MENUITEMINFOW>() as u32,
                        fMask: MIIM_FTYPE | MIIM_DATA | MIIM_STRING,
                        fType: if id == 0 { MFT_SEPARATOR } else { MFT_STRING }
                            | if owner_draw {
                                MFT_OWNERDRAW
                            } else {
                                MFT_STRING
                            },
                        dwItemData: id,
                        dwTypeData: PWSTR(name.as_mut_ptr()),
                        ..Default::default()
                    };
                    SetMenuItemInfoW(self.handle, position as u32, true, &info)
                        .map_err(|error| error.to_string())?;
                }
            }
            let cursor = crate::platform::cursor_position()?;
            let _ = SetForegroundWindow(owner);
            TRACE.with(|trace| trace.set(MenuTrace::default()));
            let _timer = if AUTOMATION.with(Cell::get).is_some() {
                if SetTimer(owner, 2, 120, None) == 0 {
                    return Err("smoke 菜单计时器创建失败".into());
                }
                Some(SmokeTimer(owner))
            } else {
                None
            };
            let selected = if crate::smoke::take_fault(crate::smoke::Fault::Menu) {
                0
            } else {
                TrackPopupMenu(
                    self.handle,
                    TPM_RETURNCMD | TPM_RIGHTBUTTON,
                    cursor.x,
                    cursor.y,
                    0,
                    owner,
                    None,
                )
                .0 as u32
            };
            let trace = TRACE.with(Cell::get);
            let _ = PostMessageW(owner, WM_NULL, WPARAM(0), LPARAM(0));
            if trace.entered != 1 || trace.initialized != 1 || trace.exited != 1 {
                return Err("菜单生命周期未完成：未证明显示并正常退出".into());
            }
            Ok(MenuOutcome {
                command: selected,
                trace,
                owner_draw,
            })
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
    TRACE.with(|trace| {
        let mut value = trace.get();
        value.draws = value.draws.saturating_add(1);
        trace.set(value);
    });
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
            let _ = DestroyMenu(self.handle);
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
