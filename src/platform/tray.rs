use crate::core::paths;
use crate::platform::PlatformEvent;
use muda::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use std::thread;
use tokio::sync::mpsc::UnboundedSender;
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};

#[cfg(windows)]
use windows::Win32::UI::WindowsAndMessaging::{DispatchMessageW, GetMessageW, MSG, TranslateMessage};

const EMBEDDED_TRAY_PNG: &[u8] = include_bytes!("../../Assets/Icons/apps.png");

fn load_tray_icon() -> Option<Icon> {
    let ico_path = paths::app_ico_path();
    if ico_path.exists()
        && let Ok(img) = image::open(&ico_path)
    {
        let rgba = img.to_rgba8();
        let (w, h) = rgba.dimensions();
        if let Ok(icon) = Icon::from_rgba(rgba.into_raw(), w, h) {
            return Some(icon);
        }
    }

    if let Ok(img) = image::load_from_memory(EMBEDDED_TRAY_PNG) {
        let rgba = img.to_rgba8();
        let (w, h) = rgba.dimensions();
        if let Ok(icon) = Icon::from_rgba(rgba.into_raw(), w, h) {
            return Some(icon);
        }
    }

    None
}

pub fn start_tray_thread(tx: UnboundedSender<PlatformEvent>) {
    thread::spawn(move || {
        let menu = Menu::new();
        let open_item = MenuItem::new("Open Launcher", true, None);
        let sep = PredefinedMenuItem::separator();
        let exit_item = MenuItem::new("Exit", true, None);

        let open_id = open_item.id().clone();
        let exit_id = exit_item.id().clone();

        let _ = menu.append(&open_item);
        let _ = menu.append(&sep);
        let _ = menu.append(&exit_item);

        let mut builder = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip("Launcher");
        if let Some(icon) = load_tray_icon() {
            builder = builder.with_icon(icon);
        }

        let _tray = match builder.build() {
            Ok(t) => t,
            Err(err) => {
                paths::append_error_log(&format!("Failed to initialize system tray: {err}"));
                return;
            }
        };

        let tx_menu = tx.clone();
        MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
            if event.id == open_id {
                let _ = tx_menu.send(PlatformEvent::ShowWindow);
            } else if event.id == exit_id {
                let _ = tx_menu.send(PlatformEvent::ExitApp);
            }
        }));

        let tx_click = tx;
        TrayIconEvent::set_event_handler(Some(move |event: TrayIconEvent| match event {
            TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            }
            | TrayIconEvent::DoubleClick {
                button: MouseButton::Left,
                ..
            } => {
                let _ = tx_click.send(PlatformEvent::ShowWindow);
            }
            _ => {}
        }));

        #[cfg(windows)]
        unsafe {
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    });
}
