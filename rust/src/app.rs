pub use crate::view::{DRAWER, QUICK};
use crate::{
    docking::{self, Edge, HoverDelay},
    domain::{Card, Snapshot},
    input,
    menu::{Menu, Tray},
    platform::{self, Event},
    store::Store,
    view::*,
};
use std::time::Instant;
use windows::{
    core::{w, PCWSTR},
    Win32::{
        Foundation::*,
        System::LibraryLoader::*,
        UI::{HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
};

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
        let mut snapshot = store.load()?;
        for card in &mut snapshot.cards {
            if card.theme == 0 {
                card.dark = platform::system_dark();
            }
        }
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
        let card = Card {
            dark: platform::system_dark(),
            ..Default::default()
        };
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
            | Event::Recent(hwnd)
            | Event::Scroll(hwnd, _, _)
            | Event::ScrollTo(hwnd, _, _)
            | Event::Slider(hwnd, _, _)
            | Event::PopupOutside(hwnd, _)
            | Event::Pointer(hwnd, _, _)
            | Event::Resize(hwnd)
            | Event::ControlError(hwnd, _) => hwnd,
            Event::Reorder(hwnd, _, _) => hwnd,
            Event::Deactivate(hwnd) | Event::Appearance(hwnd) => hwnd,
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
            view.hwnd == hwnd
                || view
                    .control_ids()
                    .iter()
                    .any(|id| view.control(*id) == hwnd)
        }) else {
            return Ok(());
        };
        match event {
            Event::Paint(_) => {
                let view = &mut self.views[index];
                if view.storage_error != self.error.is_some() {
                    view.storage_error = self.error.is_some();
                    view.layout()?;
                }
                let mut card = self.snapshot.cards[index].clone();
                if !view.overflow.is_empty() {
                    card.name = format!("+{} 张卡片", view.overflow.len());
                }
                if let Err(error) = view.renderer.paint(
                    view.hwnd,
                    &card,
                    view.drawer.map(|mode| match mode {
                        DrawerMode::Task(_) => "编辑待办",
                        DrawerMode::NewTask => "截止时间与提醒",
                        DrawerMode::Card => "卡片设置",
                        DrawerMode::NewCard => "新建卡片",
                    }),
                    view.folded,
                    self.error.as_deref().or(if view.error.is_empty() {
                        None
                    } else {
                        Some(view.error.as_str())
                    }),
                    crate::render::Scene {
                        offset: view.motion_offset(),
                        list_offset: view.list_offset,
                        list_overflow: view.list_content > view.layout_spec.list[3],
                        hovered: view.hovered,
                        drawer_offset: view.drawer_offset(),
                    },
                ) {
                    self.paint_failures = self.paint_failures.saturating_add(1);
                    self.record_runtime_error(format!("绘制失败，等待重建：{error}"));
                }
            }
            Event::Submit(edit) => {
                self.recent = index;
                if self.views[index].drawer.is_some() {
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
            Event::Escape(_) => {
                if self.views[index].wheel_open || self.views[index].calendar_open {
                    self.views[index].popups_close();
                } else {
                    self.close_drawer(index);
                }
            }
            Event::Resize(_) => self.views[index].layout()?,
            Event::Deactivate(_) => self.views[index].popups_close(),
            Event::Appearance(_) => {
                let card = &mut self.snapshot.cards[index];
                if card.theme == 0 {
                    card.dark = platform::system_dark();
                }
                let view = &mut self.views[index];
                view.sync(card)?;
                view.renderer.appearance(view.hwnd, card, view.effects);
                view.redraw();
            }
            Event::Reorder(_, source, target) => {
                if source >= ROW_BASE && target >= ROW_BASE {
                    let source = ((source - ROW_BASE) / 3) as usize;
                    let target = ((target - ROW_BASE) / 3) as usize;
                    let entries = &mut self.snapshot.cards[index].items;
                    if source != target
                        && source < entries.len()
                        && target < entries.len()
                        && entries[source].done == entries[target].done
                    {
                        let entry = entries.remove(source);
                        entries.insert(target, entry);
                        self.views[index].sync(&self.snapshot.cards[index])?;
                        self.save();
                    }
                }
            }
            Event::ControlError(_, error) => {
                self.paint_failures = self.paint_failures.saturating_add(1);
                self.record_runtime_error(error);
            }
            Event::Pointer(_, horizontal, vertical) => {
                let view = &mut self.views[index];
                let dpi = unsafe { GetDpiForWindow(view.hwnd) }.max(96) as i32;
                let dip = vertical * 96 / dpi;
                if view.drawer.is_some() && horizontal >= 0 && dip < view.layout_spec.panel {
                    self.close_drawer(index);
                } else {
                    view.popups_close();
                }
            }
            Event::PopupOutside(_, id) => {
                if ![
                    CLOCK,
                    HOURS,
                    MINUTES,
                    WHEEL,
                    DATE_BUTTON,
                    CALENDAR,
                    MONTH_PREV,
                    MONTH_NEXT,
                    MONTH_LABEL,
                ]
                .contains(&id)
                    && !(DAY_BASE..DAY_BASE + 42).contains(&id)
                {
                    self.views[index].popups_close();
                }
            }
            Event::Scroll(_, id, delta) => self.scroll_ui(index, id, delta, false)?,
            Event::ScrollTo(_, id, value) => self.scroll_ui(index, id, value, true)?,
            Event::Slider(_, ALPHA, value) => {
                self.views[index].staged.alpha = value.clamp(40, 98);
                self.views[index].settings_labels()?;
            }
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
            Event::Command(_, id, notification) => self.ui_command(index, id, notification)?,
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
        self.open_task(index, Some(selected))
    }
    fn open_task(&mut self, index: usize, selected: Option<usize>) -> Result<(), String> {
        let card = &self.snapshot.cards[index];
        let entry = selected.and_then(|selected| card.items.get(selected));
        let name = entry
            .map(|entry| entry.name.as_str())
            .unwrap_or(&card.draft)
            .to_string();
        let (date, time) = crate::deadline::fields(entry.and_then(|entry| entry.due_seconds));
        let reminder = entry.and_then(|entry| entry.minutes);
        let view = &mut self.views[index];
        view.drawer = Some(
            selected
                .map(DrawerMode::Task)
                .unwrap_or(DrawerMode::NewTask),
        );
        view.form_offset = 0;
        view.error.clear();
        view.preview.clear();
        view.popups_close();
        view.reminder = [None, Some(0), Some(5), Some(15), Some(30), Some(60)]
            .iter()
            .position(|value| *value == reminder)
            .unwrap_or(0);
        view.drawer_started = platform::animations_enabled().then(Instant::now);
        platform::set_text(view.control(DRAWER), &name)?;
        platform::set_text(view.control(DATE), &date)?;
        platform::set_text(view.control(TIME), &time)?;
        platform::set_text(
            view.control(REMINDER),
            [
                "不提醒",
                "截止时",
                "提前 5 分钟",
                "提前 15 分钟",
                "提前 30 分钟",
                "提前 1 小时",
            ][view.reminder],
        )?;
        platform::set_text(
            view.control(210),
            "提醒选项仅保存在本地；系统通知尚未接入。",
        )?;
        view.layout()?;
        view.redraw();
        unsafe {
            let _ = SetFocus(view.control(DRAWER));
        }
        Ok(())
    }
    fn open_settings(&mut self, index: usize, create: bool) -> Result<(), String> {
        let mut card = if create {
            Card::default()
        } else {
            self.snapshot.cards[index].clone()
        };
        if card.theme == 3 {
            card.theme = if card.dark { 2 } else { 1 };
        } else if card.theme == 0 {
            card.dark = platform::system_dark();
        }
        let view = &mut self.views[index];
        view.staged = card.clone();
        view.drawer = Some(if create {
            DrawerMode::NewCard
        } else {
            DrawerMode::Card
        });
        view.drawer_started = platform::animations_enabled().then(Instant::now);
        view.form_offset = 0;
        view.error.clear();
        view.preview.clear();
        view.popups_close();
        platform::set_text(view.control(DRAWER), if create { "" } else { &card.name })?;
        view.settings_labels()?;
        view.layout()?;
        view.redraw();
        unsafe {
            let _ = SetFocus(view.control(DRAWER));
        }
        Ok(())
    }
    pub fn close_drawer(&mut self, index: usize) {
        let view = &mut self.views[index];
        view.drawer = None;
        view.drawer_started = None;
        view.popups_close();
        view.error.clear();
        view.preview.clear();
        view.visibility();
        view.redraw();
        unsafe {
            let _ = SetFocus(view.control(QUICK));
        }
    }
    fn save_drawer(&mut self, index: usize) -> Result<(), String> {
        let Some(mode) = self.views[index].drawer else {
            return Ok(());
        };
        let name = platform::text(self.views[index].control(DRAWER))
            .trim()
            .to_string();
        if name.is_empty() {
            self.views[index].error = "请输入名称".into();
            self.views[index].layout()?;
            self.views[index].redraw();
            return Ok(());
        }
        match mode {
            DrawerMode::Task(_) | DrawerMode::NewTask => {
                let due = match crate::deadline::compose(
                    &platform::text(self.views[index].control(DATE)),
                    &platform::text(self.views[index].control(TIME)),
                ) {
                    Ok(due) => due,
                    Err(error) => {
                        self.views[index].error = error;
                        self.views[index].layout()?;
                        self.views[index].redraw();
                        return Ok(());
                    }
                };
                let minutes = if due.is_some() {
                    [None, Some(0), Some(5), Some(15), Some(30), Some(60)]
                        [self.views[index].reminder]
                } else {
                    None
                };
                if let DrawerMode::Task(selected) = mode {
                    if let Some(entry) = self.snapshot.cards[index].items.get_mut(selected) {
                        entry.name = name;
                        if entry.due_seconds != due || entry.minutes != minutes {
                            entry.sent = false;
                        }
                        entry.due_seconds = due;
                        entry.minutes = minutes;
                    }
                } else {
                    self.snapshot.cards[index].items.insert(
                        0,
                        crate::domain::Entry {
                            name,
                            due_seconds: due,
                            minutes,
                            ..Default::default()
                        },
                    );
                    self.snapshot.cards[index].draft.clear();
                }
            }
            DrawerMode::Card => {
                self.views[index].staged.name = name;
                self.snapshot.cards[index] = self.views[index].staged.clone();
            }
            DrawerMode::NewCard => {
                let mut card = self.views[index].staged.clone();
                card.name = name;
                let view = View::create(self.views.len(), &card)?;
                self.views.push(view);
                self.snapshot.cards.push(card);
            }
        }
        self.views[index].sync(&self.snapshot.cards[index])?;
        self.views[index].effects = self.snapshot.cards[index].effects;
        let view = &mut self.views[index];
        view.renderer
            .appearance(view.hwnd, &self.snapshot.cards[index], view.effects);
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
            3 => {
                self.reveal(self.recent)?;
                self.open_settings(self.recent, true)?;
            }
            4 => {
                self.reveal(self.recent)?;
                self.open_settings(self.recent, false)?;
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
            if platform::animations_enabled() {
                view.motion = Some((Instant::now(), true));
            }
            view.layout()?;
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
        view.motion = None;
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
        unsafe {
            SetTimer(
                self.views[0].hwnd,
                1,
                if self
                    .views
                    .iter()
                    .any(|view| view.motion.is_some() || view.drawer_started.is_some())
                {
                    16
                } else {
                    50
                },
                None,
            );
        }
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
            if view.hovered != over {
                view.hovered = over;
                view.redraw();
            }
            if let Some(start) = view.drawer_started {
                if start.elapsed().as_millis() >= 210 {
                    view.drawer_started = None;
                }
                view.layout()?;
                view.redraw();
            }
            let focus = unsafe { GetFocus() };
            let busy = self.menu_open
                || view.drawer.is_some()
                || input::composing(view.control(QUICK))
                || unsafe { !GetCapture().0.is_null() }
                || focus == view.control(DRAWER)
                || focus == view.control(QUICK) && !platform::text(focus).is_empty();
            if let Some((start, opening)) = view.motion {
                if !opening && (over || busy) {
                    view.motion = None;
                    view.layout()?;
                    view.redraw();
                } else if start.elapsed().as_millis() >= 210 {
                    view.motion = None;
                    view.layout()?;
                    view.redraw();
                    if !opening {
                        self.fold(index)?;
                    }
                } else {
                    view.layout()?;
                    view.redraw();
                }
                continue;
            }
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
            } else if view.hide.ready(
                now,
                !over && !busy && view.edge != Edge::None && self.snapshot.cards[index].auto_hide,
                500,
            ) {
                if platform::animations_enabled() {
                    self.views[index].motion = Some((Instant::now(), false));
                    self.views[index].redraw();
                } else {
                    self.fold(index)?;
                }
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
        for view in &mut self.views {
            if view
                .drawer_started
                .is_some_and(|start| start.elapsed().as_millis() >= 210)
            {
                view.drawer_started = None;
                view.layout()?;
                view.redraw();
            }
        }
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
            if message.message == WM_KEYDOWN
                && message.wParam.0 == b'Z' as usize
                && GetKeyState(VK_CONTROL.0 as i32) < 0
            {
                if let Some(index) = self.views.iter().position(|view| view.hwnd == root) {
                    let view = &self.views[index];
                    if view.drawer.is_none() && GetFocus() != view.control(QUICK) {
                        platform::enqueue(Event::Command(root, UNDO, 0));
                        return self.flush_events();
                    }
                }
            }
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

impl Application {
    fn choose(&mut self, index: usize, labels: &[&str]) -> Result<Option<usize>, String> {
        let entries = labels
            .iter()
            .enumerate()
            .map(|(position, label)| (position + 1, (*label).to_string()))
            .collect::<Vec<_>>();
        self.menu_open = true;
        let choice = Menu::overflow(&entries)
            .map_err(|error| error.to_string())?
            .show(self.views[index].hwnd, self.snapshot.cards[index].dark);
        self.menu_open = false;
        let command = choice?.command;
        Ok(if command > 0 {
            Some(command as usize - 1)
        } else {
            None
        })
    }
    fn scroll_ui(
        &mut self,
        index: usize,
        id: u16,
        value: i32,
        absolute: bool,
    ) -> Result<(), String> {
        if [HOURS, MINUTES].contains(&id) {
            let view = &mut self.views[index];
            let (hour, minute) =
                crate::deadline::time(&platform::text(view.control(TIME))).unwrap_or((0, 0));
            let change = if value > 0 { 1 } else { -1 };
            let (hour, minute) = if id == HOURS {
                ((hour as i32 + change).clamp(0, 23) as u16, minute)
            } else {
                (hour, (minute as i32 + change).clamp(0, 59) as u16)
            };
            platform::set_text(view.control(TIME), &format!("{hour:02}:{minute:02}"))?;
            view.update_wheels()?;
            return Ok(());
        }
        let view = &mut self.views[index];
        view.popups_close();
        if view.drawer.is_some() {
            view.form_offset = if absolute {
                value
            } else {
                view.form_offset + value
            };
        } else {
            view.list_offset = if absolute {
                value
            } else {
                view.list_offset + value
            };
        }
        view.layout()?;
        Ok(())
    }
    fn ui_command(&mut self, index: usize, id: u16, notification: u16) -> Result<(), String> {
        if notification == EN_CHANGE as u16 {
            if id == QUICK {
                self.snapshot.cards[index].draft = platform::text(self.views[index].control(QUICK));
                self.dirty_since = Some(Instant::now());
            }
            if id == TIME {
                self.views[index].update_wheels()?;
            }
            return Ok(());
        }
        if id >= ROW_BASE {
            self.recent = index;
            let selected = ((id - ROW_BASE) / 3) as usize;
            let action = (id - ROW_BASE) % 3;
            if selected >= self.snapshot.cards[index].items.len() {
                return Ok(());
            }
            self.views[index].selected = Some(selected);
            if action == 0 {
                self.open_task(index, Some(selected))?;
            } else {
                let entry = &mut self.snapshot.cards[index].items[selected];
                if action == 1 {
                    entry.done = !entry.done;
                } else {
                    entry.star = !entry.star;
                }
                self.views[index].sync(&self.snapshot.cards[index])?;
                self.save();
            }
            return Ok(());
        }
        if (DAY_BASE..DAY_BASE + 42).contains(&id) {
            let date = self.views[index]
                .calendar_dates
                .get((id - DAY_BASE) as usize)
                .copied();
            if let Some((year, month, day)) = date {
                let view = &mut self.views[index];
                if view.calendar_level > 0 {
                    view.month = (year, month);
                    view.calendar_level -= 1;
                    return view.update_calendar();
                }
                platform::set_text(
                    view.control(DATE),
                    &format!("{year:04}-{month:02}-{day:02}"),
                )?;
                view.popups_close();
            }
            return Ok(());
        }
        self.recent = index;
        match id {
            MENU => self.open_settings(index, false)?,
            NEW => self.open_settings(index, true)?,
            ADD => {
                let edit = self.views[index].control(QUICK);
                platform::enqueue(Event::Submit(edit));
            }
            BELL => self.open_task(index, None)?,
            SAVE => self.save_drawer(index)?,
            CANCEL | COLLAPSE => self.close_drawer(index),
            COMPLETED => {
                self.snapshot.cards[index].expanded = !self.snapshot.cards[index].expanded;
                self.views[index].sync(&self.snapshot.cards[index])?;
                self.save();
            }
            REMOVE => {
                if let Some(DrawerMode::Task(selected)) = self.views[index].drawer {
                    let entry = self.snapshot.cards[index].items.remove(selected);
                    self.views[index].removed.push((selected, entry));
                    self.close_drawer(index);
                    self.views[index].sync(&self.snapshot.cards[index])?;
                    self.save();
                }
            }
            UNDO => {
                if let Some((position, entry)) = self.views[index].removed.pop() {
                    let entries = &mut self.snapshot.cards[index].items;
                    entries.insert(position.min(entries.len()), entry);
                    self.views[index].sync(&self.snapshot.cards[index])?;
                    self.save();
                }
            }
            CLOCK => {
                let view = &mut self.views[index];
                view.wheel_open = !view.wheel_open;
                view.calendar_open = false;
                view.update_wheels()?;
                view.layout()?;
            }
            DATE_BUTTON => {
                let view = &mut self.views[index];
                view.calendar_level = 0;
                view.calendar_open = !view.calendar_open;
                view.wheel_open = false;
                if let Ok(Some((year, month, _))) =
                    crate::deadline::date(&platform::text(view.control(DATE)))
                {
                    view.month = (year, month);
                }
                view.update_calendar()?;
                view.layout()?;
            }
            MONTH_LABEL => {
                let view = &mut self.views[index];
                view.calendar_level = (view.calendar_level + 1).min(2);
                view.update_calendar()?;
            }
            MONTH_PREV | MONTH_NEXT => {
                let view = &mut self.views[index];
                let step = match view.calendar_level {
                    0 => 1,
                    1 => 12,
                    _ => 120,
                };
                let serial = view.month.0 as i32 * 12 + view.month.1 as i32 - 1
                    + if id == MONTH_PREV { -step } else { step };
                if (1601 * 12..10000 * 12).contains(&serial) {
                    view.month = ((serial / 12) as u16, (serial % 12 + 1) as u16);
                }
                view.update_calendar()?;
            }
            HOURS | MINUTES => {
                if notification == LBN_SELCHANGE as u16 {
                    let view = &mut self.views[index];
                    let hour = unsafe {
                        SendMessageW(view.control(HOURS), LB_GETCURSEL, WPARAM(0), LPARAM(0))
                    }
                    .0
                    .clamp(0, 23);
                    let minute = unsafe {
                        SendMessageW(view.control(MINUTES), LB_GETCURSEL, WPARAM(0), LPARAM(0))
                    }
                    .0
                    .clamp(0, 59);
                    platform::set_text(view.control(TIME), &format!("{hour:02}:{minute:02}"))?;
                }
            }
            REMINDER => {
                if let Some(choice) = self.choose(
                    index,
                    &[
                        "不提醒",
                        "截止时",
                        "提前 5 分钟",
                        "提前 15 分钟",
                        "提前 30 分钟",
                        "提前 1 小时",
                    ],
                )? {
                    self.views[index].reminder = choice;
                    platform::set_text(
                        self.views[index].control(REMINDER),
                        [
                            "不提醒",
                            "截止时",
                            "提前 5 分钟",
                            "提前 15 分钟",
                            "提前 30 分钟",
                            "提前 1 小时",
                        ][choice],
                    )?;
                }
            }
            PREVIEW => {
                let view = &mut self.views[index];
                match crate::deadline::compose(
                    &platform::text(view.control(DATE)),
                    &platform::text(view.control(TIME)),
                ) {
                    Ok(due) => {
                        view.error.clear();
                        view.preview = if let Some(due) = due {
                            let (date, time) = crate::deadline::fields(Some(due));
                            format!("{date} {time}\n仅本地预览；不会发送系统通知")
                        } else {
                            "未设置截止\n仅本地预览；不会发送系统通知".into()
                        };
                        platform::set_text(view.control(210), &view.preview)?;
                    }
                    Err(error) => {
                        view.error = error;
                        view.redraw();
                    }
                }
            }
            ICON | DARK | TONE | PROGRESS => {
                let labels: &[&str] = match id {
                    ICON => &["清单", "公文包", "叶子", "灵感", "家"],
                    DARK => &["跟随系统", "浅色", "深色"],
                    TONE => &["海蓝", "松绿", "藤紫", "莓红"],
                    _ => &["图标＋进度条", "仅进度条"],
                };
                if let Some(choice) = self.choose(index, labels)? {
                    let view = &mut self.views[index];
                    match id {
                        ICON => view.staged.icon = choice as u8,
                        DARK => {
                            view.staged.theme = choice as u8;
                            view.staged.dark =
                                choice == 2 || choice == 0 && platform::system_dark();
                        }
                        TONE => view.staged.tone = choice as u8,
                        _ => {
                            view.staged.progress_mode =
                                (choice as u8 * 2) + (view.staged.progress_mode % 2)
                        }
                    }
                    view.settings_labels()?;
                }
            }
            AUTO => {
                self.views[index].staged.auto_hide = !self.views[index].staged.auto_hide;
                self.views[index].settings_labels()?;
            }
            SHOW_PROGRESS => {
                self.views[index].staged.progress_mode ^= 1;
                self.views[index].settings_labels()?;
            }
            EFFECTS => {
                self.views[index].staged.effects = !self.views[index].staged.effects;
                self.views[index].settings_labels()?;
            }
            LEFT | RIGHT | TOP => {
                self.close_drawer(index);
                self.dock(
                    index,
                    match id {
                        LEFT => Edge::Left,
                        RIGHT => Edge::Right,
                        _ => Edge::Top,
                    },
                )?;
            }
            LICENSES => self.licenses()?,
            _ => {}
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
