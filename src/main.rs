#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use gpui_kit::*;
use launcher::core::paths;
use launcher::platform::single_instance::{
    InstanceAcquireResult, acquire_single_instance, start_named_pipe_server,
};
use launcher::platform::tray;
use launcher::platform::win32_window::NativeWindowHandle;
use launcher::state::app_state::LauncherApp;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use tokio::sync::mpsc;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let start_in_background = args.iter().any(|arg| {
        arg.eq_ignore_ascii_case("--background") || arg.eq_ignore_ascii_case("/background")
    });

    let _instance_guard = match acquire_single_instance(start_in_background) {
        InstanceAcquireResult::Primary(guard) => guard,
        InstanceAcquireResult::Secondary => return,
    };

    std::panic::set_hook(Box::new(|info| {
        paths::append_error_log(&format!("Panic: {info}"));
    }));

    let (event_tx, event_rx) = mpsc::unbounded_channel();
    start_named_pipe_server(event_tx.clone());
    tray::start_tray_thread(event_tx);

    let explicit_exit = Arc::new(AtomicBool::new(false));
    let explicit_exit_win = explicit_exit.clone();

    gpui_kit::application()
        .with_assets(gpui_kit::assets::AllAssets)
        .with_quit_mode(QuitMode::Explicit)
        .run(move |cx: &mut App| {
            gpui_kit::init(cx);

            let bounds = WindowBounds::centered(None, size(px(1680.0), px(900.0)), cx);
            let options = WindowOptions {
                window_bounds: Some(bounds),
                window_min_size: Some(size(px(980.0), px(620.0))),
                titlebar: Some(TitlebarOptions {
                    title: Some("Launcher".into()),
                    appears_transparent: true,
                    ..Default::default()
                }),
                window_decorations: Some(WindowDecorations::Client),
                show: !start_in_background,
                ..Default::default()
            };

            let event_rx_opt = std::cell::RefCell::new(Some(event_rx));

            if let Ok((window_handle, _view)) = gpui_kit::open_window(options, cx, |window, cx| {
                let rx = event_rx_opt.borrow_mut().take().expect("event_rx");

                let exit_flag = explicit_exit_win.clone();
                window.on_window_should_close(cx, move |win, _cx| {
                    if exit_flag.load(Ordering::SeqCst) {
                        true
                    } else {
                        if let Some(hwnd) = NativeWindowHandle::from_gpui_window(win) {
                            hwnd.hide_to_tray();
                        }
                        false
                    }
                });

                cx.new(|cx| {
                    LauncherApp::new(
                        start_in_background,
                        explicit_exit_win.clone(),
                        rx,
                        window,
                        cx,
                    )
                })
            }) {
                let _ = window_handle;
            }

            if !start_in_background {
                cx.activate(true);
            }
        });
}
