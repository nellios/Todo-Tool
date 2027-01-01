#![windows_subsystem = "windows"]

mod app;
mod docking;
mod domain;
mod input;
mod menu;
mod platform;
mod render;
mod smoke;
mod store;

fn main() {
    if let Err(error) = run() {
        eprintln!("{error}");
        if std::env::args().len() == 1 {
            menu::show_error(&error);
        }
        std::process::exit(2);
    }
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
    let database = store::Store::open(&config.database)?;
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
    Ok(())
}
