use crate::core::models::LauncherItem;
use crate::core::validation::looks_like_shell_command;
use crate::platform::lnk_parser;
use std::path::Path;

#[cfg(windows)]
use windows::Win32::UI::Shell::ShellExecuteW;
#[cfg(windows)]
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
#[cfg(windows)]
use windows::core::PCWSTR;

pub fn launch_item(item: &LauncherItem) -> Result<(), String> {
    let raw = item.executable_path.trim();
    if raw.is_empty() {
        return Err(format!("No executable path configured for {}.", item.name));
    }

    if !Path::new(raw).exists() && !looks_like_shell_command(raw) {
        return Err(format!(
            "Shortcut or file not found for {}:\n{}",
            item.name, item.executable_path
        ));
    }

    let target = lnk_parser::resolve_shortcut(raw);
    let target_exists = Path::new(&target.file_name).exists();

    let launch_path = if target_exists {
        target.file_name.as_str()
    } else {
        raw
    };
    let launch_args = if target_exists {
        target.arguments.as_str()
    } else {
        ""
    };
    let fallback_dir = if Path::new(raw).is_dir() {
        raw.to_string()
    } else {
        Path::new(raw)
            .parent()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default()
    };
    let launch_dir = if target_exists && Path::new(&target.working_directory).is_dir() {
        target.working_directory.as_str()
    } else if Path::new(&fallback_dir).is_dir() {
        fallback_dir.as_str()
    } else {
        Path::new(launch_path)
            .parent()
            .and_then(|p| p.to_str())
            .unwrap_or("")
    };

    shell_execute("open", launch_path, launch_args, launch_dir).map_err(|err| {
        format!(
            "Failed to launch {}:\n{}\n\nPath:\n{}",
            item.name, err, launch_path
        )
    })
}

pub fn open_file_location(item: &LauncherItem) -> Result<(), String> {
    let raw = item.executable_path.trim();
    if raw.is_empty() || !Path::new(raw).exists() {
        return Err(format!(
            "Shortcut or file not found:\n{}",
            item.executable_path
        ));
    }

    let target = lnk_parser::resolve_shortcut(raw);
    let select_path = if Path::new(&target.file_name).exists() {
        target.file_name.as_str()
    } else {
        raw
    };

    if Path::new(select_path).is_dir() {
        return shell_execute("open", select_path, "", "");
    }

    let args = format!("/select,\"{select_path}\"");
    shell_execute("open", "explorer.exe", &args, "")
}

pub fn launch_installer_silent(installer_path: &Path) -> Result<(), String> {
    let path_str = installer_path.to_string_lossy();
    shell_execute("open", &path_str, "/silent /closeapplications", "")
}

#[cfg(windows)]
fn shell_execute(verb: &str, file: &str, args: &str, dir: &str) -> Result<(), String> {
    let w_verb: Vec<u16> = verb.encode_utf16().chain(std::iter::once(0)).collect();
    let w_file: Vec<u16> = file.encode_utf16().chain(std::iter::once(0)).collect();
    let w_args: Vec<u16> = args.encode_utf16().chain(std::iter::once(0)).collect();
    let w_dir: Vec<u16> = dir.encode_utf16().chain(std::iter::once(0)).collect();

    let hinst = unsafe {
        ShellExecuteW(
            None,
            PCWSTR(w_verb.as_ptr()),
            PCWSTR(w_file.as_ptr()),
            if args.is_empty() {
                PCWSTR::null()
            } else {
                PCWSTR(w_args.as_ptr())
            },
            if dir.is_empty() {
                PCWSTR::null()
            } else {
                PCWSTR(w_dir.as_ptr())
            },
            SW_SHOWNORMAL,
        )
    };

    let code = hinst.0 as isize;
    if code <= 32 {
        Err(format!("Windows ShellExecute error code {code}"))
    } else {
        Ok(())
    }
}

#[cfg(not(windows))]
fn shell_execute(_verb: &str, _file: &str, _args: &str, _dir: &str) -> Result<(), String> {
    Err("Unsupported platform".to_string())
}
