#![windows_subsystem = "windows"]

mod app;
mod controls;
mod deadline;
mod docking;
mod domain;
mod drawing;
mod input;
mod isolation;
mod menu;
mod platform;
#[path = "surface.rs"]
mod render;
mod smoke;
mod store;
mod style;
mod view;

fn main() -> std::process::ExitCode {
    if let Err(error) = run() {
        eprintln!("{error}");
        if std::env::args().len() == 1 {
            menu::show_error(&error);
        }
        return std::process::ExitCode::from(2);
    }
    std::process::ExitCode::SUCCESS
}

fn run() -> Result<(), String> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    if arguments == ["--licenses"] {
        println!("{}", include_str!("../THIRD_PARTY_NOTICES.txt"));
        return Ok(());
    }
    let config = smoke::Launch::parse(&arguments)?;
    let _instance = platform::Instance::acquire(&config.mutex)?;
    let _com = platform::ComApartment::initialize()?;
    let database = config.open_store()?;
    let mut app = app::Application::new(database, config.isolated)?;
    if config.isolated && app.views.len() == 1 && config.phase.as_deref() != Some("read") {
        app.add_card()?;
    }
    if let Some(phase) = config.phase.as_deref() {
        smoke::run(&mut app, &config, phase)?;
    } else {
        while !app.exiting {
            app.pump_once()?;
        }
    }
    let smoke = config.phase.is_some();
    drop(app);
    if controls::resource_count() != 0 {
        return Err("窗口销毁后仍有原生控件资源".into());
    }
    for event in platform::drain() {
        if let platform::Event::ControlError(_, error) = event {
            return Err(format!("窗口清理回调错误：{error}"));
        }
    }
    if smoke {
        eprintln!("smoke: HWND and control resources released");
    }
    drop(_com);
    if smoke {
        eprintln!("smoke: graphic factories and COM released");
    }
    Ok(())
}
