use super::{ensure, enter, inject_fault, Application, Fault, Launch, DRAWER, QUICK};
use crate::{
    docking::Edge,
    menu::Menu,
    platform::{self, Event},
    store::Store,
};
use windows::Win32::{
    Foundation::*,
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

pub(super) const EXPECTED_RUNTIME_FAULTS: u64 = 4;

pub(super) fn run(
    app: &mut Application,
    config: &Launch,
) -> Result<(Vec<&'static str>, serde_json::Value), String> {
    let baseline = app.runtime_failures;
    let reveal = reveal_failure_recovery(app)?;
    ensure(
        app.runtime_failures == baseline + 2,
        "展开回归仅两次预期事件边界错误",
    )?;
    let ime = lost_ime_keyup(app)?;
    let hidden = hidden_cards(app)?;
    let overflow = overflow_menus(app)?;
    let recent = recent_tray_settings(app)?;
    ensure(
        app.runtime_failures == baseline + 2,
        "交互回归没有意外 API 错误",
    )?;
    let recovery = save_cursor_window_recovery(app, config)?;
    ensure(
        app.runtime_failures == baseline + EXPECTED_RUNTIME_FAULTS,
        "展开两次与保存恢复两次预期运行期故障",
    )?;
    Ok((
        vec![
            "reveal_failure_state_and_retry",
            "ime_focus_lost_keyup",
            "hidden_cards_stay_hidden",
            "overflow_native_6_7_8_all_selections",
            "tray_recent_second_third",
            "save_lock_cursor_window_recovery",
        ],
        serde_json::json!({
            "ime": ime, "hidden": hidden, "overflow": overflow,
            "recent": recent, "recovery": recovery,
            "reveal_recovery": reveal,
        }),
    ))
}

fn rectangle(rect: RECT) -> [i32; 4] {
    [rect.left, rect.top, rect.right, rect.bottom]
}

fn reveal_state(app: &Application, index: usize) -> serde_json::Value {
    let view = &app.views[index];
    let style = unsafe { GetWindowLongPtrW(view.hwnd, GWL_STYLE) };
    serde_json::json!({
        "index": index, "hwnd": view.hwnd.0 as usize,
        "folded": view.folded, "hidden": view.hidden, "overflow": view.overflow,
        "expanded_rect": rectangle(view.expanded_rect),
        "rect": rectangle(platform::rect(view.hwnd)), "style": style,
        "visible": unsafe { IsWindowVisible(view.hwnd) }.as_bool(),
        "resizable": style & WS_THICKFRAME.0 as isize != 0,
        "main_controls_visible": (100..=117).filter(|id| ![105, 106, 107].contains(id))
            .all(|id| unsafe { IsWindowVisible(view.control(id)) }.as_bool()),
        "children": (100..=117).map(|id| {
            let child = view.control(id);
            serde_json::json!({
                "id": id, "hwnd": child.0 as usize,
                "visible": unsafe { IsWindowVisible(child) }.as_bool(),
                "visible_style": unsafe { GetWindowLongPtrW(child, GWL_STYLE) }
                    & WS_VISIBLE.0 as isize != 0,
            })
        }).collect::<Vec<_>>(),
    })
}

fn reveal_failure_recovery(app: &mut Application) -> Result<serde_json::Value, String> {
    let expected_error =
        windows::core::Error::from_hresult(windows::core::HRESULT(0x80004005_u32 as i32))
            .to_string();
    let mut recalls = Vec::new();
    let mut fold_failure = None;
    for mode in ["overflow_click", "overflow_selection", "hidden_show_all"] {
        app.flush_events()?;
        let index = if mode == "hidden_show_all" {
            app.reveal(0)?;
            app.fold(0)?;
            app.hide_card(0);
            0
        } else {
            app.views
                .iter()
                .position(|view| view.folded && !view.hidden && !view.overflow.is_empty())
                .ok_or("缺少真实溢出入口，不能执行展开恢复回归")?
        };
        let hwnd = app.views[index].hwnd;
        let members = app.views[index].overflow.clone();
        let menu = if mode == "overflow_selection" {
            let entries = members
                .iter()
                .map(|&member| (1000 + member, app.snapshot.cards[member].name.clone()))
                .collect::<Vec<_>>();
            Some(Menu::overflow(&entries).map_err(|error| error.to_string())?)
        } else {
            None
        };
        let choice = if let Some(menu) = &menu {
            let outcome = menu.smoke_select(hwnd, false, 0)?;
            ensure(
                members.first() == Some(&index) && outcome.command == (1000 + index) as u32,
                "真实溢出菜单选择其入口卡",
            )?;
            outcome.command
        } else {
            0
        };
        app.flush_events()?;
        let before = reveal_state(app, index);
        let expanded = app.views[index].expanded_rect;
        let dpi = unsafe { windows::Win32::UI::HiDpi::GetDpiForWindow(hwnd) }.max(96);
        ensure(
            app.views[index].folded
                && app.views[index].hidden == (mode == "hidden_show_all")
                && expanded.right - expanded.left >= crate::docking::pixels(354, dpi)
                && expanded.bottom - expanded.top >= crate::docking::pixels(464, dpi)
                && before["rect"] != before["expanded_rect"]
                && before["main_controls_visible"] == false,
            "故障前确实为真实收起窗口",
        )?;
        let failures = app.runtime_failures;
        let storage_error = app.error.clone();
        inject_fault(Fault::WindowPosition);
        let error = if mode == "overflow_selection" {
            app.select_overflow(&members, choice)
                .err()
                .ok_or("溢出召回未触发预期定位错误")?
        } else {
            if mode == "hidden_show_all" {
                platform::enqueue(Event::ShowAll);
            } else {
                unsafe {
                    SendMessageW(hwnd, WM_LBUTTONUP, WPARAM(0), LPARAM(0));
                }
            }
            app.flush_events()?;
            app.ui_error.clone().ok_or("事件边界未保留定位错误")?
        };
        app.flush_events()?;
        let after_failure = reveal_state(app, index);
        ensure(
            error == expected_error
                && app.error == storage_error
                && !app.exiting
                && app.runtime_failures == failures + u64::from(mode != "overflow_selection")
                && after_failure == before,
            &format!("展开失败保留状态、样式、控件和原错：{mode} {error}"),
        )?;
        app.fold(index)?;
        ensure(
            reveal_state(app, index) == before,
            "展开失败后重复 fold 不把胶囊矩形写入 expanded_rect",
        )?;
        if let Some(menu) = &menu {
            let outcome = menu.smoke_select(hwnd, false, 0)?;
            ensure(outcome.command == choice, "重试原生溢出菜单仍返回同一卡")?;
            app.select_overflow(&members, outcome.command)?;
        } else if mode == "hidden_show_all" {
            platform::enqueue(Event::ShowAll);
        } else {
            unsafe {
                SendMessageW(hwnd, WM_LBUTTONUP, WPARAM(0), LPARAM(0));
            }
        }
        app.flush_events()?;
        let after_retry = reveal_state(app, index);
        ensure(
            !app.views[index].folded
                && !app.views[index].hidden
                && app.views[index].overflow.is_empty()
                && after_retry["expanded_rect"] == before["expanded_rect"]
                && after_retry["rect"] == before["expanded_rect"]
                && after_retry["main_controls_visible"] == true
                && after_retry["resizable"] == true
                && after_retry["visible"] == true
                && app.runtime_failures == failures + u64::from(mode != "overflow_selection"),
            "再次正常召回恢复原展开矩形、窗口样式和子控件",
        )?;
        if mode == "overflow_click" {
            inject_fault(Fault::WindowPosition);
            let error = app.fold(index).err().ok_or("折叠未触发定位错误")?;
            let after_fold_failure = reveal_state(app, index);
            ensure(
                error == expected_error && after_fold_failure == after_retry,
                "相邻 fold 失败同样保留原展开状态和样式",
            )?;
            fold_failure = Some(serde_json::json!({
                "error": error, "before": after_retry, "after_failure": after_fold_failure,
            }));
            app.fold(index)?;
            ensure(
                app.views[index].folded
                    && serde_json::json!(rectangle(app.views[index].expanded_rect))
                        == before["expanded_rect"],
                "折叠重试仍保留正常展开矩形",
            )?;
        }
        recalls.push(serde_json::json!({
            "mode": mode, "command": choice, "error": error,
            "before": before, "after_failure": after_failure, "after_retry": after_retry,
        }));
    }
    Ok(serde_json::json!({"recalls": recalls, "fold_failure": fold_failure}))
}

fn lost_ime_keyup(app: &mut Application) -> Result<serde_json::Value, String> {
    app.reveal(0)?;
    app.reveal(1)?;
    let original = app.snapshot.cards[1].clone();
    let first = app.views[0].control(QUICK);
    let second = app.views[1].control(QUICK);
    platform::set_text(second, "失焦候选")?;
    unsafe {
        let _ = SetFocus(second);
        ensure(GetFocus() == second, "IME 序列起始焦点为第二卡")?;
        SendMessageW(second, WM_IME_STARTCOMPOSITION, WPARAM(0), LPARAM(0));
        SendMessageW(second, WM_KEYDOWN, WPARAM(VK_RETURN.0 as usize), LPARAM(0));
        SendMessageW(second, WM_IME_ENDCOMPOSITION, WPARAM(0), LPARAM(0));
        let _ = SetFocus(first);
        ensure(GetFocus() == first, "候选 Enter 后焦点确实转移")?;
        SendMessageW(first, WM_KEYUP, WPARAM(VK_RETURN.0 as usize), LPARAM(0));
        let _ = SetFocus(second);
        ensure(GetFocus() == second, "丢失 KeyUp 后焦点确实返回")?;
    }
    app.flush_events()?;
    let count = app.snapshot.cards[1].items.len();
    enter(app, second, 1 << 30)?;
    ensure(
        app.snapshot.cards[1].items.len() == count,
        "失焦回来仍拦截同次按键重复",
    )?;
    enter(app, second, 0)?;
    ensure(
        app.snapshot.cards[1].items.len() == count + 1
            && app.snapshot.cards[1].items[0].name == "失焦候选",
        "丢失 KeyUp 后新 Enter 不被吞",
    )?;
    let evidence = serde_json::json!({
        "first_hwnd": first.0 as usize, "second_hwnd": second.0 as usize,
        "focus_after_return": unsafe { GetFocus() }.0 as usize,
        "items_before": count, "items_after_new_enter": app.snapshot.cards[1].items.len(),
        "submitted_text": app.snapshot.cards[1].items[0].name,
    });
    app.snapshot.cards[1] = original;
    app.views[1].sync(&app.snapshot.cards[1])?;
    app.flush_events()?;
    Ok(evidence)
}

fn visibility(app: &Application) -> Vec<serde_json::Value> {
    app.views
        .iter()
        .enumerate()
        .map(|(index, view)| {
            serde_json::json!({
                "card_index": index, "hwnd": view.hwnd.0 as usize,
                "hidden": view.hidden, "folded": view.folded,
                "visible": unsafe { IsWindowVisible(view.hwnd) }.as_bool(),
            })
        })
        .collect()
}

fn hidden_cards(app: &mut Application) -> Result<serde_json::Value, String> {
    app.dock(0, Edge::Left)?;
    app.dock(1, Edge::Left)?;
    app.fold(0)?;
    app.fold(1)?;
    app.command(2, false)?;
    app.reveal(0)?;
    ensure(
        unsafe { IsWindowVisible(app.views[0].hwnd) }.as_bool(),
        "单卡召回可见",
    )?;
    for view in app.views.iter().skip(1) {
        ensure(
            view.hidden && !unsafe { IsWindowVisible(view.hwnd) }.as_bool(),
            "主动隐藏卡未被布局重新显示",
        )?;
    }
    let after_recall = visibility(app);
    app.fold(0)?;
    ensure(
        app.views
            .iter()
            .skip(1)
            .all(|view| view.hidden && !unsafe { IsWindowVisible(view.hwnd) }.as_bool()),
        "再次重排仍保留主动隐藏",
    )?;
    Ok(serde_json::json!({
        "after_single_recall": after_recall, "after_refold": visibility(app),
    }))
}

fn overflow_menus(app: &mut Application) -> Result<Vec<serde_json::Value>, String> {
    app.reveal(0)?;
    let mut evidence = Vec::new();
    for count in [6, 7, 8] {
        let members: Vec<usize> = (1..=count).collect();
        let entries = members
            .iter()
            .map(|&member| (1000 + member, format!("溢出卡片 {}", member + 1)))
            .collect::<Vec<_>>();
        let menu = Menu::overflow(&entries).map_err(|error| error.to_string())?;
        for (position, &(id, _)) in entries.iter().enumerate() {
            app.command(2, false)?;
            app.reveal(0)?;
            let outcome = menu.smoke_select(app.views[0].hwnd, false, position)?;
            ensure(
                outcome.command == id as u32 && !outcome.owner_draw,
                &format!("原生溢出菜单逐项选择 ID：count={count} pos={position} expected={id} actual={} trace={:?}", outcome.command, outcome.trace),
            )?;
            let mut items = Vec::new();
            for (item_position, (expected_id, expected_label)) in entries.iter().enumerate() {
                let mut text = [0_u16; 128];
                let mut info = MENUITEMINFOW {
                    cbSize: std::mem::size_of::<MENUITEMINFOW>() as u32,
                    fMask: MIIM_FTYPE | MIIM_ID,
                    ..Default::default()
                };
                unsafe {
                    GetMenuItemInfoW(menu.handle, item_position as u32, true, &mut info)
                        .map_err(|error| error.to_string())?;
                    let length = GetMenuStringW(
                        menu.handle,
                        item_position as u32,
                        Some(&mut text),
                        MF_BYPOSITION,
                    );
                    ensure(
                        String::from_utf16_lossy(&text[..length as usize]) == *expected_label,
                        "6/7/8 溢出原生标签不被重写",
                    )?;
                    items.push(serde_json::json!({
                        "position": item_position, "id": info.wID, "type": info.fType.0,
                        "label": String::from_utf16_lossy(&text[..length as usize]),
                    }));
                }
                ensure(
                    info.wID == *expected_id as u32 && info.fType == MFT_STRING,
                    "6/7/8 溢出类型和 ID 保留",
                )?;
            }
            app.select_overflow(&members, outcome.command)?;
            let selected = id - 1000;
            ensure(
                !app.views[selected].hidden
                    && !app.views[selected].folded
                    && unsafe { IsWindowVisible(app.views[selected].hwnd) }.as_bool(),
                "溢出选择召回对应 HWND",
            )?;
            evidence.push(serde_json::json!({
                "count": count, "position": position, "command": outcome.command,
                "owner_draw": outcome.owner_draw, "trace": outcome.trace, "items": items,
                "recalled_index": selected, "hwnd": app.views[selected].hwnd.0 as usize,
                "hidden": app.views[selected].hidden, "folded": app.views[selected].folded,
                "visible": unsafe { IsWindowVisible(app.views[selected].hwnd) }.as_bool(),
            }));
        }
    }
    Ok(evidence)
}

fn recent_tray_settings(app: &mut Application) -> Result<Vec<serde_json::Value>, String> {
    let mut evidence = Vec::new();
    for index in [1, 2] {
        app.reveal(index)?;
        unsafe {
            let _ = SetForegroundWindow(app.views[index].hwnd);
            let _ = SetFocus(app.views[index].control(QUICK));
        }
        let activated_focus = unsafe { GetFocus() };
        ensure(
            activated_focus == app.views[index].control(QUICK),
            "托盘回归前原生焦点确实位于目标卡",
        )?;
        platform::set_text(app.views[index].control(QUICK), "最近卡片操作")?;
        app.flush_events()?;
        ensure(app.recent == index, "第二/第三卡原生焦点更新 recent")?;
        let settings_position = crate::menu::COMMANDS
            .iter()
            .position(|&(command, _)| command == 4)
            .ok_or("托盘缺少卡片设置命令")?;
        let card_count = app.views.len();
        crate::menu::arm_smoke_selection(settings_position);
        unsafe {
            SendMessageW(
                app.views[0].hwnd,
                WM_APP + 10,
                WPARAM(0),
                LPARAM(WM_CONTEXTMENU as isize),
            );
        }
        app.flush_events()?;
        ensure(
            app.views.len() == card_count
                && app.recent == index
                && app.views[index].drawer.is_some()
                && app.views[0].drawer.is_none(),
            &format!("真实托盘回调事件不覆盖 recent：expected={index} recent={} drawer_target={} drawer_first={} error={:?}", app.recent, app.views[index].drawer.is_some(), app.views[0].drawer.is_some(), app.ui_error),
        )?;
        let name = format!("最近卡片 {}", index + 1);
        platform::set_text(app.views[index].control(DRAWER), &name)?;
        enter(app, app.views[index].control(DRAWER), 0)?;
        ensure(
            app.snapshot.cards[index].name == name && app.snapshot.cards[0].name == "隔离卡片",
            "托盘设置只修改最近卡名称",
        )?;
        evidence.push(serde_json::json!({
            "expected_recent": index, "actual_recent": app.recent,
            "activated_focus": activated_focus.0 as usize,
            "settings_position": settings_position, "card_count_before": card_count,
            "card_count_after": app.views.len(), "saved_name": app.snapshot.cards[index].name,
            "first_card_name": app.snapshot.cards[0].name,
        }));
    }
    Ok(evidence)
}

fn save_cursor_window_recovery(
    app: &mut Application,
    config: &Launch,
) -> Result<serde_json::Value, String> {
    app.reveal(0)?;
    let blocked = Store::open(&config.database)?;
    blocked.smoke_exclusive(true)?;
    platform::set_text(app.views[0].control(QUICK), "保存失败恢复草稿𠮷")?;
    app.flush_events()?;
    ensure(!app.save(), "排他锁确实导致 SQLite 保存失败")?;
    let storage_error = app.error.clone();
    app.quit();
    ensure(!app.exiting, "保存失败拒绝退出")?;
    let exit_refused = !app.exiting;
    let failures = app.runtime_failures;
    inject_fault(Fault::Cursor);
    platform::enqueue(Event::Timer);
    app.flush_events()?;
    ensure(
        app.runtime_failures == failures + 1 && !app.exiting && app.error == storage_error,
        "光标错误不退出且不覆盖存储错误",
    )?;
    inject_fault(Fault::WindowPosition);
    platform::enqueue(Event::Dpi(
        app.views[0].hwnd,
        platform::rect(app.views[0].hwnd),
    ));
    app.flush_events()?;
    ensure(
        app.runtime_failures == failures + 2 && !app.exiting && app.error == storage_error,
        "窗口局部错误被主循环边界保留",
    )?;
    ensure(
        unsafe { IsWindow(app.views[0].hwnd) }.as_bool()
            && unsafe { IsWindowVisible(app.views[0].hwnd) }.as_bool(),
        "写失败与 API 故障后真实窗口仍存活",
    )?;
    ensure(
        app.snapshot.cards[0].draft == "保存失败恢复草稿𠮷",
        "内存修改仍在",
    )?;
    blocked.smoke_exclusive(false)?;
    ensure(app.save() && !app.exiting, "解锁后原进程成功保存")?;
    ensure(
        Store::open(&config.database)?.load()?.cards[0].draft == "保存失败恢复草稿𠮷",
        "解锁保存后连接重开恢复",
    )?;
    Ok(serde_json::json!({
        "database": config.database, "storage_error": storage_error,
        "exit_refused": exit_refused, "runtime_failures_before": failures,
        "runtime_failures_after": app.runtime_failures, "ui_error": app.ui_error,
        "window_alive": unsafe { IsWindow(app.views[0].hwnd) }.as_bool(),
        "window_visible": unsafe { IsWindowVisible(app.views[0].hwnd) }.as_bool(),
        "saved_draft": app.snapshot.cards[0].draft, "storage_error_after_unlock": app.error,
    }))
}
