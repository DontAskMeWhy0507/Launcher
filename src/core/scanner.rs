use crate::core::models::{GAME_CATEGORY, APP_CATEGORY, LauncherItem, ScanCandidate, ScanOptions};
use crate::core::normalization::{clean_display_name, normalize_category};
use rayon::prelude::*;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime};
use walkdir::WalkDir;

#[cfg(windows)]
use windows::Win32::Storage::FileSystem::GetDriveTypeW;
#[cfg(windows)]
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, REG_EXPAND_SZ, REG_SZ, REG_VALUE_TYPE,
    RegCloseKey, RegEnumKeyExW, RegOpenKeyExW, RegQueryValueExW,
};
#[cfg(windows)]
use windows::core::PCWSTR;

const IGNORED_EXE_TOKENS: [&str; 12] = [
    "unins",
    "uninstall",
    "setup",
    "install",
    "update",
    "crash",
    "helper",
    "service",
    "elevate",
    "bootstrap",
    "redist",
    "vcredist",
];

const IGNORED_DIR_NAMES: [&str; 12] = [
    "Windows",
    "System32",
    "SysWOW64",
    "$Recycle.Bin",
    "Temp",
    "Cache",
    "Logs",
    "node_modules",
    "packages",
    "Installer",
    "WinSxS",
    "Common Files",
];

const GAME_TOKENS: [&str; 16] = [
    "steam",
    "steamapps",
    "epic games",
    "riot games",
    "valorant",
    "league of legends",
    "battle.net",
    "battlenet",
    "ubisoft",
    "gog galaxy",
    "ea app",
    "origin",
    "hoyoplay",
    "garena",
    "xbox games",
    "game",
];

pub fn normalize_path_key(path: Option<&str>) -> String {
    let Some(raw) = path else {
        return String::new();
    };
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let candidate = Path::new(trimmed);
    let abs = if candidate.is_absolute() {
        candidate.to_path_buf()
    } else if let Ok(cwd) = std::env::current_dir() {
        cwd.join(candidate)
    } else {
        candidate.to_path_buf()
    };
    abs.to_string_lossy()
        .trim_end_matches(['\\', '/'])
        .to_uppercase()
}

pub fn is_ignored_executable(path: &str) -> bool {
    let file_name = Path::new(path)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(path)
        .to_ascii_lowercase();
    IGNORED_EXE_TOKENS
        .iter()
        .any(|token| file_name.contains(token))
}

pub fn is_ignored_directory(name: &str) -> bool {
    IGNORED_DIR_NAMES
        .iter()
        .any(|ignored| name.eq_ignore_ascii_case(ignored))
}

pub fn is_usable_executable(path: Option<&str>) -> bool {
    let Some(p) = path else {
        return false;
    };
    p.to_ascii_lowercase().ends_with(".exe")
        && Path::new(p).is_file()
        && !is_ignored_executable(p)
}

pub fn clean_registry_path(raw: Option<&str>) -> Option<String> {
    let raw = raw?.trim();
    if raw.is_empty() {
        return None;
    }

    if let Some(after_quote) = raw.strip_prefix('"')
        && let Some(end) = after_quote.find('"')
        && end > 0
    {
        return Some(after_quote[..end].to_string());
    }

    let without_comma = raw.split(',').next().unwrap_or(raw);
    let cleaned = without_comma.trim_matches(['"', ' ']);
    if cleaned.is_empty() {
        None
    } else {
        Some(cleaned.to_string())
    }
}

pub fn detect_category(name: &str, path: &str, target: Option<&str>) -> &'static str {
    let text = format!("{name} {path} {}", target.unwrap_or_default()).to_ascii_lowercase();
    if GAME_TOKENS.iter().any(|tok| text.contains(tok)) || text.contains("games") {
        GAME_CATEGORY
    } else {
        APP_CATEGORY
    }
}

pub fn detect_source(path: &str, target: Option<&str>) -> String {
    let text = format!("{path} {}", target.unwrap_or_default()).to_ascii_lowercase();
    let profile = std::env::var("USERPROFILE")
        .unwrap_or_default()
        .to_ascii_lowercase();

    if text.contains("\\start menu\\") {
        return "Start Menu".to_string();
    }
    if text.contains("\\desktop\\") {
        return "Desktop".to_string();
    }
    if text.contains("\\appdata\\") || (!profile.is_empty() && text.contains(&profile)) {
        return "C Profile".to_string();
    }
    if text.contains("\\steamlibrary\\")
        || text.contains("\\games\\")
        || text.contains("\\epic games\\")
        || text.contains("\\riot games\\")
    {
        return "Game Folder".to_string();
    }
    if text.contains("\\program files") {
        return "Program Files".to_string();
    }
    "Registry/Other".to_string()
}

pub fn detect_drive(path: &str, target: Option<&str>) -> String {
    let chosen = target.filter(|s| !s.trim().is_empty()).unwrap_or(path);
    let bytes = chosen.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        return format!("{}:", (bytes[0] as char).to_ascii_uppercase());
    }
    String::new()
}

pub fn existing_launcher_keys<F>(launchers: &[LauncherItem], resolve_lnk: &F) -> HashSet<String>
where
    F: Fn(&str) -> Option<String>,
{
    let mut keys = HashSet::new();
    for item in launchers {
        let key = normalize_path_key(Some(&item.executable_path));
        if !key.is_empty() {
            keys.insert(key);
        }
        if item.executable_path.to_ascii_lowercase().ends_with(".lnk")
            && let Some(target) = resolve_lnk(&item.executable_path)
        {
            let tkey = normalize_path_key(Some(&target));
            if !tkey.is_empty() {
                keys.insert(tkey);
            }
        }
    }
    keys
}

pub fn filter_new_candidates<F>(
    candidates: Vec<ScanCandidate>,
    existing_keys: &HashSet<String>,
    resolve_lnk: &F,
) -> Vec<ScanCandidate>
where
    F: Fn(&str) -> Option<String>,
{
    candidates
        .into_iter()
        .filter(|candidate| {
            let key = normalize_path_key(Some(&candidate.executable_path));
            let target_key = if candidate
                .executable_path
                .to_ascii_lowercase()
                .ends_with(".lnk")
            {
                resolve_lnk(&candidate.executable_path)
                    .map(|t| normalize_path_key(Some(&t)))
                    .unwrap_or_default()
            } else {
                String::new()
            };

            !((!key.is_empty() && existing_keys.contains(&key))
                || (!target_key.is_empty() && existing_keys.contains(&target_key)))
        })
        .collect()
}

pub fn find_installed_launcher_candidates<F>(
    options: &ScanOptions,
    cancel_flag: &Arc<AtomicBool>,
    resolve_lnk: F,
) -> Result<Vec<ScanCandidate>, &'static str>
where
    F: Fn(&str) -> Option<String> + Send + Sync,
{
    let check_cancel = || {
        if cancel_flag.load(Ordering::Relaxed) {
            Err("cancelled")
        } else {
            Ok(())
        }
    };

    type ScanTask = Box<dyn FnOnce() -> Vec<(PathBuf, Option<&'static str>)> + Send>;
    // Collect raw (path, source_override) pairs across selected sources in parallel.
    let mut tasks: Vec<ScanTask> = Vec::new();

    if options.scan_start_menu_and_desktop {
        let cancel = cancel_flag.clone();
        tasks.push(Box::new(move || {
            enumerate_shortcut_locations(&cancel)
                .into_iter()
                .map(|p| (p, None))
                .collect()
        }));
    }

    if options.scan_recent_software {
        let cancel = cancel_flag.clone();
        tasks.push(Box::new(move || {
            enumerate_recent_software_entries(&cancel)
                .into_iter()
                .map(|p| (p, Some("Recent")))
                .collect()
        }));
    }

    if options.scan_registry {
        let cancel = cancel_flag.clone();
        tasks.push(Box::new(move || {
            enumerate_registry_install_entries(&cancel)
                .into_iter()
                .map(|p| (p, None))
                .collect()
        }));
    }

    if options.scan_user_profile {
        let cancel = cancel_flag.clone();
        tasks.push(Box::new(move || {
            enumerate_user_profile_applications(&cancel)
                .into_iter()
                .map(|p| (p, None))
                .collect()
        }));
    }

    if options.scan_drives {
        let cancel = cancel_flag.clone();
        tasks.push(Box::new(move || {
            enumerate_known_drive_applications(&cancel)
                .into_iter()
                .map(|p| (p, None))
                .collect()
        }));
    }

    if !options.custom_path.trim().is_empty() && Path::new(options.custom_path.trim()).is_dir() {
        let custom = PathBuf::from(options.custom_path.trim());
        let cancel = cancel_flag.clone();
        tasks.push(Box::new(move || {
            enumerate_candidate_files(&custom, 5, &cancel)
                .into_iter()
                .map(|p| (p, None))
                .collect()
        }));
    }

    let raw_lists: Vec<Vec<(PathBuf, Option<&'static str>)>> =
        tasks.into_par_iter().map(|job| job()).collect();

    check_cancel()?;

    let flattened: Vec<(PathBuf, Option<&'static str>)> =
        raw_lists.into_iter().flatten().collect();

    // Resolve .lnk targets in parallel for massive speedup compared to sequential WScript.Shell!
    let resolved: Vec<(PathBuf, Option<String>, Option<&'static str>)> = flattened
        .into_par_iter()
        .filter_map(|(path, src)| {
            if cancel_flag.load(Ordering::Relaxed) {
                return None;
            }
            if !path.is_file() {
                return None;
            }
            let path_str = path.to_string_lossy();
            let lower = path_str.to_ascii_lowercase();
            if !lower.ends_with(".lnk") && !lower.ends_with(".exe") {
                return None;
            }
            let target = if lower.ends_with(".lnk") {
                resolve_lnk(&path_str)
            } else {
                None
            };
            if let Some(ref t) = target
                && !t.trim().is_empty()
                && is_ignored_executable(t)
            {
                return None;
            }
            if lower.ends_with(".exe") && is_ignored_executable(&path_str) {
                return None;
            }
            Some((path, target, src))
        })
        .collect();

    check_cancel()?;

    let mut candidates: HashMap<String, ScanCandidate> = HashMap::new();
    for (path, target, source_override) in resolved {
        let path_str = path.to_string_lossy().to_string();
        let effective_target = target.as_deref().filter(|s| !s.trim().is_empty());
        let key = normalize_path_key(Some(effective_target.unwrap_or(&path_str)));
        if key.is_empty() || candidates.contains_key(&key) {
            continue;
        }

        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or_default();
        let name = clean_display_name(stem);
        if name.is_empty() {
            continue;
        }

        let category = detect_category(&name, &path_str, effective_target).to_string();
        let source = source_override
            .map(ToString::to_string)
            .unwrap_or_else(|| detect_source(&path_str, effective_target));
        let drive = detect_drive(&path_str, effective_target);

        candidates.insert(
            key,
            ScanCandidate {
                name,
                executable_path: path_str,
                category,
                source,
                drive,
                icon_path: String::new(),
            },
        );
    }

    let mut list: Vec<ScanCandidate> = candidates.into_values().collect();
    list.sort_by(|a, b| {
        let a_is_game = usize::from(normalize_category(Some(&a.category)) != GAME_CATEGORY);
        let b_is_game = usize::from(normalize_category(Some(&b.category)) != GAME_CATEGORY);
        a_is_game
            .cmp(&b_is_game)
            .then_with(|| (b.source == "Recent").cmp(&(a.source == "Recent")))
            .then_with(|| a.name.cmp(&b.name))
    });

    Ok(list)
}

fn enumerate_shortcut_locations(cancel: &AtomicBool) -> Vec<PathBuf> {
    let mut folders = Vec::new();
    if let Ok(appdata) = std::env::var("APPDATA") {
        folders.push(PathBuf::from(&appdata).join("Microsoft\\Windows\\Start Menu"));
    }
    if let Ok(program_data) = std::env::var("ProgramData") {
        folders.push(PathBuf::from(&program_data).join("Microsoft\\Windows\\Start Menu"));
    }
    if let Ok(profile) = std::env::var("USERPROFILE") {
        folders.push(PathBuf::from(&profile).join("Desktop"));
        folders.push(PathBuf::from(&profile).join("Downloads"));
    }
    if let Ok(public) = std::env::var("PUBLIC") {
        folders.push(PathBuf::from(&public).join("Desktop"));
    }

    let mut seen = HashSet::new();
    let mut results = Vec::new();
    for folder in folders {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        let key = folder.to_string_lossy().to_ascii_lowercase();
        if !seen.insert(key) || !folder.is_dir() {
            continue;
        }
        for entry in WalkDir::new(&folder)
            .follow_links(false)
            .into_iter()
            .filter_map(Result::ok)
        {
            if cancel.load(Ordering::Relaxed) {
                break;
            }
            if entry.file_type().is_file()
                && entry
                    .path()
                    .extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case("lnk"))
            {
                results.push(entry.into_path());
            }
        }
    }
    results
}

fn enumerate_user_profile_applications(cancel: &AtomicBool) -> Vec<PathBuf> {
    let Ok(profile) = std::env::var("USERPROFILE") else {
        return Vec::new();
    };
    let base = PathBuf::from(profile);
    let folders = [
        base.join("AppData\\Local\\Programs"),
        base.join("AppData\\Local\\Microsoft\\WindowsApps"),
        base.join("AppData\\Roaming\\Microsoft\\Windows\\Start Menu\\Programs"),
    ];

    let mut results = Vec::new();
    for folder in folders {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        if folder.is_dir() {
            results.extend(enumerate_candidate_files(&folder, 4, cancel));
        }
    }
    results
}

fn enumerate_known_drive_applications(cancel: &AtomicBool) -> Vec<PathBuf> {
    let folder_names = [
        "Games",
        "Game",
        "SteamLibrary",
        "Epic Games",
        "Riot Games",
        "Battle.net",
        "GOG Games",
        "XboxGames",
        "Program Files",
        "Program Files (x86)",
    ];

    let mut results = Vec::new();
    for drive in fixed_drives() {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        for name in folder_names {
            if cancel.load(Ordering::Relaxed) {
                break;
            }
            let folder = PathBuf::from(&drive).join(name);
            if folder.is_dir() {
                results.extend(enumerate_candidate_files(&folder, 5, cancel));
            }
        }
    }
    results
}

fn enumerate_candidate_files(root: &Path, max_depth: usize, cancel: &AtomicBool) -> Vec<PathBuf> {
    let mut results = Vec::new();
    let walker = WalkDir::new(root)
        .max_depth(max_depth)
        .follow_links(false)
        .into_iter()
        .filter_entry(|e| {
            if e.depth() == 0 {
                return true;
            }
            if e.file_type().is_dir() {
                let name = e.file_name().to_string_lossy();
                return !is_ignored_directory(&name);
            }
            true
        });

    for entry in walker.filter_map(Result::ok) {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        if entry.file_type().is_file() {
            let ext = entry
                .path()
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or_default();
            if ext.eq_ignore_ascii_case("lnk") || ext.eq_ignore_ascii_case("exe") {
                results.push(entry.into_path());
            }
        }
    }
    results
}

fn enumerate_recent_software_entries(cancel: &AtomicBool) -> Vec<PathBuf> {
    let mut results = enumerate_recent_registry_install_entries(cancel);

    if let Ok(appdata) = std::env::var("APPDATA") {
        let recent_folder = PathBuf::from(appdata).join("Microsoft\\Windows\\Recent");
        if recent_folder.is_dir()
            && let Ok(read_dir) = fs::read_dir(&recent_folder)
        {
            let mut entries: Vec<(SystemTime, PathBuf)> = read_dir
                .filter_map(Result::ok)
                .filter_map(|entry| {
                    let path = entry.path();
                    if path
                        .extension()
                        .and_then(|e| e.to_str())
                        .is_some_and(|e| e.eq_ignore_ascii_case("lnk"))
                    {
                        let mtime = entry
                            .metadata()
                            .and_then(|m| m.modified())
                            .unwrap_or(SystemTime::UNIX_EPOCH);
                        Some((mtime, path))
                    } else {
                        None
                    }
                })
                .collect();
            entries.sort_by_key(|a| std::cmp::Reverse(a.0));
            for (_, path) in entries.into_iter().take(80) {
                if cancel.load(Ordering::Relaxed) {
                    break;
                }
                results.push(path);
            }
        }
    }

    results
}

fn find_primary_executable(folder: Option<&str>, display_name: &str) -> Option<String> {
    let folder = folder?.trim();
    if folder.is_empty() || !Path::new(folder).is_dir() {
        return None;
    }

    let normalized_name = normalize_alpha_num(display_name);
    let mut exes: Vec<PathBuf> = fs::read_dir(folder)
        .ok()?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| is_usable_executable(p.to_str()))
        .collect();

    exes.sort_by(|a, b| {
        let a_stem = a.file_stem().and_then(|s| s.to_str()).unwrap_or_default();
        let b_stem = b.file_stem().and_then(|s| s.to_str()).unwrap_or_default();
        let a_match = normalize_alpha_num(a_stem) == normalized_name;
        let b_match = normalize_alpha_num(b_stem) == normalized_name;
        b_match.cmp(&a_match).then_with(|| {
            let a_len = a.file_name().map(|n| n.len()).unwrap_or(usize::MAX);
            let b_len = b.file_name().map(|n| n.len()).unwrap_or(usize::MAX);
            a_len.cmp(&b_len)
        })
    });

    exes.into_iter()
        .next()
        .map(|p| p.to_string_lossy().to_string())
}

fn normalize_alpha_num(value: &str) -> String {
    value
        .chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_uppercase)
        .collect()
}

#[cfg(windows)]
fn fixed_drives() -> Vec<String> {
    let mut drives = Vec::new();
    for letter in b'A'..=b'Z' {
        let root = format!("{}:\\", letter as char);
        let wide: Vec<u16> = root.encode_utf16().chain(std::iter::once(0)).collect();
        let kind = unsafe { GetDriveTypeW(PCWSTR(wide.as_ptr())) };
        if kind == 3 {
            // DRIVE_FIXED == 3
            drives.push(root);
        }
    }
    drives
}

#[cfg(not(windows))]
fn fixed_drives() -> Vec<String> {
    Vec::new()
}

#[cfg(windows)]
fn enumerate_registry_install_entries(cancel: &AtomicBool) -> Vec<PathBuf> {
    let mut results = Vec::new();
    for entry in read_uninstall_entries(cancel) {
        if let Some(display_icon) = clean_registry_path(entry.display_icon.as_deref())
            && is_usable_executable(Some(&display_icon))
        {
            results.push(PathBuf::from(display_icon));
            continue;
        }
        let install_loc = clean_registry_path(entry.install_location.as_deref());
        if let Some(exe) = find_primary_executable(install_loc.as_deref(), &entry.display_name) {
            results.push(PathBuf::from(exe));
        }
    }
    results
}

#[cfg(windows)]
fn enumerate_recent_registry_install_entries(cancel: &AtomicBool) -> Vec<PathBuf> {
    let cutoff = recent_cutoff_yyyymmdd(120);
    let mut dated: Vec<(u32, PathBuf)> = Vec::new();
    for entry in read_uninstall_entries(cancel) {
        let Some(date_num) = entry.install_date.as_deref().and_then(parse_yyyymmdd) else {
            continue;
        };
        if date_num < cutoff {
            continue;
        }
        if let Some(display_icon) = clean_registry_path(entry.display_icon.as_deref())
            && is_usable_executable(Some(&display_icon))
        {
            dated.push((date_num, PathBuf::from(display_icon)));
            continue;
        }
        let install_loc = clean_registry_path(entry.install_location.as_deref());
        if let Some(exe) = find_primary_executable(install_loc.as_deref(), &entry.display_name) {
            dated.push((date_num, PathBuf::from(exe)));
        }
    }
    dated.sort_by_key(|a| std::cmp::Reverse(a.0));
    dated.into_iter().take(80).map(|(_, p)| p).collect()
}

#[cfg(not(windows))]
fn enumerate_registry_install_entries(_cancel: &AtomicBool) -> Vec<PathBuf> {
    Vec::new()
}

#[cfg(not(windows))]
fn enumerate_recent_registry_install_entries(_cancel: &AtomicBool) -> Vec<PathBuf> {
    Vec::new()
}

fn parse_yyyymmdd(raw: &str) -> Option<u32> {
    let trimmed = raw.trim();
    if trimmed.len() != 8 || !trimmed.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    trimmed.parse::<u32>().ok()
}

fn recent_cutoff_yyyymmdd(days_back: u64) -> u32 {
    let target = SystemTime::now()
        .checked_sub(Duration::from_secs(days_back * 86_400))
        .unwrap_or(SystemTime::UNIX_EPOCH);
    let secs = target
        .duration_since(SystemTime::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    // Civil date from Unix days (Howard Hinnant algorithm)
    let z = (secs / 86_400) as i64 + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = (yoe as i64 + era * 400) as i32;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = (if m <= 2 { y + 1 } else { y }) as u32;
    year * 10_000 + m * 100 + d
}

#[cfg(windows)]
struct UninstallEntry {
    display_name: String,
    display_icon: Option<String>,
    install_location: Option<String>,
    install_date: Option<String>,
}

#[cfg(windows)]
fn read_uninstall_entries(cancel: &AtomicBool) -> Vec<UninstallEntry> {
    let hives = [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE];
    let subkeys = [
        "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
        "SOFTWARE\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
    ];
    let mut entries = Vec::new();

    for hive in hives {
        for subkey in subkeys {
            if cancel.load(Ordering::Relaxed) {
                return entries;
            }
            let wide_path: Vec<u16> = subkey.encode_utf16().chain(std::iter::once(0)).collect();
            let mut root_key = HKEY::default();
            let status = unsafe {
                RegOpenKeyExW(
                    hive,
                    PCWSTR(wide_path.as_ptr()),
                    Some(0),
                    KEY_READ,
                    &mut root_key,
                )
            };
            if status.is_err() {
                continue;
            }

            let mut index = 0u32;
            loop {
                if cancel.load(Ordering::Relaxed) {
                    break;
                }
                let mut name_buf = [0u16; 260];
                let mut name_len = name_buf.len() as u32;
                let res = unsafe {
                    RegEnumKeyExW(
                        root_key,
                        index,
                        Some(windows::core::PWSTR(name_buf.as_mut_ptr())),
                        &mut name_len,
                        None,
                        None,
                        None,
                        None,
                    )
                };
                if res.is_err() {
                    break;
                }
                index += 1;

                let mut app_key = HKEY::default();
                let open_app = unsafe {
                    RegOpenKeyExW(
                        root_key,
                        PCWSTR(name_buf.as_ptr()),
                        Some(0),
                        KEY_READ,
                        &mut app_key,
                    )
                };
                if open_app.is_err() {
                    continue;
                }

                if let Some(display_name) = read_reg_string(app_key, "DisplayName")
                    && !display_name.trim().is_empty()
                {
                    entries.push(UninstallEntry {
                        display_name,
                        display_icon: read_reg_string(app_key, "DisplayIcon"),
                        install_location: read_reg_string(app_key, "InstallLocation"),
                        install_date: read_reg_string(app_key, "InstallDate"),
                    });
                }

                unsafe {
                    let _ = RegCloseKey(app_key);
                }
            }

            unsafe {
                let _ = RegCloseKey(root_key);
            }
        }
    }

    entries
}

#[cfg(windows)]
fn read_reg_string(key: HKEY, value_name: &str) -> Option<String> {
    let wide_name: Vec<u16> = value_name
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let mut val_type = REG_VALUE_TYPE::default();
    let mut size = 0u32;
    let status = unsafe {
        RegQueryValueExW(
            key,
            PCWSTR(wide_name.as_ptr()),
            None,
            Some(&mut val_type),
            None,
            Some(&mut size),
        )
    };
    if status.is_err() || size == 0 || (val_type != REG_SZ && val_type != REG_EXPAND_SZ) {
        return None;
    }

    let mut buf = vec![0u8; size as usize];
    let status2 = unsafe {
        RegQueryValueExW(
            key,
            PCWSTR(wide_name.as_ptr()),
            None,
            Some(&mut val_type),
            Some(buf.as_mut_ptr()),
            Some(&mut size),
        )
    };
    if status2.is_err() {
        return None;
    }

    let u16_slice: Vec<u16> = buf[..size as usize]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .take_while(|&ch| ch != 0)
        .collect();
    Some(String::from_utf16_lossy(&u16_slice))
}
