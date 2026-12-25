use std::path::Path;

#[cfg(windows)]
use windows::Win32::Foundation::RPC_E_CHANGED_MODE;
#[cfg(windows)]
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
    CoUninitialize, IPersistFile, STGM_READ,
};
#[cfg(windows)]
use windows::Win32::UI::Shell::{IShellLinkW, SLGP_RAWPATH, ShellLink};
#[cfg(windows)]
use windows::core::{Interface, PCWSTR};

#[derive(Debug, Clone)]
pub struct LaunchTarget {
    pub file_name: String,
    pub arguments: String,
    pub working_directory: String,
}

impl LaunchTarget {
    pub fn fallback(path: &str) -> Self {
        let parent = Path::new(path)
            .parent()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default();
        Self {
            file_name: path.to_string(),
            arguments: String::new(),
            working_directory: parent,
        }
    }
}

pub fn resolve_shortcut_target_only(path: &str) -> Option<String> {
    if !path.to_ascii_lowercase().ends_with(".lnk") {
        return Some(path.to_string());
    }
    let resolved = resolve_shortcut(path);
    if resolved.file_name.trim().is_empty() {
        None
    } else {
        Some(resolved.file_name)
    }
}

#[cfg(windows)]
pub fn resolve_shortcut(path: &str) -> LaunchTarget {
    if !path.to_ascii_lowercase().ends_with(".lnk") {
        return LaunchTarget::fallback(path);
    }

    unsafe {
        let init_hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let should_uninit = init_hr.is_ok() && init_hr != RPC_E_CHANGED_MODE;
        let result = resolve_shortcut_com(path);
        if should_uninit {
            CoUninitialize();
        }
        result.unwrap_or_else(|| LaunchTarget::fallback(path))
    }
}

#[cfg(windows)]
unsafe fn resolve_shortcut_com(path: &str) -> Option<LaunchTarget> {
    let shell_link: IShellLinkW =
        unsafe { CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()? };
    let persist: IPersistFile = shell_link.cast().ok()?;
    let wide_path: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        persist
            .Load(PCWSTR(wide_path.as_ptr()), STGM_READ)
            .ok()?;
    }

    let mut target_buf = [0u16; 1024];
    let target_ok = unsafe {
        shell_link.GetPath(
            &mut target_buf,
            std::ptr::null_mut(),
            SLGP_RAWPATH.0 as u32,
        )
    };
    let mut target_str = if target_ok.is_ok() {
        wide_to_string(&target_buf)
    } else {
        String::new()
    };

    if target_str.trim().is_empty() {
        let mut norm_buf = [0u16; 1024];
        if unsafe { shell_link.GetPath(&mut norm_buf, std::ptr::null_mut(), 0) }.is_ok() {
            target_str = wide_to_string(&norm_buf);
        }
    }

    let mut args_buf = [0u16; 1024];
    let arguments = if unsafe { shell_link.GetArguments(&mut args_buf) }.is_ok() {
        wide_to_string(&args_buf)
    } else {
        String::new()
    };

    let mut dir_buf = [0u16; 1024];
    let working_directory = if unsafe { shell_link.GetWorkingDirectory(&mut dir_buf) }.is_ok() {
        wide_to_string(&dir_buf)
    } else {
        String::new()
    };

    let file_name = if target_str.trim().is_empty() {
        path.to_string()
    } else {
        target_str
    };

    Some(LaunchTarget {
        file_name,
        arguments,
        working_directory,
    })
}

fn wide_to_string(buf: &[u16]) -> String {
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..len])
}

#[cfg(not(windows))]
pub fn resolve_shortcut(path: &str) -> LaunchTarget {
    LaunchTarget::fallback(path)
}
