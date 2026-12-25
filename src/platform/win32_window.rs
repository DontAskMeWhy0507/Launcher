use raw_window_handle::{HasWindowHandle, RawWindowHandle};

#[cfg(windows)]
use windows::Win32::Foundation::HWND;
#[cfg(windows)]
use windows::Win32::Graphics::Dwm::{DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmSetWindowAttribute};
#[cfg(windows)]
use windows::Win32::UI::WindowsAndMessaging::{
    HWND_NOTOPMOST, HWND_TOPMOST, IsIconic, IsZoomed, SW_HIDE, SW_MAXIMIZE, SW_MINIMIZE,
    SW_RESTORE, SW_SHOW, SWP_NOMOVE, SWP_NOSIZE, SetForegroundWindow, SetWindowPos, ShowWindow,
};

#[derive(Debug, Clone, Copy)]
pub struct NativeWindowHandle(pub isize);

impl NativeWindowHandle {
    pub fn from_gpui_window(window: &gpui_kit::Window) -> Option<Self> {
        let handle = HasWindowHandle::window_handle(window).ok()?;
        match handle.as_raw() {
            RawWindowHandle::Win32(win32) => Some(Self(win32.hwnd.get())),
            _ => None,
        }
    }

    #[cfg(windows)]
    fn hwnd(self) -> HWND {
        HWND(self.0 as *mut _)
    }

    #[cfg(windows)]
    pub fn apply_round_corners(self) {
        let pref = DWMWCP_ROUND.0;
        unsafe {
            let _ = DwmSetWindowAttribute(
                self.hwnd(),
                DWMWA_WINDOW_CORNER_PREFERENCE,
                &pref as *const _ as *const _,
                std::mem::size_of::<i32>() as u32,
            );
        }
    }

    #[cfg(windows)]
    pub fn hide_to_tray(self) {
        unsafe {
            let _ = ShowWindow(self.hwnd(), SW_HIDE);
        }
    }

    #[cfg(windows)]
    pub fn bring_to_front(self) {
        let hwnd = self.hwnd();
        unsafe {
            if IsIconic(hwnd).as_bool() {
                let _ = ShowWindow(hwnd, SW_RESTORE);
            } else {
                let _ = ShowWindow(hwnd, SW_SHOW);
            }
            let _ = SetForegroundWindow(hwnd);
            let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE);
            let _ = SetWindowPos(hwnd, Some(HWND_NOTOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE);
        }
    }

    #[cfg(windows)]
    pub fn minimize(self) {
        unsafe {
            let _ = ShowWindow(self.hwnd(), SW_MINIMIZE);
        }
    }

    #[cfg(windows)]
    pub fn maximize(self) {
        unsafe {
            let _ = ShowWindow(self.hwnd(), SW_MAXIMIZE);
        }
    }

    #[cfg(windows)]
    pub fn toggle_maximize(self) {
        let hwnd = self.hwnd();
        unsafe {
            if IsZoomed(hwnd).as_bool() {
                let _ = ShowWindow(hwnd, SW_RESTORE);
            } else {
                let _ = ShowWindow(hwnd, SW_MAXIMIZE);
            }
        }
    }

    #[cfg(not(windows))]
    pub fn apply_round_corners(self) {}
    #[cfg(not(windows))]
    pub fn hide_to_tray(self) {}
    #[cfg(not(windows))]
    pub fn bring_to_front(self) {}
    #[cfg(not(windows))]
    pub fn minimize(self) {}
    #[cfg(not(windows))]
    pub fn maximize(self) {}
    #[cfg(not(windows))]
    pub fn toggle_maximize(self) {}
}
