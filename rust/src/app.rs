use crate::{
    docking::{self, Edge, HoverDelay},
    domain::{Card, Snapshot},
    input,
    menu::{Menu, Tray},
    platform::{self, Event},
    render::Renderer,
    store::Store,
};
use std::time::Instant;
use windows::{
    core::{w, PCWSTR},
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::LibraryLoader::*,
        UI::{HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
};

pub const QUICK: u16 = 100;
const LIST: u16 = 101;
const DONE: u16 = 102;
const STAR: u16 = 103;
const EDIT: u16 = 104;
pub const DRAWER: u16 = 105;
const SAVE: u16 = 106;
const CANCEL: u16 = 107;
const MENU: u16 = 108;
const NEW: u16 = 109;
const DARK: u16 = 110;
const ALPHA: u16 = 111;
const EFFECTS: u16 = 112;
const LICENSES: u16 = 113;
const LEFT: u16 = 114;
const RIGHT: u16 = 115;
const TOP: u16 = 116;
const PROGRESS: u16 = 117;

struct Control {
    hwnd: HWND,
    id: u16,
    bounds: [i32; 4],
}

#[derive(Clone, Copy)]
pub enum DrawerMode {
    Task(usize),
    Card,
}

pub struct View {
    pub hwnd: HWND,
    controls: Vec<Control>,
    font: HFONT,
    pub renderer: Renderer,
    pub drawer: Option<DrawerMode>,
    pub effects: bool,
    edge: Edge,
    pub folded: bool,
    pub hidden: bool,
    pub(crate) expanded_rect: RECT,
    hide: HoverDelay,
    open: HoverDelay,
    pub(crate) overflow: Vec<usize>,
}

impl View {
    fn create(index: usize, card: &Card) -> Result<Self, String> {
        let renderer = Renderer::new().map_err(|error| error.to_string())?;
        let hwnd = platform::create_window(index)?;
        let mut view = Self {
            hwnd,
            controls: Vec::new(),
            font: HFONT::default(),
            renderer,
            drawer: None,
            effects: true,
            edge: Edge::None,
            folded: false,
            hidden: false,
            expanded_rect: RECT::default(),
            hide: HoverDelay::default(),
            open: HoverDelay::default(),
            overflow: Vec::new(),
        };
        view.add(
            QUICK,
            "输入待办，Enter 连续添加",
            w!("EDIT"),
            WS_BORDER | WINDOW_STYLE(ES_AUTOHSCROLL as u32),
            [14, 54, 322, 28],
        )?;
        view.add(
            LIST,
            "任务列表",
            w!("LISTBOX"),
            WS_BORDER | WS_VSCROLL | WINDOW_STYLE(LBS_NOTIFY as u32),
            [14, 92, 322, 160],
        )?;
        for (id, name, bounds) in [
            (DONE, "完成/恢复", [14, 260, 100, 28]),
            (STAR, "星标", [122, 260, 86, 28]),
            (EDIT, "编辑", [216, 260, 120, 28]),
            (MENU, "菜单", [220, 8, 54, 28]),
            (NEW, "新卡", [282, 8, 54, 28]),
            (LEFT, "左贴边", [14, 298, 100, 28]),
            (RIGHT, "右贴边", [122, 298, 100, 28]),
            (TOP, "上贴边", [230, 298, 106, 28]),
            (DARK, "浅/深色", [14, 336, 100, 28]),
            (ALPHA, "不透明度", [122, 336, 100, 28]),
            (EFFECTS, "材质/实色", [230, 336, 106, 28]),
            (LICENSES, "第三方许可", [14, 376, 120, 28]),
            (PROGRESS, "胶囊样式", [150, 376, 186, 28]),
            (SAVE, "保存任务", [14, 340, 152, 30]),
            (CANCEL, "取消 · Esc", [182, 340, 154, 30]),
        ] {
            view.add(
                id,
                name,
                w!("BUTTON"),
                WINDOW_STYLE(BS_PUSHBUTTON as u32),
                bounds,
            )?;
        }
        view.add(
            DRAWER,
            "编辑任务标题",
            w!("EDIT"),
            WS_BORDER | WINDOW_STYLE(ES_AUTOHSCROLL as u32),
            [14, 296, 322, 30],
        )?;
        input::attach(view.control(QUICK))?;
        input::attach(view.control(DRAWER))?;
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
        view.layout()?;
        view.sync(card)?;
        view.renderer.appearance(hwnd, card, true);
        unsafe {
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        }
        Ok(view)
    }

    fn add(
        &mut self,
        id: u16,
        name: &str,
        class: PCWSTR,
        style: WINDOW_STYLE,
        bounds: [i32; 4],
    ) -> Result<(), String> {
        let name = platform::wide(name);
        let hwnd = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                class,
                PCWSTR(name.as_ptr()),
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | style,
                0,
                0,
                1,
                1,
                self.hwnd,
                HMENU(id as usize as *mut _),
                GetModuleHandleW(None).map_err(|error| error.to_string())?,
                None,
            )
            .map_err(|error| error.to_string())?
        };
        self.controls.push(Control { hwnd, id, bounds });
        Ok(())
    }

    pub fn control(&self, id: u16) -> HWND {
        self.controls
            .iter()
            .find(|control| control.id == id)
            .map(|control| control.hwnd)
            .unwrap_or_default()
    }

    fn layout(&mut self) -> Result<(), String> {
        let dpi = unsafe { GetDpiForWindow(self.hwnd) }.max(96);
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
                w!("Microsoft YaHei UI"),
            )
        };
        if font.0.is_null() {
            return Err("无法创建系统字体".into());
        }
        let previous = std::mem::replace(&mut self.font, font);
        for control in &self.controls {
            let [left, top, width, height] =
                control.bounds.map(|value| docking::pixels(value, dpi));
            unsafe {
                let _ = SetWindowPos(
                    control.hwnd,
                    None,
                    left,
                    top,
                    width,
                    height,
                    SWP_NOACTIVATE | SWP_NOZORDER,
                );
                SendMessageW(control.hwnd, WM_SETFONT, WPARAM(font.0 as usize), LPARAM(1));
            }
        }
        if !previous.0.is_null() {
            unsafe {
                let _ = DeleteObject(previous);
            }
        }
        self.visibility();
        Ok(())
    }

    fn place_frame(&self, expanded: bool, rect: RECT) -> Result<(), String> {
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

    fn visibility(&self) {
        for control in &self.controls {
            let drawer_control = [DRAWER, SAVE, CANCEL].contains(&control.id);
            let show = !self.folded
                && if drawer_control {
                    self.drawer.is_some()
                } else {
                    self.drawer.is_none()
                };
            unsafe {
                let _ = ShowWindow(control.hwnd, if show { SW_SHOWNA } else { SW_HIDE });
            }
        }
    }

    pub(crate) fn sync(&self, card: &Card) -> Result<(), String> {
        platform::set_text(self.control(QUICK), &card.draft)?;
        unsafe {
            SendMessageW(self.control(LIST), LB_RESETCONTENT, WPARAM(0), LPARAM(0));
            for entry in &card.items {
                let name = platform::wide(&format!(
                    "{}{} {}",
                    if entry.done { "✓" } else { "○" },
                    if entry.star { " ★" } else { "" },
                    entry.name
                ));
                SendMessageW(
                    self.control(LIST),
                    LB_ADDSTRING,
                    WPARAM(0),
                    LPARAM(name.as_ptr() as isize),
                );
            }
        }
        Ok(())
    }

    fn selected(&self) -> Option<usize> {
        let index =
            unsafe { SendMessageW(self.control(LIST), LB_GETCURSEL, WPARAM(0), LPARAM(0)) }.0;
        usize::try_from(index).ok()
    }

    fn redraw(&self) {
        unsafe {
            let _ = InvalidateRect(self.hwnd, None, false);
        }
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

pub struct Application {
    pub snapshot: Snapshot,
    pub views: Vec<View>,
    store: Store,
    tray: Option<Tray>,
    pub error: Option<String>,
    pub ui_error: Option<String>,
    pub runtime_failures: u64,
    pub paint_failures: u64,
    dirty_since: Option<Instant>,
    started: Instant,
    pub exiting: bool,
    pub menu_open: bool,
    pub fake_commands: Vec<u32>,
    isolated: bool,
    pub recent: usize,
    license_window: Option<HWND>,
}

impl Application {
    pub fn new(store: Store, isolated: bool) -> Result<Self, String> {
        platform::initialize()?;
        let snapshot = store.load()?;
        let mut app = Self {
            snapshot,
            views: Vec::new(),
            store,
            tray: None,
            error: None,
            ui_error: None,
            runtime_failures: 0,
            paint_failures: 0,
            dirty_since: None,
            started: Instant::now(),
            exiting: false,
            menu_open: false,
            fake_commands: Vec::new(),
            isolated,
            recent: 0,
            license_window: None,
        };
        for (index, card) in app.snapshot.cards.iter().enumerate() {
            app.views.push(View::create(index, card)?);
        }
        app.tray = Some(Tray::new(app.views[0].hwnd).map_err(|error| error.to_string())?);
        unsafe {
            if SetTimer(app.views[0].hwnd, 1, 50, None) == 0 {
                return Err("无法建立原型计时器".into());
            }
        }
        Ok(app)
    }

    pub fn add_card(&mut self) -> Result<(), String> {
        let card = Card::default();
        let view = View::create(self.views.len(), &card)?;
        self.views.push(view);
        self.snapshot.cards.push(card);
        self.save();
        Ok(())
    }

    pub fn save(&mut self) -> bool {
        match self.store.save(&self.snapshot) {
            Ok(()) => {
                self.error = None;
                self.dirty_since = None;
                true
            }
            Err(error) => {
                self.error = Some(format!("保存失败，保留窗口并重试：{error}"));
                self.dirty_since = Some(Instant::now());
                for view in &self.views {
                    view.redraw();
                }
                false
            }
        }
    }

    pub fn quit(&mut self) {
        if self.save() {
            self.exiting = true;
        }
    }

    pub fn flush_events(&mut self) -> Result<(), String> {
        loop {
            let events = platform::drain();
            if events.is_empty() {
                return Ok(());
            }
            for event in events {
                if let Err(error) = self.handle(event) {
                    self.menu_open = false;
                    self.dirty_since.get_or_insert_with(Instant::now);
                    self.record_runtime_error(error);
                }
            }
        }
    }

    fn handle(&mut self, event: Event) -> Result<(), String> {
        if matches!(event, Event::Timer) {
            return self.tick();
        }
        if let Event::Interaction(active) = event {
            self.menu_open = active;
            return Ok(());
        }
        if matches!(event, Event::ShowAll) {
            self.command(1, false)?;
            return Ok(());
        }
        let hwnd = match event {
            Event::Paint(hwnd)
            | Event::Command(hwnd, _, _)
            | Event::Submit(hwnd)
            | Event::Escape(hwnd)
            | Event::Close(hwnd)
            | Event::Click(hwnd)
            | Event::Bounds(hwnd)
            | Event::Dpi(hwnd, _)
            | Event::Menu(hwnd)
            | Event::TrayMenu(hwnd)
            | Event::Recent(hwnd) => hwnd,
            _ => return Ok(()),
        };
        if self.license_window == Some(hwnd) && matches!(event, Event::Close(_)) {
            unsafe {
                DestroyWindow(hwnd).map_err(|error| error.to_string())?;
            }
            self.license_window = None;
            return Ok(());
        }
        let Some(index) = self.views.iter().position(|view| {
            view.hwnd == hwnd || view.control(QUICK) == hwnd || view.control(DRAWER) == hwnd
        }) else {
            return Ok(());
        };
        match event {
            Event::Paint(_) => {
                let view = &mut self.views[index];
                let mut card = self.snapshot.cards[index].clone();
                if !view.overflow.is_empty() {
                    card.name = format!("+{} 张卡片", view.overflow.len());
                }
                if let Err(error) = view.renderer.paint(
                    view.hwnd,
                    &card,
                    view.drawer.is_some(),
                    view.folded,
                    self.error.as_deref().or(self.ui_error.as_deref()),
                ) {
                    self.paint_failures = self.paint_failures.saturating_add(1);
                    self.record_runtime_error(format!("绘制失败，等待重建：{error}"));
                }
            }
            Event::Submit(edit) => {
                self.recent = index;
                if edit == self.views[index].control(DRAWER) {
                    self.save_drawer(index)?;
                } else {
                    let value = platform::text(edit);
                    if self.snapshot.cards[index].submit(&value) {
                        self.views[index].sync(&self.snapshot.cards[index])?;
                        unsafe {
                            let _ = SetFocus(edit);
                        }
                        self.save();
                        self.views[index].redraw();
                    }
                }
            }
            Event::Escape(_) => self.close_drawer(index),
            Event::Click(_) => {
                if self.views[index].folded {
                    self.reveal(index)?;
                }
            }
            Event::Close(_) => self.hide_card(index),
            Event::Recent(_) => self.recent = index,
            Event::Dpi(_, rect) => {
                let view = &mut self.views[index];
                unsafe {
                    platform::place(
                        view.hwnd,
                        None,
                        rect.left,
                        rect.top,
                        rect.right - rect.left,
                        rect.bottom - rect.top,
                        SWP_NOACTIVATE | SWP_NOZORDER,
                    )
                    .map_err(|error| error.to_string())?;
                }
                view.layout()?;
                view.renderer
                    .appearance(view.hwnd, &self.snapshot.cards[index], view.effects);
                view.redraw();
            }
            Event::Bounds(_) => {
                let view = &mut self.views[index];
                let bounds = platform::rect(view.hwnd);
                let work = platform::workarea(view.hwnd);
                view.edge = docking::snap(
                    [work.left, work.top, work.right, work.bottom],
                    [bounds.left, bounds.top, bounds.right, bounds.bottom],
                    unsafe { GetDpiForWindow(view.hwnd) },
                );
                view.expanded_rect = bounds;
                view.redraw();
            }
            Event::Command(_, id, notification) => {
                if notification == BN_CLICKED as u16
                    || id == LIST && notification == LBN_SELCHANGE as u16
                    || id == QUICK && unsafe { GetFocus() } == self.views[index].control(QUICK)
                {
                    self.recent = index;
                }
                match id {
                    QUICK if notification == EN_CHANGE as u16 => {
                        self.snapshot.cards[index].draft =
                            platform::text(self.views[index].control(QUICK));
                        self.dirty_since = Some(Instant::now());
                    }
                    MENU => {
                        self.menu_open = true;
                        let selected = Menu::tray()
                            .map_err(|error| error.to_string())?
                            .show(self.views[index].hwnd, self.snapshot.cards[index].dark)?;
                        self.menu_open = false;
                        self.command(selected.command, false)?;
                    }
                    NEW => self.add_card()?,
                    DONE | STAR => {
                        if let Some(selected) = self.views[index].selected() {
                            if let Some(entry) = self.snapshot.cards[index].items.get_mut(selected)
                            {
                                if id == DONE {
                                    entry.done = !entry.done;
                                } else {
                                    entry.star = !entry.star;
                                }
                            }
                            self.views[index].sync(&self.snapshot.cards[index])?;
                            self.save();
                            self.views[index].redraw();
                        }
                    }
                    EDIT => self.open_drawer(index)?,
                    SAVE => self.save_drawer(index)?,
                    CANCEL => self.close_drawer(index),
                    DARK | ALPHA | EFFECTS | PROGRESS => {
                        let card = &mut self.snapshot.cards[index];
                        if id == PROGRESS {
                            card.progress_mode = (card.progress_mode + 1) % 4;
                        }
                        if id == DARK {
                            card.dark = !card.dark;
                        }
                        if id == ALPHA {
                            card.alpha = match card.alpha {
                                40 => 75,
                                75 => 98,
                                _ => 40,
                            };
                        }
                        let view = &mut self.views[index];
                        if id == EFFECTS {
                            view.effects = !view.effects;
                        }
                        view.renderer.appearance(view.hwnd, card, view.effects);
                        view.redraw();
                        self.save();
                    }
                    LEFT | RIGHT | TOP => self.dock(
                        index,
                        match id {
                            LEFT => Edge::Left,
                            RIGHT => Edge::Right,
                            _ => Edge::Top,
                        },
                    )?,
                    LICENSES => self.licenses()?,
                    _ => {}
                }
            }
            Event::Menu(_) | Event::TrayMenu(_) => {
                if matches!(event, Event::Menu(_)) {
                    self.recent = index;
                }
                if matches!(event, Event::Menu(_)) && self.views[index].folded {
                    self.reveal(index)?;
                }
                self.menu_open = true;
                let selected = Menu::tray().map_err(|error| error.to_string())?.show(
                    self.views[index].hwnd,
                    self.snapshot.cards[self.recent].dark,
                )?;
                self.menu_open = false;
                self.command(selected.command, false)?;
            }
            _ => {}
        }
        Ok(())
    }

    pub fn open_drawer(&mut self, index: usize) -> Result<(), String> {
        let Some(selected) = self.views[index].selected() else {
            return Ok(());
        };
        let Some(entry) = self.snapshot.cards[index].items.get(selected) else {
            return Ok(());
        };
        platform::set_text(self.views[index].control(DRAWER), &entry.name)?;
        self.views[index].drawer = Some(DrawerMode::Task(selected));
        platform::set_text(self.views[index].control(SAVE), "保存任务")?;
        self.views[index].visibility();
        self.views[index].redraw();
        unsafe {
            let _ = SetFocus(self.views[index].control(DRAWER));
        }
        Ok(())
    }

    pub fn close_drawer(&mut self, index: usize) {
        self.views[index].drawer = None;
        self.views[index].visibility();
        self.views[index].redraw();
        unsafe {
            let _ = SetFocus(self.views[index].control(QUICK));
        }
    }

    fn save_drawer(&mut self, index: usize) -> Result<(), String> {
        let Some(mode) = self.views[index].drawer else {
            return Ok(());
        };
        let value = platform::text(self.views[index].control(DRAWER));
        if value.trim().is_empty() {
            return Ok(());
        }
        match mode {
            DrawerMode::Task(selected) => {
                if let Some(entry) = self.snapshot.cards[index].items.get_mut(selected) {
                    entry.name = value.trim().into();
                }
            }
            DrawerMode::Card => self.snapshot.cards[index].name = value.trim().into(),
        }
        self.views[index].sync(&self.snapshot.cards[index])?;
        self.close_drawer(index);
        self.save();
        Ok(())
    }

    pub fn command(&mut self, command: u32, fake: bool) -> Result<(), String> {
        if fake {
            if (1..=5).contains(&command) {
                self.fake_commands.push(command);
            }
            return Ok(());
        }
        match command {
            1 => {
                for index in 0..self.views.len() {
                    self.reveal(index)?;
                }
            }
            2 => {
                for index in 0..self.views.len() {
                    self.hide_card(index);
                }
            }
            3 => self.add_card()?,
            4 => {
                self.reveal(self.recent)?;
                let index = self.recent;
                platform::set_text(
                    self.views[index].control(DRAWER),
                    &self.snapshot.cards[index].name,
                )?;
                platform::set_text(self.views[index].control(SAVE), "保存卡片名称")?;
                self.views[index].drawer = Some(DrawerMode::Card);
                self.views[index].visibility();
                unsafe {
                    let _ = SetFocus(self.views[index].control(DRAWER));
                }
                self.views[self.recent].redraw();
            }
            5 => self.quit(),
            _ => {}
        }
        Ok(())
    }

    pub fn dock(&mut self, index: usize, edge: Edge) -> Result<(), String> {
        self.reveal(index)?;
        let view = &mut self.views[index];
        let work = platform::workarea(view.hwnd);
        let rect = platform::rect(view.hwnd);
        let width = rect.right - rect.left;
        let height = rect.bottom - rect.top;
        let left = if edge == Edge::Left {
            work.left
        } else if edge == Edge::Right {
            work.right - width
        } else {
            rect.left
                .clamp(work.left, (work.right - width).max(work.left))
        };
        let top = if edge == Edge::Top {
            work.top
        } else {
            rect.top
                .clamp(work.top, (work.bottom - height).max(work.top))
        };
        unsafe {
            SetWindowPos(
                view.hwnd,
                None,
                left,
                top,
                width,
                height,
                SWP_NOACTIVATE | SWP_NOZORDER,
            )
            .map_err(|error| error.to_string())?;
        }
        view.edge = edge;
        view.expanded_rect = platform::rect(view.hwnd);
        Ok(())
    }

    pub fn reveal(&mut self, index: usize) -> Result<(), String> {
        let view = &mut self.views[index];
        if view.folded {
            view.place_frame(true, view.expanded_rect)?;
            view.folded = false;
            view.overflow.clear();
            view.visibility();
            view.redraw();
        }
        view.hidden = false;
        unsafe {
            let _ = ShowWindow(view.hwnd, SW_SHOWNOACTIVATE);
        }
        view.hide = HoverDelay::default();
        view.open = HoverDelay::default();
        self.arrange_tabs();
        Ok(())
    }

    pub fn fold(&mut self, index: usize) -> Result<(), String> {
        let view = &mut self.views[index];
        if view.hidden || view.folded {
            return Ok(());
        }
        let rect = platform::rect(view.hwnd);
        view.place_frame(false, rect)?;
        view.expanded_rect = rect;
        view.folded = true;
        view.visibility();
        self.arrange_tabs();
        Ok(())
    }

    fn arrange_tabs(&mut self) {
        let mut grouped = vec![false; self.views.len()];
        for seed in 0..self.views.len() {
            if grouped[seed] || self.views[seed].hidden || !self.views[seed].folded {
                continue;
            }
            let edge = self.views[seed].edge;
            let work = platform::workarea(self.views[seed].hwnd);
            let members: Vec<usize> = (seed..self.views.len())
                .filter(|&index| {
                    self.views[index].folded
                        && !self.views[index].hidden
                        && self.views[index].edge == edge
                        && platform::workarea(self.views[index].hwnd) == work
                })
                .collect();
            let dpi = unsafe { GetDpiForWindow(self.views[seed].hwnd) }.max(96);
            let horizontal = edge == Edge::Top;
            let slots = docking::arrange(
                if horizontal {
                    work.right - work.left
                } else {
                    work.bottom - work.top
                },
                dpi,
                members.len(),
            );
            for (position, &index) in members.iter().enumerate() {
                grouped[index] = true;
                self.views[index].overflow.clear();
                if let Some(slot) = slots.get(position) {
                    let thickness = docking::pixels(30, dpi);
                    let (left, top, width, height) = if horizontal {
                        (work.left + slot.offset, work.top, slot.length, thickness)
                    } else {
                        (
                            if edge == Edge::Right {
                                work.right - thickness
                            } else {
                                work.left
                            },
                            work.top + slot.offset,
                            thickness,
                            slot.length,
                        )
                    };
                    if position == slots.len() - 1 && members.len() > slots.len() {
                        self.views[index].overflow = members[position..].to_vec();
                    }
                    unsafe {
                        let _ = SetWindowPos(
                            self.views[index].hwnd,
                            None,
                            left,
                            top,
                            width,
                            height,
                            SWP_NOACTIVATE | SWP_NOZORDER | SWP_SHOWWINDOW,
                        );
                    }
                    self.views[index].redraw();
                } else {
                    unsafe {
                        let _ = ShowWindow(self.views[index].hwnd, SW_HIDE);
                    }
                }
            }
        }
    }

    fn tick(&mut self) -> Result<(), String> {
        if self.dirty_since.is_some_and(|since| {
            since.elapsed().as_millis() >= if self.error.is_some() { 5000 } else { 350 }
        }) {
            self.save();
        }
        let now = self.started.elapsed().as_millis() as u64;
        let cursor = match platform::cursor_position() {
            Ok(cursor) => cursor,
            Err(error) => {
                for view in &mut self.views {
                    view.hide = HoverDelay::default();
                    view.open = HoverDelay::default();
                }
                self.record_runtime_error(error);
                return Ok(());
            }
        };
        for index in 0..self.views.len() {
            let view = &mut self.views[index];
            if !unsafe { IsWindowVisible(view.hwnd) }.as_bool() {
                continue;
            }
            let rect = platform::rect(view.hwnd);
            let over = cursor.x >= rect.left
                && cursor.x < rect.right
                && cursor.y >= rect.top
                && cursor.y < rect.bottom;
            let focus = unsafe { GetFocus() };
            let busy = self.menu_open
                || view.drawer.is_some()
                || input::composing(view.control(QUICK))
                || unsafe { !GetCapture().0.is_null() }
                || focus == view.control(DRAWER)
                || focus == view.control(QUICK) && !platform::text(focus).is_empty();
            if view.folded {
                if view.open.ready(now, over && !busy, 150) {
                    let overflow = view.overflow.clone();
                    if overflow.is_empty() {
                        self.reveal(index)?;
                    } else {
                        self.menu_open = true;
                        let entries = overflow
                            .iter()
                            .map(|&member| {
                                (
                                    member + 1000,
                                    format!(
                                        "{} · {}",
                                        self.snapshot.cards[member].name,
                                        member + 1
                                    ),
                                )
                            })
                            .collect::<Vec<_>>();
                        let menu = Menu::overflow(&entries).map_err(|error| error.to_string())?;
                        let choice =
                            menu.show(self.views[index].hwnd, self.snapshot.cards[index].dark)?;
                        self.menu_open = false;
                        self.select_overflow(&overflow, choice.command)?;
                        self.views[index].open = HoverDelay::default();
                    }
                }
            } else if view
                .hide
                .ready(now, !over && !busy && view.edge != Edge::None, 500)
            {
                self.fold(index)?;
            }
        }
        Ok(())
    }

    fn licenses(&mut self) -> Result<(), String> {
        if let Some(hwnd) = self.license_window {
            unsafe {
                let _ = ShowWindow(hwnd, SW_SHOWNORMAL);
            }
            return Ok(());
        }
        let hwnd = platform::create_window(0)?;
        self.license_window = Some(hwnd);
        platform::set_text(hwnd, "Todo Rust · 第三方许可")?;
        let content = platform::wide(include_str!("../THIRD_PARTY_NOTICES.txt"));
        unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("EDIT"),
                PCWSTR(content.as_ptr()),
                WS_CHILD
                    | WS_VISIBLE
                    | WS_VSCROLL
                    | WINDOW_STYLE((ES_MULTILINE | ES_READONLY | ES_AUTOVSCROLL) as u32),
                8,
                8,
                680,
                650,
                hwnd,
                None,
                GetModuleHandleW(None).map_err(|error| error.to_string())?,
                None,
            )
            .map_err(|error| error.to_string())?;
            SetWindowPos(hwnd, None, 100, 100, 720, 700, SWP_NOZORDER)
                .map_err(|error| error.to_string())?;
            let _ = ShowWindow(hwnd, SW_SHOWNORMAL);
        }
        Ok(())
    }

    pub fn pump_once(&mut self) -> Result<(), String> {
        unsafe {
            let mut message = MSG::default();
            if GetMessageW(&mut message, None, 0, 0).0 == -1 {
                self.record_runtime_error(windows::core::Error::from_win32().to_string());
                std::thread::sleep(std::time::Duration::from_millis(50));
                return Ok(());
            }
            if message.message == WM_QUIT {
                self.quit();
                return Ok(());
            }
            let root = GetAncestor(message.hwnd, GA_ROOT);
            if !IsDialogMessageW(root, &message).as_bool() {
                let _ = TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
        self.flush_events()
    }

    pub fn is_isolated(&self) -> bool {
        self.isolated
    }

    fn record_runtime_error(&mut self, error: String) {
        eprintln!("可恢复的界面错误：{error}");
        self.runtime_failures = self.runtime_failures.saturating_add(1);
        self.ui_error = Some(error);
    }

    pub fn hide_card(&mut self, index: usize) {
        let view = &mut self.views[index];
        view.hidden = true;
        view.overflow.clear();
        view.hide = HoverDelay::default();
        view.open = HoverDelay::default();
        unsafe {
            let _ = ShowWindow(view.hwnd, SW_HIDE);
        }
    }

    pub fn select_overflow(&mut self, members: &[usize], command: u32) -> Result<(), String> {
        if command >= 1000 {
            let member = command as usize - 1000;
            if members.contains(&member) && member < self.views.len() {
                self.reveal(member)?;
            }
        }
        Ok(())
    }
}

impl Drop for Application {
    fn drop(&mut self) {
        self.tray = None;
        unsafe {
            if let Some(view) = self.views.first() {
                let _ = KillTimer(view.hwnd, 1);
            }
            if let Some(hwnd) = self.license_window.take() {
                let _ = DestroyWindow(hwnd);
            }
        }
    }
}
