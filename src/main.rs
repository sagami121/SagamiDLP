#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod ui;

use gpui::{
    App, AppContext, Application, Bounds, TitlebarOptions, WindowBounds, WindowOptions, px, size,
};
use sagami_youtube_downloader::{config::AppConfig, error::AppError};
use std::{cell::RefCell, rc::Rc};
use ui::DownloaderApp;

fn main() -> Result<(), AppError> {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .with_target(false)
        .init();
    tracing::info!("Starting SagamiDLP");
    let config = AppConfig::load()?;
    let startup_error = Rc::new(RefCell::new(None));
    let error_slot = startup_error.clone();
    Application::new().run(move |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(1040.0), px(820.0)), cx);
        if let Err(error) = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some("SagamiDLP".into()),
                    ..Default::default()
                }),
                ..Default::default()
            },
            |_, cx| cx.new(|cx| DownloaderApp::new(cx, config)),
        ) {
            *error_slot.borrow_mut() = Some(AppError::WindowOpen(error.to_string()));
        }
    });
    startup_error.borrow_mut().take().map_or(Ok(()), Err)
}
