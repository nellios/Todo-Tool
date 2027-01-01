use crate::{
    app::{Application, DRAWER, QUICK},
    docking::Edge,
    domain::FakeServices,
    menu::{Menu, COMMANDS},
    platform,
};
use std::os::windows::fs::MetadataExt;
use std::{path::PathBuf, time::Instant};
use windows::Win32::{
    Foundation::*,
    System::{Diagnostics::ToolHelp::*, Threading::*},
    UI::{Controls::*, HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

pub struct Launch {
    pub database: PathBuf,
    pub mutex: String,
    pub isolated: bool,
    pub phase: Option<String>,
}

impl Launch {
    pub fn parse(arguments: &[String]) -> Result<Self, String> {
        if arguments.is_empty() {
            return Ok(Self {
                database: PathBuf::from(
                    std::env::var_os("LOCALAPPDATA").ok_or("缺少 LOCALAPPDATA")?,
                )
                .join("Todo-Tool-Rust/todo.db"),
                mutex: r"Local\TodoTool.Rust.V1".into(),
                isolated: false,
                phase: None,
            });
        }
        let valid_mode = arguments.len() == 2 && arguments[0] == "--sandbox"
            || arguments.len() == 3
                && arguments[0] == "--smoke"
                && ["write", "read"].contains(&arguments[2].as_str());
        if !valid_mode {
            return Err("参数错误；使用 --sandbox <GUID-N> 或 --smoke <GUID-N> write/read".into());
        }
        let token = arguments[1].to_ascii_lowercase();
        if token.len() != 32 || !token.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err("测试标识必须为 GUID-N".into());
        }
        let root = std::env::temp_dir().join(format!("TodoRust-Prototype-{token}"));
        let phase = arguments.get(2).cloned();
        if phase.as_deref() == Some("write") {
            std::fs::create_dir(&root).map_err(|error| format!("拒绝复用 smoke 目录：{error}"))?;
        }
        if root.exists()
            && std::fs::symlink_metadata(&root)
                .map_err(|error| error.to_string())?
                .file_attributes()
                & 0x400
                != 0
        {
            return Err("拒绝测试目录重解析点".into());
        }
        if phase.as_deref() == Some("read") && !root.join("todo.db").is_file() {
            return Err("缺少 smoke 数据库".into());
        }
        Ok(Self {
            database: root.join("todo.db"),
            mutex: format!(r"Local\TodoTool.Rust.Smoke.{token}"),
            isolated: true,
            phase,
        })
    }
}

pub fn run(app: &mut Application, config: &Launch, phase: &str) -> Result<(), String> {
    ensure(app.is_isolated(), "smoke 必须隔离")?;
    let started = Instant::now();
    while started.elapsed().as_millis() < 1500 {
        app.pump_once()?;
    }
    ensure(app.views.len() == 2, "两张实际卡片")?;
    ensure(
        app.views.iter().all(|view| view.renderer.frames > 0),
        "D2D 实际呈现调用",
    )?;
    let quick = app.views[0].control(QUICK);
    let owner = app.views[0].hwnd;
    let mut checks = vec!["two_real_hwnds", "d2d_end_draw"];
    if phase == "write" {
        unsafe {
            let _ = SetForegroundWindow(owner);
            let _ = SetFocus(quick);
        }
        platform::set_text(quick, "中文任务𠮷🙂")?;
        enter(app, quick, 0)?;
        ensure(app.snapshot.cards[0].items.len() == 1, "Enter 新增一次")?;
        platform::set_text(quick, "候选中文")?;
        unsafe {
            SendMessageW(quick, WM_IME_STARTCOMPOSITION, WPARAM(0), LPARAM(0));
            SendMessageW(quick, WM_KEYDOWN, WPARAM(VK_RETURN.0 as usize), LPARAM(0));
            SendMessageW(quick, WM_IME_ENDCOMPOSITION, WPARAM(0), LPARAM(0));
            SendMessageW(quick, WM_CHAR, WPARAM(13), LPARAM(0));
            SendMessageW(quick, WM_KEYUP, WPARAM(VK_RETURN.0 as usize), LPARAM(0));
        }
        app.flush_events()?;
        ensure(
            app.snapshot.cards[0].items.len() == 1 && platform::text(quick) == "候选中文",
            "合成组字 Enter 不提交/不丢文本",
        )?;
        enter(app, quick, 1 << 30)?;
        ensure(
            app.snapshot.cards[0].items.len() == 1,
            "自动重复 Enter 不提交",
        )?;
        enter(app, quick, 0)?;
        enter(app, quick, 0)?;
        ensure(
            app.snapshot.cards[0].items.len() == 2,
            "连续 Enter 忽略空白",
        )?;
        ensure(unsafe { GetFocus() } == quick, "连续输入保留原生焦点")?;
        checks.extend([
            "synthetic_ime_guard",
            "repeat_and_empty_enter",
            "native_focus",
        ]);
        unsafe {
            SendMessageW(
                app.views[0].control(101),
                LB_SETCURSEL,
                WPARAM(0),
                LPARAM(0),
            );
        }
        app.open_drawer(0)?;
        let drawer = app.views[0].control(DRAWER);
        ensure(unsafe { GetFocus() } == drawer, "抽屉原生焦点")?;
        platform::set_text(drawer, "取消改名")?;
        unsafe {
            SendMessageW(drawer, WM_KEYDOWN, WPARAM(VK_ESCAPE.0 as usize), LPARAM(0));
        }
        app.flush_events()?;
        ensure(
            app.views[0].drawer.is_none() && app.snapshot.cards[0].items[0].name == "候选中文",
            "Esc 取消不改任务",
        )?;
        ensure(unsafe { GetFocus() } == quick, "Esc 焦点归还")?;
        app.open_drawer(0)?;
        platform::set_text(drawer, "候选中文 · 已编辑")?;
        enter(app, drawer, 0)?;
        ensure(
            app.snapshot.cards[0].items[0].name == "候选中文 · 已编辑",
            "抽屉 Enter 保存",
        )?;
        unsafe {
            let _ = SetFocus(quick);
            let message = MSG {
                hwnd: quick,
                message: WM_KEYDOWN,
                wParam: WPARAM(VK_TAB.0 as usize),
                ..Default::default()
            };
            ensure(
                IsDialogMessageW(owner, &message).as_bool(),
                "原生 Tab 消息消费",
            )?;
            ensure(
                GetFocus() != quick && !GetFocus().0.is_null(),
                "原生 Tab 焦点移动",
            )?;
        }
        checks.extend(["drawer_cancel_save_focus", "synthetic_native_tab"]);
        platform::set_text(quick, "撤销原文")?;
        let suffix = platform::wide("追加");
        unsafe {
            SendMessageW(quick, EM_SETSEL, WPARAM(usize::MAX), LPARAM(-1));
            SendMessageW(
                quick,
                EM_REPLACESEL,
                WPARAM(1),
                LPARAM(suffix.as_ptr() as isize),
            );
            ensure(
                SendMessageW(quick, EM_CANUNDO, WPARAM(0), LPARAM(0)).0 != 0,
                "原生文本撤销可用",
            )?;
            SendMessageW(quick, EM_UNDO, WPARAM(0), LPARAM(0));
        }
        ensure(platform::text(quick) == "撤销原文", "原生文本撤销恢复")?;
        platform::set_text(quick, "")?;
        app.flush_events()?;
        app.command(4, false)?;
        ensure(app.views[0].drawer.is_some(), "卡片设置打开抽屉")?;
        platform::set_text(app.views[0].control(DRAWER), "隔离卡片")?;
        enter(app, app.views[0].control(DRAWER), 0)?;
        ensure(app.snapshot.cards[0].name == "隔离卡片", "卡片名称设置保存")?;
        checks.extend(["native_edit_undo", "card_name_settings_drawer"]);
        for command in [110, 111, 111, 111, 112, 112, 110] {
            unsafe {
                SendMessageW(owner, WM_COMMAND, WPARAM(command), LPARAM(0));
            }
            app.flush_events()?;
            platform::enqueue(platform::Event::Paint(owner));
            app.flush_events()?;
        }
        checks.push("theme_alpha_and_solid_render_calls");
        app.dock(0, Edge::Left)?;
        platform::set_text(quick, "编辑暂停收起")?;
        app.flush_events()?;
        unsafe {
            let _ = SetFocus(quick);
        }
        let pause = Instant::now();
        while pause.elapsed().as_millis() < 650 {
            app.pump_once()?;
        }
        ensure(!app.views[0].folded, "真实计时器在输入期间暂停收起")?;
        platform::set_text(quick, "")?;
        app.flush_events()?;
        checks.push("actual_timer_edit_pause");
        for edge in [Edge::Left, Edge::Right, Edge::Top] {
            app.dock(0, edge)?;
            app.dock(1, edge)?;
            app.fold(0);
            app.fold(1);
            let first = platform::rect(app.views[0].hwnd);
            let second = platform::rect(app.views[1].hwnd);
            ensure(
                first.right <= second.left
                    || second.right <= first.left
                    || first.bottom <= second.top
                    || second.bottom <= first.top,
                "两卡实际胶囊不重叠",
            )?;
            ensure(app.views[0].folded && app.views[1].folded, "两卡实际收起")?;
            app.reveal(0)?;
            app.reveal(1)?;
        }
        checks.push("three_edges_two_real_windows");
        for _ in 2..30 {
            app.add_card()?;
        }
        for index in 0..app.views.len() {
            app.dock(index, Edge::Left)?;
            app.fold(index);
        }
        let visible = app
            .views
            .iter()
            .filter(|view| unsafe { IsWindowVisible(view.hwnd) }.as_bool())
            .count();
        ensure(
            visible > 0 && visible < app.views.len(),
            "30 张真实窗口产生溢出",
        )?;
        app.reveal(29)?;
        ensure(
            unsafe { IsWindowVisible(app.views[29].hwnd) }.as_bool() && !app.views[29].folded,
            "隐藏的溢出卡可由命令召回",
        )?;
        app.views.truncate(2);
        app.snapshot.cards.truncate(2);
        app.reveal(0)?;
        app.reveal(1)?;
        checks.push("thirty_real_hwnds_overflow_recall_by_command");
        app.snapshot.cards[0].items[0].star = true;
        platform::set_text(app.views[1].control(QUICK), "隔离草稿𠮷🙂")?;
        app.flush_events()?;
        ensure(app.save(), "临时 SQLite 保存")?;
    } else {
        ensure(app.snapshot.cards[0].items.len() == 2, "跨进程任务恢复")?;
        ensure(
            app.snapshot.cards[0].name == "隔离卡片",
            "跨进程卡片名称恢复",
        )?;
        ensure(
            app.snapshot.cards[0].items[0].name == "候选中文 · 已编辑"
                && app.snapshot.cards[0].items[0].star,
            "跨进程标题星标恢复",
        )?;
        ensure(
            app.snapshot.cards[0].items[1].name == "中文任务𠮷🙂",
            "跨进程非 BMP 文本恢复",
        )?;
        ensure(
            app.snapshot.cards[1].draft == "隔离草稿𠮷🙂"
                && platform::text(app.views[1].control(QUICK)) == "隔离草稿𠮷🙂",
            "跨进程草稿进入原生输入",
        )?;
        checks.push("cross_process_sqlite_restore");
    }
    let menu = Menu::new().map_err(|error| error.to_string())?;
    let (menu_selection, menu_draws) = menu
        .smoke_show(owner, false)
        .map_err(|error| error.to_string())?;
    ensure(menu_selection == 0, "实际菜单定时正常关闭，无命令副作用")?;
    let (dark_selection, dark_draws) = menu
        .smoke_show(owner, true)
        .map_err(|error| error.to_string())?;
    ensure(dark_selection == 0, "深色菜单定时正常关闭")?;
    ensure(unsafe { GetMenuItemCount(menu.0) } == 7, "五命令两分隔")?;
    for (position, &(id, name)) in COMMANDS.iter().enumerate() {
        let mut text = [0_u16; 64];
        let length =
            unsafe { GetMenuStringW(menu.0, position as u32, Some(&mut text), MF_BYPOSITION) };
        ensure(
            String::from_utf16_lossy(&text[..length as usize]) == name,
            "菜单原生标签和顺序",
        )?;
        if id != 0 {
            app.command(id as u32, true)?;
        }
    }
    ensure(app.fake_commands == [1, 2, 3, 4, 5], "fake 菜单单次分发")?;
    let mut services = FakeServices::default();
    services.startup_requests.push(true);
    services.startup_requests.push(false);
    services.tick(&mut [], 0);
    ensure(
        services.notifications.is_empty() && services.startup_requests == [true, false],
        "系统动作 fake",
    )?;
    checks.extend(["menu_labels_order_fake_dispatch", "fake_only_services"]);
    let modules = modules()?;
    let root = config.database.parent().ok_or("缺少临时目录")?;
    let report = serde_json::json!({
        "phase": phase, "pid": std::process::id(), "database": config.database, "mutex": config.mutex,
        "checks": checks, "modules": modules, "elapsed_ms": started.elapsed().as_millis(),
        "menu_draw_callbacks": [menu_draws, dark_draws],
        "windows": app.views.iter().map(|view| serde_json::json!({"hwnd":view.hwnd.0 as usize, "dpi": unsafe { GetDpiForWindow(view.hwnd) }, "d2d_frames":view.renderer.frames, "backdrop_api_succeeded":view.renderer.backdrop})).collect::<Vec<_>>(),
        "physical_ime": "not_tested", "visual_pixels": "not_tested", "clipboard": "not_accessed", "narrator": "not_tested"
    });
    std::fs::write(
        root.join(format!("{phase}.json")),
        serde_json::to_vec_pretty(&report).map_err(|error| error.to_string())?,
    )
    .map_err(|error| error.to_string())?;
    app.quit();
    ensure(app.exiting, "正常保存后退出")?;
    Ok(())
}

fn ensure(condition: bool, message: &str) -> Result<(), String> {
    if condition {
        Ok(())
    } else {
        Err(format!("smoke 失败：{message}"))
    }
}

fn enter(app: &mut Application, edit: HWND, flags: isize) -> Result<(), String> {
    unsafe {
        SendMessageW(
            edit,
            WM_KEYDOWN,
            WPARAM(VK_RETURN.0 as usize),
            LPARAM(flags),
        );
        SendMessageW(edit, WM_CHAR, WPARAM(13), LPARAM(0));
        SendMessageW(edit, WM_KEYUP, WPARAM(VK_RETURN.0 as usize), LPARAM(0));
    }
    app.flush_events()
}

fn modules() -> Result<Vec<String>, String> {
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(
            TH32CS_SNAPMODULE | TH32CS_SNAPMODULE32,
            GetCurrentProcessId(),
        )
        .map_err(|error| error.to_string())?;
        let mut entry = MODULEENTRY32W {
            dwSize: std::mem::size_of::<MODULEENTRY32W>() as u32,
            ..Default::default()
        };
        let mut paths = Vec::new();
        let mut result = Module32FirstW(snapshot, &mut entry);
        while result.is_ok() {
            let length = entry
                .szExePath
                .iter()
                .position(|&unit| unit == 0)
                .unwrap_or(entry.szExePath.len());
            paths.push(String::from_utf16_lossy(&entry.szExePath[..length]));
            result = Module32NextW(snapshot, &mut entry);
        }
        let _ = CloseHandle(snapshot);
        if result.is_err_and(|error| {
            error.code() != windows::core::HRESULT::from_win32(ERROR_NO_MORE_FILES.0)
        }) {
            return Err("无法枚举全部进程模块".into());
        }
        Ok(paths)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reject_invalid_arguments_without_user_path_fallback() {
        for input in [
            vec!["--smoke"],
            vec!["--sandbox", "../Todo-Tool"],
            vec!["--smoke", "bad", "write"],
            vec!["--bundle-smoke", "bad", "read"],
            vec!["--unknown"],
        ] {
            assert!(
                Launch::parse(&input.into_iter().map(str::to_owned).collect::<Vec<_>>()).is_err()
            );
        }
    }
}
