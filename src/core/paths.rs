use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub fn exe_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")))
}

pub fn data_dir() -> PathBuf {
    let app_data = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(exe_dir);
    app_data.join("Launcher")
}

pub fn icon_dir() -> PathBuf {
    data_dir().join("Icons")
}

pub fn config_path() -> PathBuf {
    data_dir().join("launchers.json")
}

pub fn error_log_path() -> PathBuf {
    data_dir().join("Launcher-error.log")
}

pub fn seed_config_path() -> PathBuf {
    exe_dir().join("Data").join("launchers.json")
}

pub fn default_icon_path() -> PathBuf {
    let candidate = exe_dir().join("Assets").join("Icons").join("apps.png");
    if candidate.exists() {
        return candidate;
    }
    PathBuf::from("Assets").join("Icons").join("apps.png")
}

pub fn app_ico_path() -> PathBuf {
    let candidate = exe_dir().join("Assets").join("Icons").join("apps.ico");
    if candidate.exists() {
        return candidate;
    }
    PathBuf::from("Assets").join("Icons").join("apps.ico")
}

pub fn ensure_data_directories() -> std::io::Result<()> {
    fs::create_dir_all(data_dir())?;
    fs::create_dir_all(icon_dir())?;
    Ok(())
}

pub fn resolve_icon_path(icon_path: &str) -> Option<PathBuf> {
    let trimmed = icon_path.trim();
    if trimmed.is_empty() {
        return None;
    }

    let direct = Path::new(trimmed);
    if direct.is_file() {
        return Some(direct.to_path_buf());
    }

    let normalized = trimmed.replace('/', std::path::MAIN_SEPARATOR_STR);
    let app_rel = exe_dir().join(&normalized);
    if app_rel.is_file() {
        return Some(app_rel);
    }

    if let Ok(cwd) = std::env::current_dir() {
        let cwd_rel = cwd.join(&normalized);
        if cwd_rel.is_file() {
            return Some(cwd_rel);
        }
    }

    None
}

pub fn should_repair_icon(icon_path: &str) -> bool {
    let trimmed = icon_path.trim();
    if trimmed.is_empty() {
        return true;
    }
    if trimmed.eq_ignore_ascii_case("Assets/Icons/apps.png") {
        return true;
    }
    resolve_icon_path(trimmed).is_none()
}

pub fn should_refresh_launcher_icon(icon_path: &str) -> bool {
    let trimmed = icon_path.trim();
    if trimmed.is_empty() {
        return true;
    }
    let default_str = default_icon_path().to_string_lossy().to_string();
    trimmed.eq_ignore_ascii_case(&default_str) || !Path::new(trimmed).exists()
}

pub fn append_error_log(message: &str) {
    let _ = ensure_data_directories();
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    if let Ok(mut file) = OpenOptions::new()
        .create(true)
        .append(true)
        .open(error_log_path())
    {
        let _ = writeln!(file, "[unix:{secs}] {message}\n");
    }
}
