use super::{ensure, enter, paint_checked};
use crate::{
    app::Application,
    domain::{Card, Entry},
    platform::{self, Event},
    style::{self, Palette},
    view::*,
};
use windows::Win32::{
    Foundation::*,
    UI::{Controls::*, HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

fn click(app: &mut Application, id: u16) -> Result<(), String> {
    unsafe {
        SendMessageW(app.views[0].control(id), BM_CLICK, WPARAM(0), LPARAM(0));
    }
    app.flush_events()
}
fn set(app: &mut Application, id: u16, text: &str) -> Result<(), String> {
    platform::set_text(app.views[0].control(id), text)?;
    app.flush_events()
}
pub(super) fn run(app: &mut Application) -> Result<serde_json::Value, String> {
    let baseline = app.snapshot.cards[0].clone();
    let failures = app.runtime_failures;
    let paints = app.paint_failures;
    let owner = app.views[0].hwnd;
    let mut card = Card {
        name: baseline.name.clone(),
        ..Default::default()
    };
    card.items = (0..80)
        .map(|index| Entry {
            name: if index == 0 {
                "长中文标题与 emoji 𠮷🙂，用实际字体测量换行，不能固定单行高度。".repeat(3)
            } else {
                format!("合成任务 {index}")
            },
            ..Default::default()
        })
        .collect();
    app.snapshot.cards[0] = card;
    app.views[0].sync(&app.snapshot.cards[0])?;
    app.flush_events()?;
    let dpi = unsafe { GetDpiForWindow(owner) }.max(96);
    let bounds = platform::rect(owner);
    ensure(
        bounds.right - bounds.left == crate::docking::pixels(354, dpi)
            && bounds.bottom - bounds.top == crate::docking::pixels(464, dpi),
        "真实初始窗口按 DPI 换算",
    )?;
    let spec = app.views[0].layout_spec;
    ensure(
        spec.quick[1] == spec.height - 88 && spec.list[1] == 62 && spec.panel == 40,
        "主布局上下层级",
    )?;
    ensure(app.views[0].row_indices().len() == 80, "80 条独立任务控件")?;
    let row = platform::rect(app.views[0].control(ROW_BASE));
    ensure(
        row.bottom - row.top > crate::docking::pixels(66, dpi),
        "长中文与 emoji 真实测量多行",
    )?;
    ensure(
        unsafe { IsWindowVisible(app.views[0].control(SCROLL)) }.as_bool(),
        "待办溢出显示内容滚动条",
    )?;
    for id in [DARK, ALPHA, EFFECTS, LEFT, RIGHT, TOP, PROGRESS, LICENSES] {
        ensure(
            !unsafe { IsWindowVisible(app.views[0].control(id)) }.as_bool(),
            "主界面无实验按钮",
        )?;
    }
    for dark in [false, true] {
        for tone in 0..4 {
            app.snapshot.cards[0].dark = dark;
            app.snapshot.cards[0].tone = tone;
            app.views[0].sync(&app.snapshot.cards[0])?;
            paint_checked(app, 0)?;
            let palette = Palette::new(&app.snapshot.cards[0]);
            let row_palette = app.views[0]
                .control_palette(ROW_BASE)
                .ok_or("缺少真实任务行主题")?;
            ensure(
                row_palette.ink == palette.ink
                    && row_palette.surface == palette.surface
                    && row_palette.tone == palette.tone,
                "新建任务子控件同步八种主题",
            )?;
            if !palette.contrast {
                ensure(
                    palette.tone
                        == if dark {
                            style::DARK[tone as usize]
                        } else {
                            style::LIGHT[tone as usize]
                        },
                    "八种强调色",
                )?;
            }
        }
    }
    click(app, ROW_BASE + 2)?;
    ensure(app.snapshot.cards[0].items[0].star, "行内星标操作")?;
    click(app, ROW_BASE + 1)?;
    ensure(
        app.snapshot.cards[0].items[0].done && app.views[0].control(ROW_BASE).0.is_null(),
        "行内完成并按完成折叠",
    )?;
    click(app, COMPLETED)?;
    ensure(
        !app.views[0].control(ROW_BASE).0.is_null(),
        "已完成展开后可达",
    )?;
    ensure(
        unsafe {
            SendMessageW(
                app.views[0].control(ROW_BASE + 1),
                BM_GETCHECK,
                WPARAM(0),
                LPARAM(0),
            )
        }
        .0 == BST_CHECKED.0 as isize,
        "原生 checkbox 状态对应模型",
    )?;
    click(app, ROW_BASE + 1)?;
    app.views[0].list_offset = 0;
    app.views[0].layout()?;
    let scroll = app.views[0].control(SCROLL);
    unsafe {
        SendMessageW(scroll, WM_LBUTTONDOWN, WPARAM(1), LPARAM(5 | (250 << 16)));
        SendMessageW(scroll, WM_MOUSEMOVE, WPARAM(1), LPARAM(5 | (290 << 16)));
        SendMessageW(scroll, WM_LBUTTONUP, WPARAM(0), LPARAM(5 | (290 << 16)));
    }
    app.flush_events()?;
    ensure(app.views[0].list_offset > 0, "真实细滚动条消息拖动改变偏移")?;
    platform::enqueue(Event::ScrollTo(owner, SCROLL, 0));
    app.flush_events()?;
    click(app, ROW_BASE)?;
    set(app, DRAWER, "取消不保存")?;
    set(app, DATE, "2024-02-29")?;
    set(app, TIME, "23:59")?;
    unsafe {
        let _ = SetFocus(app.views[0].control(TIME));
    }
    app.flush_events()?;
    ensure(!app.views[0].wheel_open, "输入时间及聚焦不打开滚轴")?;
    click(app, CLOCK)?;
    ensure(app.views[0].wheel_open, "仅时钟按钮打开滚轴")?;
    let wheel = platform::rect(app.views[0].control(WHEEL));
    ensure(
        (wheel.right - wheel.left - crate::docking::pixels(176, dpi)).abs() <= 1
            && (wheel.bottom - wheel.top - crate::docking::pixels(112, dpi)).abs() <= 1,
        "真实滚轴 176×112 DIP",
    )?;
    unsafe {
        SendMessageW(
            app.views[0].control(TIME),
            WM_KEYDOWN,
            WPARAM(VK_ESCAPE.0 as usize),
            LPARAM(0),
        );
    }
    app.flush_events()?;
    ensure(
        !app.views[0].wheel_open && app.views[0].drawer.is_some(),
        "Esc 先关滚轴",
    )?;
    unsafe {
        SendMessageW(
            app.views[0].control(TIME),
            WM_KEYDOWN,
            WPARAM(VK_ESCAPE.0 as usize),
            LPARAM(0),
        );
    }
    app.flush_events()?;
    ensure(
        app.views[0].drawer.is_none() && app.snapshot.cards[0].items[0].name != "取消不保存",
        "第二次 Esc 取消抽屉",
    )?;
    click(app, ROW_BASE)?;
    set(app, DATE, "2023-02-29")?;
    set(app, TIME, "23:59")?;
    click(app, SAVE)?;
    ensure(
        app.views[0].drawer.is_some() && !app.views[0].error.is_empty(),
        "非法闰日不保存",
    )?;
    set(app, DATE, "2024-02-29")?;
    set(app, TIME, "24:00")?;
    click(app, SAVE)?;
    ensure(app.views[0].drawer.is_some(), "非法 HH:mm 不保存")?;
    set(app, TIME, "12:34")?;
    crate::menu::arm_smoke_selection(2);
    click(app, REMINDER)?;
    click(app, SAVE)?;
    let due = app.snapshot.cards[0].items[0].due_seconds;
    ensure(
        due.is_some() && app.snapshot.cards[0].items[0].minutes == Some(5),
        "可选日期与提醒参数保存",
    )?;
    app.snapshot.cards[0].items[0].sent = true;
    click(app, ROW_BASE)?;
    set(app, DRAWER, "只编辑标题")?;
    click(app, SAVE)?;
    ensure(
        app.snapshot.cards[0].items[0].due_seconds == due && app.snapshot.cards[0].items[0].sent,
        "只改标题不重置截止和送达状态",
    )?;
    click(app, ROW_BASE)?;
    click(app, DATE_BUTTON)?;
    ensure(app.views[0].calendar_open, "主题日历可打开")?;
    click(app, MONTH_LABEL)?;
    ensure(
        app.views[0].calendar_level == 1 && app.views[0].calendar_dates.len() == 12,
        "日历标题进入月份选择",
    )?;
    click(app, MONTH_LABEL)?;
    ensure(app.views[0].calendar_level == 2, "日历标题进入十年选择")?;
    click(app, MONTH_NEXT)?;
    click(app, MONTH_PREV)?;
    let year = app.views[0]
        .calendar_dates
        .iter()
        .position(|date| date.0 == 2024)
        .ok_or("十年页缺少年份")?;
    click(app, DAY_BASE + year as u16)?;
    click(app, DAY_BASE + 1)?;
    ensure(
        app.views[0].calendar_level == 0 && app.views[0].month == (2024, 2),
        "年月选择回到闰月",
    )?;
    let first = crate::deadline::weekday(2024, 2);
    let leap = DAY_BASE + first + 28;
    click(app, leap)?;
    ensure(
        !app.views[0].calendar_open && platform::text(app.views[0].control(DATE)) == "2024-02-29",
        "日历选择闰日后关闭",
    )?;
    click(app, CLOCK)?;
    unsafe {
        SendMessageW(
            app.views[0].control(DRAWER),
            WM_LBUTTONDOWN,
            WPARAM(1),
            LPARAM(0),
        );
        SendMessageW(
            app.views[0].control(DRAWER),
            WM_LBUTTONUP,
            WPARAM(0),
            LPARAM(0),
        );
    }
    app.flush_events()?;
    ensure(!app.views[0].wheel_open, "原生控件外点关闭滚轴")?;
    set(app, DATE, "")?;
    set(app, TIME, "bad")?;
    click(app, SAVE)?;
    ensure(
        app.snapshot.cards[0].items[0].due_seconds.is_none()
            && app.snapshot.cards[0].items[0].minutes.is_none(),
        "空日期保存取消截止且不强制解析时间",
    )?;
    click(app, ROW_BASE)?;
    click(app, REMOVE)?;
    ensure(app.snapshot.cards[0].items.len() == 79, "删除任务")?;
    click(app, UNDO)?;
    ensure(
        app.snapshot.cards[0].items.len() == 80
            && app.snapshot.cards[0].items[0].name == "只编辑标题",
        "撤销恢复任务及位置",
    )?;
    let unchanged = app.snapshot.cards[0].clone();
    app.command(4, false)?;
    let slider = app.views[0].control(ALPHA);
    ensure(
        unsafe { IsWindowVisible(app.views[0].control(FORM_SCROLL)) }.as_bool(),
        "设置溢出显示细滚动条",
    )?;
    let thumb = platform::rect(slider);
    let horizontal = (thumb.right - thumb.left) / 2;
    unsafe {
        SendMessageW(
            slider,
            WM_LBUTTONDOWN,
            WPARAM(1),
            LPARAM(horizontal as isize | (16 << 16)),
        );
        SendMessageW(
            slider,
            WM_LBUTTONUP,
            WPARAM(0),
            LPARAM(horizontal as isize | (16 << 16)),
        );
    }
    app.flush_events()?;
    let midpoint = app.views[0].staged.alpha;
    ensure(
        (68..=70).contains(&midpoint),
        "连续 slider 鼠标消息可选中间值",
    )?;
    unsafe {
        let _ = SetFocus(slider);
        SendMessageW(slider, WM_KEYDOWN, WPARAM(VK_RIGHT.0 as usize), LPARAM(0));
        SendMessageW(slider, WM_KEYUP, WPARAM(VK_RIGHT.0 as usize), LPARAM(0));
    }
    app.flush_events()?;
    ensure(
        app.views[0].staged.alpha == midpoint + 1,
        "原生 slider 右键增加一整数",
    )?;
    click(app, CANCEL)?;
    ensure(app.snapshot.cards[0] == unchanged, "取消设置不修改模型")?;
    app.command(4, false)?;
    enter(app, app.views[0].control(CANCEL), 0)?;
    ensure(
        app.views[0].drawer.is_none() && app.snapshot.cards[0] == unchanged,
        "原生按钮 Enter 取消且不保存",
    )?;
    app.command(4, false)?;
    let started = std::time::Instant::now();
    while started.elapsed().as_millis() < 260 {
        app.pump_once()?;
    }
    ensure(
        app.views[0].drawer_started.is_none() && app.views[0].drawer_offset() == 0.0,
        &format!(
            "抽屉210ms后归位；系统禁用动效时直接归位：elapsed={} offset={} pending={:?}",
            started.elapsed().as_millis(),
            app.views[0].drawer_offset(),
            app.views[0]
                .drawer_started
                .map(|start| start.elapsed().as_millis())
        ),
    )?;
    platform::enqueue(Event::ScrollTo(owner, FORM_SCROLL, 9999));
    app.flush_events()?;
    ensure(
        app.views[0].form_offset == app.views[0].form_content - app.views[0].layout_spec.form[3],
        "设置表单能滚到底部",
    )?;
    click(app, CANCEL)?;
    app.snapshot.cards[0] = baseline.clone();
    app.views[0].sync(&baseline)?;
    ensure(
        !unsafe { IsWindowVisible(app.views[0].control(SCROLL)) }.as_bool(),
        "少量待办无溢出隐藏细滚动条",
    )?;
    app.command(4, false)?;
    let slider = app.views[0].control(ALPHA);
    unsafe {
        SendMessageW(slider, TBM_SETPOS, WPARAM(1), LPARAM(67));
        SendMessageW(owner, WM_HSCROLL, WPARAM(0), LPARAM(slider.0 as isize));
    }
    app.flush_events()?;
    enter(app, app.views[0].control(DRAWER), 0)?;
    ensure(app.snapshot.cards[0].alpha == 67, "保存非三档透明度")?;
    let persistent_due = crate::deadline::compose("2032-02-29", "09:03")?;
    app.snapshot.cards[0].items[0].due_seconds = persistent_due;
    app.snapshot.cards[0].items[0].minutes = Some(15);
    app.snapshot.cards[0].tone = 2;
    app.snapshot.cards[0].icon = 3;
    app.views[0].sync(&app.snapshot.cards[0])?;
    ensure(app.save(), "新增兼容字段临时 SQLite 保存")?;
    ensure(
        app.runtime_failures == failures && app.paint_failures == paints,
        "新增界面回归无运行期/绘制错误",
    )?;
    Ok(
        serde_json::json!({"actual_dpi":dpi,"initial_rect":[bounds.left,bounds.top,bounds.right,bounds.bottom],"simulated_dpi":[96,120,192],"synthetic_rows":80,"slider_mouse_midpoint":midpoint,"slider_keyboard_step":1,"persisted_alpha":67,"persisted_due":persistent_due,"physical_input":false,"pixel_comparison":false}),
    )
}
