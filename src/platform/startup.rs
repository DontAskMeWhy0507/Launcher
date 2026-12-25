#[cfg(windows)]
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_OPTION_NON_VOLATILE, REG_SZ, REG_VALUE_TYPE,
    RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
};
#[cfg(windows)]
use windows::core::PCWSTR;

const RUN_KEY_PATH: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const APP_NAME: &str = "Launcher";

fn current_exe_path() -> Option<String> {
    std::env::current_exe()
        .ok()
        .map(|p| p.to_string_lossy().to_string())
}

#[cfg(windows)]
pub fn is_startup_enabled() -> bool {
    let Some(exe_path) = current_exe_path() else {
        return false;
    };
    let wide_subkey: Vec<u16> = RUN_KEY_PATH.encode_utf16().chain(std::iter::once(0)).collect();
    let wide_name: Vec<u16> = APP_NAME.encode_utf16().chain(std::iter::once(0)).collect();

    let mut key = HKEY::default();
    let res = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(wide_subkey.as_ptr()),
            Some(0),
            KEY_READ,
            &mut key,
        )
    };
    if res.is_err() {
        return false;
    }

    let mut val_type = REG_VALUE_TYPE::default();
    let mut size = 0u32;
    let q1 = unsafe {
        RegQueryValueExW(
            key,
            PCWSTR(wide_name.as_ptr()),
            None,
            Some(&mut val_type),
            None,
            Some(&mut size),
        )
    };
    let mut enabled = false;
    if q1.is_ok() && size > 0 && val_type == REG_SZ {
        let mut buf = vec![0u8; size as usize];
        let q2 = unsafe {
            RegQueryValueExW(
                key,
                PCWSTR(wide_name.as_ptr()),
                None,
                Some(&mut val_type),
                Some(buf.as_mut_ptr()),
                Some(&mut size),
            )
        };
        if q2.is_ok() {
            let u16s: Vec<u16> = buf[..size as usize]
                .as_chunks::<2>()
                .0
                .iter()
                .map(|c| u16::from_le_bytes([c[0], c[1]]))
                .take_while(|&ch| ch != 0)
                .collect();
            let val = String::from_utf16_lossy(&u16s);
            enabled = val
                .to_ascii_lowercase()
                .contains(&exe_path.to_ascii_lowercase());
        }
    }

    unsafe {
        let _ = RegCloseKey(key);
    }
    enabled
}

#[cfg(windows)]
pub fn set_startup_enabled(enabled: bool) {
    let wide_subkey: Vec<u16> = RUN_KEY_PATH.encode_utf16().chain(std::iter::once(0)).collect();
    let wide_name: Vec<u16> = APP_NAME.encode_utf16().chain(std::iter::once(0)).collect();

    let mut key = HKEY::default();
    let res = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(wide_subkey.as_ptr()),
            Some(0),
            None,
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            None,
            &mut key,
            None,
        )
    };
    if res.is_err() {
        return;
    }

    if enabled {
        if let Some(exe_path) = current_exe_path() {
            let cmd = format!("\"{exe_path}\" --background");
            let wide_cmd: Vec<u16> = cmd.encode_utf16().chain(std::iter::once(0)).collect();
            let bytes: &[u8] = unsafe {
                std::slice::from_raw_parts(wide_cmd.as_ptr() as *const u8, wide_cmd.len() * 2)
            };
            unsafe {
                let _ = RegSetValueExW(key, PCWSTR(wide_name.as_ptr()), Some(0), REG_SZ, Some(bytes));
            }
        }
    } else {
        unsafe {
            let _ = RegDeleteValueW(key, PCWSTR(wide_name.as_ptr()));
        }
    }

    unsafe {
        let _ = RegCloseKey(key);
    }
}

#[cfg(not(windows))]
pub fn is_startup_enabled() -> bool {
    false
}

#[cfg(not(windows))]
pub fn set_startup_enabled(_enabled: bool) {}
