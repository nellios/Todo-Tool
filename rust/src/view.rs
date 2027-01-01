use crate::{
    controls::{self, Kind, Style},
    deadline,
    docking::{self, Edge, HoverDelay},
    domain::Card,
    drawing::Text,
    input, platform,
    render::Renderer,
    style::{Layout, Palette},
};
use windows::{
    core::{w, PCWSTR},
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::LibraryLoader::*,
        UI::{Controls::*, HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
};
pub const QUICK: u16 = 100;
pub const LIST: u16 = 101;
pub const DRAWER: u16 = 105;
pub const SAVE: u16 = 106;
pub const CANCEL: u16 = 107;
pub const MENU: u16 = 108;
pub const NEW: u16 = 109;
pub const DARK: u16 = 110;
pub const ALPHA: u16 = 111;
pub const EFFECTS: u16 = 112;
pub const LICENSES: u16 = 113;
pub const LEFT: u16 = 114;
pub const RIGHT: u16 = 115;
pub const TOP: u16 = 116;
pub const PROGRESS: u16 = 117;
pub const PIN: u16 = 118;
pub const BELL: u16 = 119;
pub const ADD: u16 = 120;
pub const COMPLETED: u16 = 121;
pub const MODE: u16 = 122;
pub const REMOVE: u16 = 123;
pub const UNDO: u16 = 124;
pub const DATE: u16 = 125;
pub const DATE_BUTTON: u16 = 126;
pub const TIME: u16 = 127;
pub const CLOCK: u16 = 128;
pub const REMINDER: u16 = 129;
pub const PREVIEW: u16 = 130;
pub const ICON: u16 = 131;
pub const TONE: u16 = 132;
pub const AUTO: u16 = 133;
pub const SHOW_PROGRESS: u16 = 134;
pub const FORM: u16 = 135;
pub const SCROLL: u16 = 136;
pub const FORM_SCROLL: u16 = 137;
pub const PERCENT: u16 = 138;
pub const DISPLAY: u16 = 139;
pub const STARTUP: u16 = 140;
pub const COLLAPSE: u16 = 141;
pub const CALENDAR: u16 = 160;
pub const WHEEL: u16 = 161;
pub const HOURS: u16 = 162;
pub const MINUTES: u16 = 163;
pub const MONTH_PREV: u16 = 164;
pub const MONTH_NEXT: u16 = 165;
pub const MONTH_LABEL: u16 = 166;
pub const DAY_BASE: u16 = 3000;
pub const ROW_BASE: u16 = 4000;
pub const MAIN_CONTROLS: [u16; 9] = [QUICK, LIST, MENU, NEW, PIN, BELL, ADD, COMPLETED, MODE];
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum DrawerMode {
    Task(usize),
    NewTask,
    Card,
    NewCard,
}
#[derive(Clone, Copy, PartialEq)]
enum Group {
    Main,
    Drawer,
    Task,
    Settings,
    Calendar,
    Wheel,
    Row,
}
struct Control {
    hwnd: HWND,
    id: u16,
    bounds: [i32; 4],
    group: Group,
    style: Style,
}
pub struct View {
    pub hwnd: HWND,
    controls: Vec<Control>,
    font: HFONT,
    pub renderer: Renderer,
    pub drawer: Option<DrawerMode>,
    pub effects: bool,
    pub(crate) edge: Edge,
    pub folded: bool,
    pub hidden: bool,
    pub(crate) expanded_rect: RECT,
    pub(crate) hide: HoverDelay,
    pub(crate) open: HoverDelay,
    pub(crate) overflow: Vec<usize>,
    pub staged: Card,
    pub reminder: usize,
    pub wheel_open: bool,
    pub calendar_open: bool,
    pub month: (u16, u16),
    pub calendar_level: u8,
    pub calendar_dates: Vec<(u16, u16, u16)>,
    pub list_offset: i32,
    pub form_offset: i32,
    pub list_content: i32,
    pub form_content: i32,
    pub selected: Option<usize>,
    pub error: String,
    pub storage_error: bool,
    pub preview: String,
    pub removed: Vec<(usize, crate::domain::Entry)>,
    size: (i32, i32),
    pub layout_spec: Layout,
    pub motion: Option<(std::time::Instant, bool)>,
    pub drawer_started: Option<std::time::Instant>,
    pub hovered: bool,
}
impl View {
    pub fn create(index: usize, card: &Card) -> Result<Self, String> {
        let hwnd = platform::create_window(index)?;
        let mut view = Self {
            hwnd,
            controls: Vec::new(),
            font: HFONT::default(),
            renderer: Renderer::new().map_err(|error| error.to_string())?,
            drawer: None,
            effects: card.effects,
            edge: Edge::None,
            folded: false,
            hidden: false,
            expanded_rect: RECT::default(),
            hide: HoverDelay::default(),
            open: HoverDelay::default(),
            overflow: Vec::new(),
            staged: card.clone(),
            reminder: 0,
            wheel_open: false,
            calendar_open: false,
            month: {
                let now = deadline::today();
                (now.0, now.1)
            },
            calendar_dates: Vec::new(),
            calendar_level: 0,
            list_offset: 0,
            form_offset: 0,
            list_content: 0,
            form_content: 0,
            selected: None,
            error: String::new(),
            storage_error: false,
            preview: String::new(),
            removed: Vec::new(),
            size: (0, 0),
            layout_spec: Layout::new(354, 464),
            motion: None,
            drawer_started: None,
            hovered: false,
        };
        unsafe {
            InitCommonControlsEx(&INITCOMMONCONTROLSEX {
                dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
                dwICC: ICC_BAR_CLASSES,
            })
            .ok()
            .map_err(|error| error.to_string())?;
        }
        view.add(
            LIST,
            "待办列表",
            Kind::Panel,
            Group::Main,
            [17, 62, 320, 304],
            None,
        )?;
        view.add(
            FORM,
            "表单",
            Kind::Panel,
            Group::Drawer,
            [16, 89, 322, 316],
            None,
        )?;
        view.add(
            CALENDAR,
            "选择日期",
            Kind::Panel,
            Group::Calendar,
            [45, 130, 280, 258],
            None,
        )?;
        view.add(
            WHEEL,
            "时间滚轴",
            Kind::Panel,
            Group::Wheel,
            [160, 178, 176, 112],
            None,
        )?;
        for (id, name, kind, group, bounds) in [
            (
                QUICK,
                "添加待办",
                Kind::Edit,
                Group::Main,
                [54, 388, 242, 24],
            ),
            (
                MENU,
                "卡片设置",
                Kind::Glyph,
                Group::Main,
                [307, 17, 30, 30],
            ),
            (NEW, "新建卡片", Kind::Glyph, Group::Main, [247, 17, 30, 30]),
            (PIN, "悬浮置顶", Kind::Glyph, Group::Main, [277, 17, 30, 30]),
            (ADD, "添加", Kind::Glyph, Group::Main, [21, 382, 30, 32]),
            (
                BELL,
                "截止时间与提醒",
                Kind::Glyph,
                Group::Main,
                [303, 382, 30, 32],
            ),
            (
                COMPLETED,
                "已完成 0",
                Kind::Label,
                Group::Main,
                [17, 425, 130, 28],
            ),
            (
                MODE,
                "悬浮置顶",
                Kind::Label,
                Group::Main,
                [243, 425, 94, 28],
            ),
            (UNDO, "撤销", Kind::Label, Group::Main, [151, 425, 60, 28]),
            (DRAWER, "名称", Kind::Edit, Group::Drawer, [80, 0, 220, 36]),
            (SAVE, "保存", Kind::Save, Group::Drawer, [269, 418, 68, 34]),
            (
                CANCEL,
                "取消",
                Kind::Button,
                Group::Drawer,
                [190, 418, 68, 34],
            ),
            (REMOVE, "删除", Kind::Danger, Group::Task, [16, 418, 68, 34]),
            (
                COLLAPSE,
                "收起",
                Kind::Glyph,
                Group::Drawer,
                [307, 49, 30, 30],
            ),
            (
                DATE,
                "可选，留空不设截止",
                Kind::Edit,
                Group::Task,
                [80, 45, 181, 36],
            ),
            (
                DATE_BUTTON,
                "选择日期",
                Kind::Glyph,
                Group::Task,
                [266, 47, 30, 32],
            ),
            (
                TIME,
                "时间 HH:mm",
                Kind::Edit,
                Group::Task,
                [80, 91, 181, 36],
            ),
            (
                CLOCK,
                "切换时间滚轴",
                Kind::Glyph,
                Group::Task,
                [266, 93, 30, 32],
            ),
            (
                REMINDER,
                "不提醒",
                Kind::Button,
                Group::Task,
                [80, 137, 220, 36],
            ),
            (
                PREVIEW,
                "预览",
                Kind::Button,
                Group::Task,
                [80, 183, 220, 34],
            ),
            (
                DISPLAY,
                "悬浮置顶",
                Kind::Button,
                Group::Settings,
                [80, 44, 220, 36],
            ),
            (
                ICON,
                "清单",
                Kind::Button,
                Group::Settings,
                [80, 88, 220, 36],
            ),
            (
                DARK,
                "浅色",
                Kind::Button,
                Group::Settings,
                [80, 132, 220, 36],
            ),
            (
                TONE,
                "海蓝",
                Kind::Button,
                Group::Settings,
                [80, 176, 220, 36],
            ),
            (
                PROGRESS,
                "图标＋进度条",
                Kind::Button,
                Group::Settings,
                [80, 220, 220, 36],
            ),
            (
                ALPHA,
                "不透明度",
                Kind::Slider,
                Group::Settings,
                [80, 264, 170, 32],
            ),
            (
                PERCENT,
                "75%",
                Kind::Label,
                Group::Settings,
                [258, 264, 42, 32],
            ),
            (
                AUTO,
                "贴边后自动隐藏",
                Kind::Button,
                Group::Settings,
                [0, 308, 300, 32],
            ),
            (
                SHOW_PROGRESS,
                "贴边显示进度",
                Kind::Button,
                Group::Settings,
                [0, 348, 300, 32],
            ),
            (
                STARTUP,
                "登录 Windows 时启动（暂不支持）",
                Kind::Label,
                Group::Settings,
                [0, 388, 300, 32],
            ),
            (
                EFFECTS,
                "系统背景材质",
                Kind::Button,
                Group::Settings,
                [0, 428, 300, 32],
            ),
            (
                LICENSES,
                "第三方许可",
                Kind::Button,
                Group::Settings,
                [0, 468, 300, 32],
            ),
            (
                LEFT,
                "贴左边",
                Kind::Button,
                Group::Settings,
                [0, 508, 94, 32],
            ),
            (
                RIGHT,
                "贴右边",
                Kind::Button,
                Group::Settings,
                [102, 508, 94, 32],
            ),
            (
                TOP,
                "贴上边",
                Kind::Button,
                Group::Settings,
                [204, 508, 96, 32],
            ),
            (
                SCROLL,
                "待办滚动条",
                Kind::Scroll,
                Group::Main,
                [325, 62, 12, 304],
            ),
            (
                FORM_SCROLL,
                "表单滚动条",
                Kind::Scroll,
                Group::Drawer,
                [326, 89, 12, 316],
            ),
        ] {
            let parent = if [
                DRAWER,
                DATE,
                DATE_BUTTON,
                TIME,
                CLOCK,
                REMINDER,
                PREVIEW,
                DISPLAY,
                ICON,
                DARK,
                TONE,
                PROGRESS,
                ALPHA,
                PERCENT,
                AUTO,
                SHOW_PROGRESS,
                STARTUP,
                EFFECTS,
                LICENSES,
                LEFT,
                RIGHT,
                TOP,
            ]
            .contains(&id)
            {
                Some(FORM)
            } else {
                None
            };
            view.add(id, name, kind, group, bounds, parent)?;
        }
        for (id, name, top, group) in [
            (200, "名称", 0, Group::Drawer),
            (201, "截止日期", 45, Group::Task),
            (202, "时间", 91, Group::Task),
            (203, "提醒", 137, Group::Task),
            (204, "展示模式", 44, Group::Settings),
            (205, "图标", 88, Group::Settings),
            (206, "主题", 132, Group::Settings),
            (207, "强调色", 176, Group::Settings),
            (208, "吸边样式", 220, Group::Settings),
            (209, "不透明度", 264, Group::Settings),
            (210, "", 225, Group::Task),
        ] {
            view.add(
                id,
                name,
                Kind::Label,
                group,
                [
                    0,
                    top,
                    if id == 210 { 300 } else { 80 },
                    if id == 210 { 70 } else { 36 },
                ],
                Some(FORM),
            )?;
        }
        view.add(
            MONTH_PREV,
            "上月",
            Kind::Glyph,
            Group::Calendar,
            [8, 6, 32, 32],
            Some(CALENDAR),
        )?;
        view.add(
            MONTH_NEXT,
            "下月",
            Kind::Glyph,
            Group::Calendar,
            [240, 6, 32, 32],
            Some(CALENDAR),
        )?;
        view.add(
            MONTH_LABEL,
            "",
            Kind::Button,
            Group::Calendar,
            [68, 6, 160, 32],
            Some(CALENDAR),
        )?;
        for (column, day) in ["日", "一", "二", "三", "四", "五", "六"]
            .iter()
            .enumerate()
        {
            view.add(
                220 + column as u16,
                day,
                Kind::Label,
                Group::Calendar,
                [10 + column as i32 * 38, 40, 36, 22],
                Some(CALENDAR),
            )?;
        }
        for index in 0..42 {
            view.add(
                DAY_BASE + index,
                "",
                Kind::Button,
                Group::Calendar,
                [
                    8 + (index as i32 % 7) * 38,
                    66 + (index as i32 / 7) * 30,
                    36,
                    28,
                ],
                Some(CALENDAR),
            )?;
        }
        view.add(
            HOURS,
            "小时",
            Kind::Wheel,
            Group::Wheel,
            [10, 11, 64, 90],
            Some(WHEEL),
        )?;
        view.add(
            MINUTES,
            "分钟",
            Kind::Wheel,
            Group::Wheel,
            [102, 11, 64, 90],
            Some(WHEEL),
        )?;
        for id in [QUICK, DRAWER, DATE, TIME] {
            input::attach(view.control(id))?;
        }
        for id in [QUICK, DRAWER] {
            unsafe {
                SendMessageW(view.control(id), EM_SETLIMITTEXT, WPARAM(60), LPARAM(0));
            }
        }
        unsafe {
            SendMessageW(view.control(TIME), EM_SETLIMITTEXT, WPARAM(5), LPARAM(0));
            SendMessageW(
                view.control(ALPHA),
                TBM_SETRANGE,
                WPARAM(1),
                LPARAM(40 | (98 << 16)),
            );
            SendMessageW(view.control(ALPHA), TBM_SETLINESIZE, WPARAM(0), LPARAM(1));
            SendMessageW(view.control(ALPHA), TBM_SETPAGESIZE, WPARAM(0), LPARAM(5));
            EnableWindow(view.control(DISPLAY), false).ok().ok();
            EnableWindow(view.control(STARTUP), false).ok().ok();
        }
        let dpi = unsafe { GetDpiForWindow(hwnd) }.max(96);
        unsafe {
            SetWindowPos(
                hwnd,
                None,
                0,
                0,
                docking::pixels(354, dpi),
                docking::pixels(464, dpi),
                SWP_NOMOVE | SWP_NOACTIVATE | SWP_NOZORDER,
            )
            .map_err(|error| error.to_string())?;
        }
        view.sync(card)?;
        view.renderer.appearance(hwnd, card, card.effects);
        for id in [PIN, MODE] {
            unsafe {
                let _ = EnableWindow(view.control(id), false);
            }
            controls::name(view.control(id), "悬浮置顶；仅桌面模式暂不支持")?;
        }
        unsafe {
            SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            )
            .map_err(|error| error.to_string())?;
        }
        unsafe {
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        }
        Ok(view)
    }
    fn add(
        &mut self,
        id: u16,
        name: &str,
        kind: Kind,
        group: Group,
        bounds: [i32; 4],
        parent: Option<u16>,
    ) -> Result<(), String> {
        let parent = parent.map(|id| self.control(id)).unwrap_or(self.hwnd);
        let class = match kind {
            Kind::Edit => w!("EDIT"),
            Kind::Slider => TRACKBAR_CLASSW,
            Kind::Scroll => w!("SCROLLBAR"),
            Kind::Panel => w!("STATIC"),
            Kind::Wheel => w!("LISTBOX"),
            _ => w!("BUTTON"),
        };
        let extra = match kind {
            Kind::Edit => WINDOW_STYLE(ES_AUTOHSCROLL as u32),
            Kind::Slider => WINDOW_STYLE(TBS_NOTICKS),
            Kind::Scroll => WINDOW_STYLE(SBS_VERT as u32),
            Kind::Check | Kind::Star => WINDOW_STYLE(BS_AUTOCHECKBOX as u32),
            Kind::Wheel => WINDOW_STYLE(LBS_NOTIFY as u32),
            _ => WINDOW_STYLE::default(),
        };
        let title = platform::wide(if kind == Kind::Edit { "" } else { name });
        let tabstop = if !matches!(kind, Kind::Label | Kind::Panel)
            || [UNDO, COMPLETED, MODE].contains(&id)
        {
            WS_TABSTOP
        } else {
            WINDOW_STYLE::default()
        };
        let hwnd = unsafe {
            CreateWindowExW(
                if kind == Kind::Panel {
                    WS_EX_CONTROLPARENT
                } else {
                    WINDOW_EX_STYLE::default()
                },
                class,
                PCWSTR(title.as_ptr()),
                WS_CHILD | tabstop | WS_CLIPCHILDREN | extra,
                0,
                0,
                1,
                1,
                parent,
                HMENU(id as usize as *mut _),
                GetModuleHandleW(None).map_err(|error| error.to_string())?,
                None,
            )
            .map_err(|error| error.to_string())?
        };
        let mut style = Style::new(Palette::new(&self.staged), kind);
        style.sheet = group != Group::Main && group != Group::Row;
        if kind == Kind::Glyph {
            style.size = 16.0;
            style.glyph = match id {
                MENU => "",
                NEW => "",
                PIN => "",
                ADD => "",
                BELL => "",
                CLOCK => "",
                DATE_BUTTON => "",
                COLLAPSE => "",
                MONTH_PREV => "",
                MONTH_NEXT => "",
                _ => "",
            }
            .into();
        }
        if kind == Kind::Label {
            style.size = 12.0;
        }
        controls::attach(hwnd, style.clone())?;
        controls::name(hwnd, name)?;
        if kind == Kind::Edit {
            let cue = platform::wide(name);
            unsafe {
                SendMessageW(
                    hwnd,
                    EM_SETCUEBANNER,
                    WPARAM(0),
                    LPARAM(cue.as_ptr() as isize),
                );
            }
        }
        self.controls.push(Control {
            hwnd,
            id,
            bounds,
            group,
            style,
        });
        Ok(())
    }
    pub fn control(&self, id: u16) -> HWND {
        self.controls
            .iter()
            .find(|control| control.id == id)
            .map(|control| control.hwnd)
            .unwrap_or_default()
    }
    pub fn control_ids(&self) -> Vec<u16> {
        self.controls.iter().map(|control| control.id).collect()
    }
    pub fn control_palette(&self, id: u16) -> Option<Palette> {
        self.controls
            .iter()
            .find(|control| control.id == id)
            .map(|control| control.style.palette)
    }
    pub fn row_indices(&self) -> Vec<usize> {
        self.controls
            .iter()
            .filter(|control| control.id >= ROW_BASE && (control.id - ROW_BASE) % 3 == 0)
            .map(|control| ((control.id - ROW_BASE) / 3) as usize)
            .collect()
    }
    pub fn layout(&mut self) -> Result<(), String> {
        if self.folded {
            return Ok(());
        }
        let mut rect = RECT::default();
        unsafe {
            GetClientRect(self.hwnd, &mut rect).map_err(|error| error.to_string())?;
        }
        let dpi = unsafe { GetDpiForWindow(self.hwnd) }.max(96);
        let width = (rect.right * 96 + dpi as i32 / 2) / dpi as i32;
        let height = (rect.bottom * 96 + dpi as i32 / 2) / dpi as i32;
        self.layout_spec = Layout::new(width, height);
        if !self.error.is_empty() {
            self.layout_spec.form[3] = (self.layout_spec.form[3] - 32).max(0);
        }
        if self.storage_error {
            self.layout_spec.list[3] = (self.layout_spec.list[3] - 34).max(0);
        }
        if !self.removed.is_empty() {
            self.layout_spec.list[3] = (self.layout_spec.list[3] - 28).max(0);
        }
        if self.size != (width, height) || self.font.0.is_null() {
            let family = platform::wide(self.renderer.text_family());
            let font = unsafe {
                CreateFontW(
                    -docking::pixels(14, dpi),
                    0,
                    0,
                    0,
                    FW_NORMAL.0 as i32,
                    0,
                    0,
                    0,
                    DEFAULT_CHARSET.0 as u32,
                    OUT_DEFAULT_PRECIS.0 as u32,
                    CLIP_DEFAULT_PRECIS.0 as u32,
                    CLEARTYPE_QUALITY.0 as u32,
                    DEFAULT_PITCH.0 as u32,
                    PCWSTR(family.as_ptr()),
                )
            };
            if font.0.is_null() {
                return Err("无法创建系统字体".into());
            }
            let previous = std::mem::replace(&mut self.font, font);
            for control in &self.controls {
                unsafe {
                    SendMessageW(control.hwnd, WM_SETFONT, WPARAM(font.0 as usize), LPARAM(1));
                }
            }
            if !previous.0.is_null() {
                unsafe {
                    let _ = DeleteObject(previous);
                }
            }
            self.size = (width, height);
        }
        let spec = self.layout_spec;
        let task = matches!(self.drawer, Some(DrawerMode::Task(_) | DrawerMode::NewTask));
        self.form_content = if task { 300 } else { 548 };
        for pass in 0..2 {
            let reserve = if pass == 1 && self.list_content > spec.list[3] {
                12
            } else {
                0
            };
            let row_width = spec.list[2] - reserve;
            let mut top = 0;
            for index in self.row_indices() {
                let base = ROW_BASE + index as u16 * 3;
                let hwnd = self.control(base);
                let subtitle = self
                    .controls
                    .iter()
                    .find(|control| control.id == base)
                    .is_some_and(|control| !control.style.subtitle.is_empty());
                let mut text = Text::new(15.0);
                text.wrap = true;
                let height = self
                    .renderer
                    .measure(&platform::text(hwnd), (row_width - 68) as f32, text)
                    .map_err(|error| error.to_string())?
                    .ceil() as i32
                    + 22
                    + if subtitle { 22 } else { 0 };
                for control in &mut self.controls {
                    match control.id {
                        value if value == base => {
                            control.bounds = [30, top, row_width - 62, height]
                        }
                        value if value == base + 1 => {
                            control.bounds = [0, top + 7, 28, height - 14]
                        }
                        value if value == base + 2 => {
                            control.bounds = [row_width - 30, top + 5, 30, 32]
                        }
                        _ => {}
                    }
                }
                top += height;
            }
            self.list_content = top;
        }
        self.form_offset = self
            .form_offset
            .clamp(0, (self.form_content - spec.form[3]).max(0));
        self.list_offset = self
            .list_offset
            .clamp(0, (self.list_content - spec.list[3]).max(0));
        let form_hwnd = self.control(FORM);
        let offset = self.motion_offset();
        let drawer_offset = self.drawer_offset().round() as i32;
        let field_end = spec.form[2]
            - 4
            - if self.form_content > spec.form[3] {
                12
            } else {
                0
            };
        let field_width = field_end - 80;
        for control in &mut self.controls {
            match control.id {
                LIST => control.bounds = spec.list,
                FORM => control.bounds = spec.form,
                QUICK => control.bounds = [54, height - 76, width - 112, 24],
                MENU => control.bounds = [width - 47, 17, 30, 30],
                NEW => control.bounds = [width - 107, 17, 30, 30],
                PIN => control.bounds = [width - 77, 17, 30, 30],
                BELL => control.bounds = [width - 51, height - 82, 30, 32],
                ADD => control.bounds = [21, height - 82, 30, 32],
                COMPLETED => control.bounds = [17, height - 39, 130, 28],
                MODE => control.bounds = [width - 111, height - 39, 94, 28],
                UNDO => {
                    control.bounds = [
                        17,
                        height - if self.storage_error { 153 } else { 119 },
                        width - 34,
                        28,
                    ]
                }
                SAVE => control.bounds = [width - 85, height - 46, 68, 34],
                CANCEL => control.bounds = [width - 164, height - 46, 68, 34],
                REMOVE => control.bounds = [16, height - 46, 68, 34],
                COLLAPSE => control.bounds = [width - 47, spec.panel + 9, 30, 30],
                SCROLL => control.bounds = [width - 29, spec.list[1], 12, spec.list[3]],
                FORM_SCROLL => control.bounds = [width - 28, spec.form[1], 12, spec.form[3]],
                CALENDAR => {
                    control.bounds = [
                        (width - 280) / 2,
                        (spec.form[1] + 90 - self.form_offset).clamp(4, (height - 262).max(4)),
                        280,
                        258,
                    ]
                }
                WHEEL => {
                    control.bounds = [
                        width - 192,
                        (spec.form[1] + 80 - self.form_offset).clamp(4, (height - 116).max(4)),
                        176,
                        112,
                    ]
                }
                _ => {}
            }
            let parent = unsafe { GetParent(control.hwnd) }.unwrap_or_default();
            if parent == form_hwnd {
                match control.id {
                    DRAWER | REMINDER | PREVIEW | DISPLAY | ICON | DARK | TONE | PROGRESS => {
                        control.bounds[2] = field_width
                    }
                    DATE | TIME => control.bounds[2] = field_width - 36,
                    DATE_BUTTON | CLOCK => control.bounds[0] = field_end - 34,
                    ALPHA => control.bounds[2] = field_width - 50,
                    PERCENT => control.bounds[0] = field_end - 42,
                    AUTO | SHOW_PROGRESS | STARTUP | EFFECTS | LICENSES | 210 => {
                        control.bounds[2] = field_end
                    }
                    _ => {}
                }
            }
            let mut bounds = control.bounds;
            if control.style.kind == Kind::Edit && control.id != QUICK {
                bounds = [bounds[0] + 9, bounds[1] + 8, bounds[2] - 18, bounds[3] - 16];
            }
            if control.group == Group::Row {
                bounds[1] -= self.list_offset;
            } else if parent == form_hwnd {
                bounds[1] -= self.form_offset;
            }
            if parent == self.hwnd {
                bounds[0] += offset[0].round() as i32;
                bounds[1] += offset[1].round() as i32;
                if matches!(control.group, Group::Drawer | Group::Task | Group::Settings) {
                    bounds[1] += drawer_offset;
                }
            }
            let [left, top, width, height] = bounds.map(|value| docking::pixels(value, dpi));
            unsafe {
                SetWindowPos(
                    control.hwnd,
                    None,
                    left,
                    top,
                    width,
                    height,
                    SWP_NOACTIVATE | SWP_NOZORDER,
                )
                .map_err(|error| error.to_string())?;
            }
        }
        controls::scroll(
            self.control(SCROLL),
            spec.list[3],
            self.list_content,
            self.list_offset,
        );
        controls::scroll(
            self.control(FORM_SCROLL),
            spec.form[3],
            self.form_content,
            self.form_offset,
        );
        self.visibility();
        Ok(())
    }
    pub fn visibility(&self) {
        unsafe {
            if self.drawer.is_some() {
                let _ = SetPropW(self.hwnd, w!("Todo.Rust.Drawer"), HANDLE(1usize as *mut _));
            } else {
                let _ = RemovePropW(self.hwnd, w!("Todo.Rust.Drawer"));
            }
        }
        let task = matches!(self.drawer, Some(DrawerMode::Task(_) | DrawerMode::NewTask));
        for control in &self.controls {
            let mut show = !self.folded
                && match control.group {
                    Group::Main | Group::Row => self.drawer.is_none(),
                    Group::Drawer => self.drawer.is_some(),
                    Group::Task => task,
                    Group::Settings => self.drawer.is_some() && !task,
                    Group::Calendar => self.calendar_open,
                    Group::Wheel => self.wheel_open,
                };
            if control.id == REMOVE {
                show &= matches!(self.drawer, Some(DrawerMode::Task(_)));
            }
            if control.id == STARTUP {
                show &= self.drawer != Some(DrawerMode::NewCard);
            }
            if control.id == UNDO {
                show &= !self.removed.is_empty();
            }
            if control.id == SCROLL {
                show &= self.list_content > self.layout_spec.list[3];
            }
            if control.id == FORM_SCROLL {
                show &= self.form_content > self.layout_spec.form[3];
            }
            if (220..227).contains(&control.id) {
                show &= self.calendar_level == 0;
            }
            if (DAY_BASE..DAY_BASE + 42).contains(&control.id) {
                show &= self.calendar_level == 0 || control.id < DAY_BASE + 12;
            }
            unsafe {
                let _ = ShowWindow(control.hwnd, if show { SW_SHOWNA } else { SW_HIDE });
            }
        }
        for id in [CALENDAR, WHEEL] {
            unsafe {
                let _ = SetWindowPos(
                    self.control(id),
                    HWND_TOP,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                );
            }
        }
    }
    pub fn sync(&mut self, card: &Card) -> Result<(), String> {
        platform::set_text(self.hwnd, &format!("Todo · {}", card.name))?;
        if platform::text(self.control(QUICK)) != card.draft {
            platform::set_text(self.control(QUICK), &card.draft)?;
        }
        let old = std::mem::take(&mut self.controls);
        for control in old {
            if control.group == Group::Row {
                unsafe {
                    let _ = DestroyWindow(control.hwnd);
                }
            } else {
                self.controls.push(control)
            }
        }
        let palette = Palette::new(card);
        for control in &mut self.controls {
            control.style.palette = palette;
            controls::update(control.hwnd, control.style.clone());
        }
        self.layout()?;
        let width = self.layout_spec.list[2] - 12;
        let mut top = 0;
        for done in [false, true] {
            for (index, entry) in card
                .items
                .iter()
                .enumerate()
                .filter(|(_, entry)| entry.done == done && (card.expanded || !entry.done))
            {
                let mut text = Text::new(15.0);
                text.wrap = true;
                let measured = self
                    .renderer
                    .measure(&entry.name, (width - 68) as f32, text)
                    .map_err(|error| error.to_string())?;
                let height =
                    measured.ceil() as i32 + 22 + if entry.due_seconds.is_some() { 22 } else { 0 };
                let base =
                    ROW_BASE + u16::try_from(index * 3).map_err(|error| error.to_string())?;
                for (id, name, kind, bounds) in [
                    (
                        base,
                        entry.name.as_str(),
                        Kind::Body,
                        [30, top, width - 62, height],
                    ),
                    (
                        base + 1,
                        if entry.done { "恢复" } else { "完成" },
                        Kind::Check,
                        [0, top + 7, 28, height - 14],
                    ),
                    (
                        base + 2,
                        if entry.star { "取消星标" } else { "星标" },
                        Kind::Star,
                        [width - 30, top + 5, 30, 32],
                    ),
                ] {
                    self.add(id, name, kind, Group::Row, bounds, Some(LIST))?;
                    let control = self.controls.last_mut().unwrap();
                    control.style.palette = palette;
                    control.style.checked = entry.done;
                    if kind == Kind::Star {
                        control.style.checked = entry.star;
                        control.style.glyph = if entry.star { "★" } else { "☆" }.into();
                        control.style.size = 20.0;
                    }
                    if kind == Kind::Body {
                        if let Some(seconds) = entry.due_seconds {
                            let (date, time) = deadline::fields(Some(seconds));
                            control.style.subtitle = format!("{date} {time}");
                        }
                    }
                    controls::update(control.hwnd, control.style.clone());
                    if matches!(kind, Kind::Check | Kind::Star) {
                        unsafe {
                            SendMessageW(
                                control.hwnd,
                                BM_SETCHECK,
                                WPARAM(if control.style.checked {
                                    BST_CHECKED.0 as usize
                                } else {
                                    BST_UNCHECKED.0 as usize
                                }),
                                LPARAM(0),
                            );
                        }
                        controls::name(control.hwnd, &format!("{}：{}", name, entry.name))?;
                    }
                    unsafe {
                        SendMessageW(
                            control.hwnd,
                            WM_SETFONT,
                            WPARAM(self.font.0 as usize),
                            LPARAM(1),
                        );
                    }
                }
                top += height;
            }
        }
        if top == 0 {
            self.add(
                250,
                if card.items.is_empty() {
                    "还没有待办，写下第一件事"
                } else {
                    "待办已完成"
                },
                Kind::Label,
                Group::Row,
                [12, 50, width - 24, 40],
                Some(LIST),
            )?;
        }
        self.list_content = top;
        platform::set_text(
            self.control(COMPLETED),
            &format!(
                "{} 已完成  {}",
                if card.expanded { "⌄" } else { "›" },
                card.items.iter().filter(|entry| entry.done).count()
            ),
        )?;
        self.layout()?;
        self.redraw();
        Ok(())
    }
    pub fn settings_labels(&mut self) -> Result<(), String> {
        let card = &self.staged;
        for (id, text) in [
            (
                ICON,
                ["清单", "公文包", "叶子", "灵感", "家"][card.icon as usize].to_string(),
            ),
            (
                DARK,
                ["跟随系统", "浅色", "深色"][card.theme as usize].into(),
            ),
            (
                TONE,
                ["海蓝", "松绿", "藤紫", "莓红"][card.tone as usize].into(),
            ),
            (
                PROGRESS,
                if card.progress_mode >= 2 {
                    "仅进度条"
                } else {
                    "图标＋进度条"
                }
                .into(),
            ),
            (PERCENT, format!("{}%", card.alpha)),
            (
                AUTO,
                format!("{} 贴边后自动隐藏", if card.auto_hide { "✓" } else { "○" }),
            ),
            (
                SHOW_PROGRESS,
                format!(
                    "{} 贴边显示进度",
                    if card.progress_mode == 0 || card.progress_mode == 2 {
                        "✓"
                    } else {
                        "○"
                    }
                ),
            ),
            (
                EFFECTS,
                format!(
                    "{} 系统背景材质",
                    if self.staged.effects { "✓" } else { "○" }
                ),
            ),
            (DISPLAY, "悬浮置顶 · 仅桌面暂不支持".into()),
        ] {
            platform::set_text(self.control(id), &text)?;
        }
        unsafe {
            SendMessageW(
                self.control(ALPHA),
                TBM_SETPOS,
                WPARAM(1),
                LPARAM(self.staged.alpha as isize),
            );
            EnableWindow(self.control(PROGRESS), self.staged.auto_hide)
                .ok()
                .ok();
            EnableWindow(self.control(SHOW_PROGRESS), self.staged.auto_hide)
                .ok()
                .ok();
        }
        Ok(())
    }
    pub fn update_calendar(&mut self) -> Result<(), String> {
        let title = match self.calendar_level {
            0 => format!("{} 年 {} 月", self.month.0, self.month.1),
            1 => format!("{} 年", self.month.0),
            _ => format!(
                "{}–{} 年",
                self.month.0 / 10 * 10,
                self.month.0 / 10 * 10 + 9
            ),
        };
        platform::set_text(self.control(MONTH_LABEL), &title)?;
        controls::name(self.control(MONTH_LABEL), &title)?;
        let first = deadline::weekday(self.month.0, self.month.1) as i32;
        let days = deadline::days(self.month.0, self.month.1) as i32;
        let selected = deadline::date(&platform::text(self.control(DATE)))
            .ok()
            .flatten();
        let today = deadline::today();
        self.calendar_dates.clear();
        if self.calendar_level > 0 {
            for index in 0..12 {
                let year = if self.calendar_level == 1 {
                    self.month.0
                } else {
                    self.month.0 / 10 * 10 + index as u16 - 1
                };
                let month = if self.calendar_level == 1 {
                    index as u16 + 1
                } else {
                    self.month.1
                };
                self.calendar_dates.push((year, month, 1));
                let hwnd = self.control(DAY_BASE + index as u16);
                let label = if self.calendar_level == 1 {
                    format!("{month}月")
                } else {
                    year.to_string()
                };
                platform::set_text(hwnd, &label)?;
                controls::name(hwnd, &format!("{year}年{month}月"))?;
                unsafe {
                    let _ = EnableWindow(hwnd, (1601..=9999).contains(&year));
                }
                if let Some(control) = self
                    .controls
                    .iter_mut()
                    .find(|control| control.hwnd == hwnd)
                {
                    control.bounds = [8 + index % 4 * 66, 52 + index / 4 * 62, 64, 54];
                    control.style.selected =
                        year == self.month.0 && (self.calendar_level == 2 || month == self.month.1);
                    control.style.today =
                        year == today.0 && (self.calendar_level == 2 || month == today.1);
                    control.style.inactive =
                        self.calendar_level == 2 && (index == 0 || index == 11);
                    controls::update(hwnd, control.style.clone());
                }
            }
            return self.layout();
        }
        for index in 0..42 {
            let day = index - first + 1;
            let serial = self.month.0 as i32 * 12 + self.month.1 as i32 - 1
                + if day < 1 {
                    -1
                } else if day > days {
                    1
                } else {
                    0
                };
            let year = (serial / 12) as u16;
            let month = (serial % 12 + 1) as u16;
            let day = if day < 1 {
                deadline::days(year, month) as i32 + day
            } else if day > days {
                day - days
            } else {
                day
            } as u16;
            let date = (year, month, day);
            self.calendar_dates.push(date);
            let hwnd = self.control(DAY_BASE + index as u16);
            platform::set_text(hwnd, &day.to_string())?;
            controls::name(hwnd, &format!("{year}年{month}月{day}日"))?;
            unsafe {
                let _ = EnableWindow(hwnd, (1601..=9999).contains(&year));
            }
            if let Some(control) = self
                .controls
                .iter_mut()
                .find(|control| control.hwnd == hwnd)
            {
                control.style.selected = selected == Some(date);
                control.bounds = [8 + index % 7 * 38, 66 + index / 7 * 30, 36, 28];
                control.style.today = today == date;
                control.style.inactive = (year, month) != self.month;
                control.style.size = 13.0;
                controls::update(hwnd, control.style.clone());
            }
        }
        self.layout()
    }
    pub fn popups_close(&mut self) {
        self.wheel_open = false;
        self.calendar_open = false;
        self.visibility();
    }
    pub fn update_wheels(&mut self) -> Result<(), String> {
        let (hour, minute) = deadline::time(&platform::text(self.control(TIME))).unwrap_or((0, 0));
        for (id, count, value) in [(HOURS, 24, hour), (MINUTES, 60, minute)] {
            unsafe {
                if SendMessageW(self.control(id), LB_GETCOUNT, WPARAM(0), LPARAM(0)).0 != count {
                    SendMessageW(self.control(id), LB_RESETCONTENT, WPARAM(0), LPARAM(0));
                    for number in 0..count {
                        let text = platform::wide(&format!("{number:02}"));
                        SendMessageW(
                            self.control(id),
                            LB_ADDSTRING,
                            WPARAM(0),
                            LPARAM(text.as_ptr() as isize),
                        );
                    }
                }
                SendMessageW(
                    self.control(id),
                    LB_SETCURSEL,
                    WPARAM(value as usize),
                    LPARAM(0),
                );
                let _ = InvalidateRect(self.control(id), None, false);
            }
        }
        Ok(())
    }
    pub fn redraw(&self) {
        unsafe {
            let _ = InvalidateRect(self.hwnd, None, false);
        }
    }
    pub fn motion_offset(&self) -> [f32; 2] {
        let Some((start, opening)) = self.motion else {
            return [0.0, 0.0];
        };
        let elapsed = (start.elapsed().as_secs_f32() / 0.210).min(1.0);
        let eased = 1.0 - (1.0 - elapsed).powi(3);
        let amount = if opening { 1.0 - eased } else { eased };
        match self.edge {
            Edge::Left => [-self.layout_spec.width as f32 * amount, 0.0],
            Edge::Right => [self.layout_spec.width as f32 * amount, 0.0],
            Edge::Top => [0.0, -self.layout_spec.height as f32 * amount],
            Edge::None => [0.0, 0.0],
        }
    }
    pub fn drawer_offset(&self) -> f32 {
        self.drawer_started.map_or(0.0, |start| {
            let progress = (start.elapsed().as_secs_f32() / 0.210).min(1.0);
            self.layout_spec.height as f32 * 0.75 * (1.0 - progress).powi(3)
        })
    }
    pub fn selected(&self) -> Option<usize> {
        self.selected
    }
    pub fn place_frame(&self, expanded: bool, rect: RECT) -> Result<(), String> {
        unsafe {
            let mut previous_rect = RECT::default();
            GetWindowRect(self.hwnd, &mut previous_rect).map_err(|error| error.to_string())?;
            let previous_style = GetWindowLongPtrW(self.hwnd, GWL_STYLE);
            let style = if expanded {
                previous_style | WS_THICKFRAME.0 as isize
            } else {
                previous_style & !(WS_THICKFRAME.0 as isize)
            };
            SetLastError(ERROR_SUCCESS);
            if SetWindowLongPtrW(self.hwnd, GWL_STYLE, style) == 0
                && GetLastError() != ERROR_SUCCESS
            {
                return Err(windows::core::Error::from_win32().to_string());
            }
            let flags = SWP_NOACTIVATE | SWP_NOZORDER | SWP_FRAMECHANGED;
            if let Err(error) = platform::place(
                self.hwnd,
                None,
                rect.left,
                rect.top,
                rect.right - rect.left,
                rect.bottom - rect.top,
                flags,
            ) {
                let original_error = error.to_string();
                SetWindowLongPtrW(self.hwnd, GWL_STYLE, previous_style);
                let _ = SetWindowPos(
                    self.hwnd,
                    None,
                    previous_rect.left,
                    previous_rect.top,
                    previous_rect.right - previous_rect.left,
                    previous_rect.bottom - previous_rect.top,
                    flags,
                );
                return Err(original_error);
            }
        }
        Ok(())
    }
}
impl Drop for View {
    fn drop(&mut self) {
        self.renderer.release_target();
        unsafe {
            let _ = DestroyWindow(self.hwnd);
            if !self.font.0.is_null() {
                let _ = DeleteObject(self.font);
            }
        }
    }
}
