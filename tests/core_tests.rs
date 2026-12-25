use launcher::core::models::{
    APP_CATEGORY, FAVORITE_TAB, GAME_CATEGORY, LauncherItem, LauncherSettings, ScanCandidate,
    ScanOptions, is_favorite_tab_empty,
};
use launcher::core::normalization::{
    clean_display_name, normalize_category, normalize_tab, normalize_vietnamese_text,
};
use launcher::core::scanner::{
    clean_registry_path, detect_category, existing_launcher_keys, filter_new_candidates,
    is_ignored_directory, is_ignored_executable, normalize_path_key,
};
use launcher::core::settings::SettingsStore;
use launcher::core::updater::{GitHubRelease, GitHubReleaseAsset, find_setup_asset};
use launcher::core::validation::{clean_user_file_input, is_valid_item, looks_like_shell_command};
use launcher::core::version::{ParsedVersion, format_version_number, parse_version};
use std::fs;
use std::path::{Path, PathBuf};
use uuid::Uuid;
use walkdir::WalkDir;

fn temp_config_path() -> PathBuf {
    std::env::temp_dir().join(format!("launcher_test_{}.json", Uuid::new_v4().simple()))
}

#[test]
fn vietnamese_normalization_preserves_diacritics_and_handles_empty() {
    let cases = [
        ("Ứng dụng", "Ứng dụng"),
        ("Trò chơi", "Trò chơi"),
        ("Yêu thích", "Yêu thích"),
        ("Cài đặt hệ thống", "Cài đặt hệ thống"),
        ("Khởi động cùng Windows", "Khởi động cùng Windows"),
        ("  Ứng dụng  ", "Ứng dụng"),
    ];
    for (input, expected) in cases {
        assert_eq!(normalize_vietnamese_text(Some(input)), expected);
    }

    assert_eq!(normalize_vietnamese_text(None), "");
    assert_eq!(normalize_vietnamese_text(Some("   ")), "");
}

#[test]
fn vietnamese_normalization_repairs_double_encoded_utf8() {
    let original = "Ứng dụng";
    // Simulate UTF-8 bytes decoded as Latin-1 chars
    let double_encoded: String = original.as_bytes().iter().map(|&b| b as char).collect();
    let repaired = normalize_vietnamese_text(Some(&double_encoded));
    assert_eq!(repaired, original);
}

#[test]
fn normalize_tab_maps_all_variants_correctly() {
    let cases = [
        (Some("FAVORITES"), FAVORITE_TAB),
        (Some("favorites"), FAVORITE_TAB),
        (Some("Yêu thích"), FAVORITE_TAB),
        (Some("YEU THICH"), FAVORITE_TAB),
        (Some("yeu thich"), FAVORITE_TAB),
        (Some("GAMES"), GAME_CATEGORY),
        (Some("games"), GAME_CATEGORY),
        (Some("KHO GAME"), GAME_CATEGORY),
        (Some("Trò chơi"), GAME_CATEGORY),
        (Some("GAME"), GAME_CATEGORY),
        (Some("game"), GAME_CATEGORY),
        (Some("APPS"), APP_CATEGORY),
        (Some("apps"), APP_CATEGORY),
        (Some("Ứng dụng"), APP_CATEGORY),
        (Some("App"), APP_CATEGORY),
        (Some("Unknown"), APP_CATEGORY),
        (Some(""), APP_CATEGORY),
        (None, APP_CATEGORY),
    ];
    for (input, expected) in cases {
        assert_eq!(normalize_tab(input), expected, "input={input:?}");
    }
}

#[test]
fn normalize_category_maps_all_variants_correctly() {
    let cases = [
        (Some("GAMES"), GAME_CATEGORY),
        (Some("games"), GAME_CATEGORY),
        (Some("KHO GAME"), GAME_CATEGORY),
        (Some("Trò chơi"), GAME_CATEGORY),
        (Some("Game"), GAME_CATEGORY),
        (Some("GAME"), GAME_CATEGORY),
        (Some("APPS"), APP_CATEGORY),
        (Some("apps"), APP_CATEGORY),
        (Some("Ứng dụng"), APP_CATEGORY),
        (Some("App"), APP_CATEGORY),
        (Some("Utility"), APP_CATEGORY),
        (None, APP_CATEGORY),
    ];
    for (input, expected) in cases {
        assert_eq!(normalize_category(input), expected, "input={input:?}");
    }
}

#[test]
fn settings_defaults_and_roundtrip_preserve_vietnamese_and_wpf_schema() {
    let defaults = LauncherSettings::default();
    assert_eq!(defaults.default_tab, FAVORITE_TAB);
    assert!(defaults.open_fullscreen_on_startup);
    assert!(!defaults.minimize_after_launch);
    assert!(!defaults.is_light_theme);
    assert!(defaults.launchers.is_empty());

    let path = temp_config_path();
    let store = SettingsStore::new(&path);

    let settings = LauncherSettings {
        default_tab: "KHO GAME".to_string(),
        open_fullscreen_on_startup: false,
        minimize_after_launch: true,
        is_light_theme: true,
        launchers: vec![
            LauncherItem {
                id: Uuid::new_v4(),
                name: "Liên Minh Huyền Thoại".to_string(),
                category: "KHO GAME".to_string(),
                executable_path: r"D:\Games\LOL\LeagueClient.exe".to_string(),
                icon_path: String::new(),
                is_favorite: true,
                order: 0,
            },
            LauncherItem {
                id: Uuid::new_v4(),
                name: "Bộ gõ Tiếng Việt".to_string(),
                category: "ỨNG DỤNG".to_string(),
                executable_path: r"C:\Program Files\UniKey\UniKeyNT.exe".to_string(),
                icon_path: String::new(),
                is_favorite: false,
                order: 1,
            },
        ],
    };

    store.save(&settings).expect("save settings");
    assert!(path.exists());

    // Ensure PascalCase JSON keys match WPF v4.2.0 schema
    let raw_json = fs::read_to_string(&path).expect("read json");
    assert!(raw_json.contains("\"Launchers\""));
    assert!(raw_json.contains("\"DefaultTab\""));
    assert!(raw_json.contains("\"ExecutablePath\""));
    assert!(raw_json.contains("\"IsFavorite\""));

    let loaded = store.load().expect("load settings");
    assert_eq!(loaded, settings);

    let _ = fs::remove_file(&path);
    let _ = fs::remove_file(format!("{}.bak", path.display()));
}

#[test]
fn settings_load_wpf_v4_partial_json_and_recover_from_backup() {
    let path = temp_config_path();
    let bak_path = PathBuf::from(format!("{}.bak", path.display()));

    // Partial seed JSON like Data/launchers.json
    let wpf_json = r#"{
  "Launchers": [
    {
      "Name": "STEAM",
      "ExecutablePath": "C:\\Program Files (x86)\\Steam\\steam.exe",
      "IsFavorite": true,
      "Category": "GAMES"
    }
  ],
  "DefaultTab": "FAVORITES",
  "IsLightTheme": false
}"#;
    fs::write(&path, wpf_json).expect("write partial json");

    let store = SettingsStore::new(&path);
    let loaded = store.load().expect("load partial wpf json");
    assert_eq!(loaded.launchers.len(), 1);
    assert_eq!(loaded.launchers[0].name, "STEAM");
    assert!(loaded.open_fullscreen_on_startup);

    // Save once so .bak is created, then corrupt main file and verify recovery from .bak
    store.save(&loaded).expect("save to create bak");
    fs::write(&path, "{corrupt json").expect("corrupt main json");
    let recovered = store.load().expect("recover from .bak");
    assert_eq!(recovered.launchers[0].name, "STEAM");

    let _ = fs::remove_file(&path);
    let _ = fs::remove_file(&bak_path);
}

#[test]
fn validation_checks_files_folders_uris_and_shell_commands() {
    let current_exe = std::env::current_exe().expect("current_exe");
    let valid_file = LauncherItem {
        name: "Test App".to_string(),
        executable_path: current_exe.to_string_lossy().to_string(),
        ..Default::default()
    };
    assert!(is_valid_item(&valid_file, |_| None));

    let win_dir = std::env::var("WINDIR").unwrap_or_else(|_| r"C:\Windows".to_string());
    let valid_folder = LauncherItem {
        name: "Windows Folder".to_string(),
        executable_path: win_dir,
        ..Default::default()
    };
    assert!(is_valid_item(&valid_folder, |_| None));

    let missing = LauncherItem {
        name: "Ghost".to_string(),
        executable_path: r"C:\NonExistent_Dir_12345\ghost.exe".to_string(),
        ..Default::default()
    };
    assert!(!is_valid_item(&missing, |_| None));

    for empty in ["", "   "] {
        assert!(!is_valid_item(
            &LauncherItem {
                executable_path: empty.to_string(),
                ..Default::default()
            },
            |_| None
        ));
    }

    for uri in [
        "steam://rungameid/730",
        "steam://rungameid/570",
        "com.epicgames.launcher://apps/Fortnite?action=launch",
        "battlenet://WoW",
        "https://store.steampowered.com",
        "http://localhost:8080",
        "ms-clock:",
    ] {
        assert!(looks_like_shell_command(uri), "uri={uri}");
        assert!(is_valid_item(
            &LauncherItem {
                executable_path: uri.to_string(),
                ..Default::default()
            },
            |_| None
        ));
    }

    for cmd in [
        "calc.exe",
        "calc",
        "explorer.exe",
        "cmd.exe",
        "powershell.exe",
        "control.exe",
    ] {
        assert!(looks_like_shell_command(cmd), "cmd={cmd}");
        assert!(is_valid_item(
            &LauncherItem {
                executable_path: cmd.to_string(),
                ..Default::default()
            },
            |_| None
        ));
    }

    assert_eq!(
        clean_user_file_input("  \"@C:\\Program Files\\App\\app.exe\"  "),
        r"C:\Program Files\App\app.exe"
    );
}

#[test]
fn version_parsing_and_comparison_match_wpf_behavior() {
    let valid = [
        ("v4.1.1", 4, 1, Some(1)),
        ("V4.1.1", 4, 1, Some(1)),
        ("4.1.1", 4, 1, Some(1)),
        ("v4.0.0", 4, 0, Some(0)),
        ("v3.1", 3, 1, None),
        ("  v4.2.0  ", 4, 2, Some(0)),
        ("v5.0.0", 5, 0, Some(0)),
    ];
    for (tag, maj, min, pat) in valid {
        let parsed = parse_version(Some(tag)).expect("valid tag");
        assert_eq!(parsed.major, maj);
        assert_eq!(parsed.minor, min);
        assert_eq!(parsed.patch, pat);
    }

    for invalid in [None, Some(""), Some("   "), Some("not-a-version"), Some("release-candidate")] {
        assert!(parse_version(invalid).is_none());
    }

    let current = parse_version(Some("4.1.0")).unwrap();
    let newer = parse_version(Some("v4.1.1")).unwrap();
    let older = parse_version(Some("v4.0.1")).unwrap();
    let equal = parse_version(Some("4.1.0")).unwrap();
    assert!(newer > current);
    assert!(older < current);
    assert!(!(equal > current));

    assert_eq!(
        format_version_number(Some(&ParsedVersion::new(4, 1, Some(1)))).as_deref(),
        Some("4.1.1")
    );
    assert_eq!(
        format_version_number(Some(&ParsedVersion::new(4, 2, None))).as_deref(),
        Some("4.2")
    );
    assert_eq!(format_version_number(None), None);
}

#[test]
fn favorite_tab_empty_behavior_matches_spec() {
    let non_fav = vec![LauncherItem {
        name: "App 1".to_string(),
        is_favorite: false,
        category: APP_CATEGORY.to_string(),
        ..Default::default()
    }];
    assert!(is_favorite_tab_empty(false, FAVORITE_TAB, &non_fav));
    assert!(!is_favorite_tab_empty(true, FAVORITE_TAB, &non_fav));
    assert!(!is_favorite_tab_empty(false, GAME_CATEGORY, &non_fav));

    let with_fav = vec![LauncherItem {
        name: "App 1".to_string(),
        is_favorite: true,
        category: APP_CATEGORY.to_string(),
        ..Default::default()
    }];
    assert!(!is_favorite_tab_empty(false, FAVORITE_TAB, &with_fav));
}

#[test]
fn scanner_helpers_filter_dedup_and_clean_properly() {
    assert!(is_ignored_executable(r"C:\App\unins000.exe"));
    assert!(is_ignored_executable(r"C:\App\vcredist_x64.exe"));
    assert!(!is_ignored_executable(r"C:\App\Steam.exe"));

    assert!(is_ignored_directory("Windows"));
    assert!(is_ignored_directory("node_modules"));
    assert!(!is_ignored_directory("Games"));

    assert_eq!(
        clean_registry_path(Some(r#""C:\Program Files\App\app.exe",0"#)).as_deref(),
        Some(r"C:\Program Files\App\app.exe")
    );
    assert_eq!(
        clean_display_name("Cyberpunk 2077 - Shortcut.exe"),
        "CYBERPUNK 2077"
    );
    assert_eq!(
        detect_category("Valorant", r"C:\Riot Games\VALORANT\live\VALORANT.exe", None),
        GAME_CATEGORY
    );

    let existing = vec![LauncherItem {
        executable_path: r"C:\Games\Game.lnk".to_string(),
        ..Default::default()
    }];
    let keys = existing_launcher_keys(&existing, &|p| {
        if p.ends_with("Game.lnk") {
            Some(r"D:\Games\Game\game.exe".to_string())
        } else {
            None
        }
    });
    assert!(keys.contains(&normalize_path_key(Some(r"D:\Games\Game\game.exe"))));

    let candidates = vec![
        ScanCandidate {
            name: "GAME".to_string(),
            executable_path: r"D:\Games\Game\game.exe".to_string(),
            category: GAME_CATEGORY.to_string(),
            source: "Game Folder".to_string(),
            drive: "D:".to_string(),
            icon_path: String::new(),
        },
        ScanCandidate {
            name: "NEW APP".to_string(),
            executable_path: r"C:\Apps\new.exe".to_string(),
            category: APP_CATEGORY.to_string(),
            source: "Program Files".to_string(),
            drive: "C:".to_string(),
            icon_path: String::new(),
        },
    ];
    let filtered = filter_new_candidates(candidates, &keys, &|_| None);
    assert_eq!(filtered.len(), 1);
    assert_eq!(filtered[0].name, "NEW APP");
    let _opts = ScanOptions::default();
}

#[test]
fn updater_finds_setup_exe_asset() {
    let release = GitHubRelease {
        tag_name: "V5.0.0".to_string(),
        assets: vec![
            GitHubReleaseAsset {
                name: "notes.txt".to_string(),
                browser_download_url: "https://example.com/notes.txt".to_string(),
            },
            GitHubReleaseAsset {
                name: "LauncherSetup.exe".to_string(),
                browser_download_url: "https://example.com/LauncherSetup.exe".to_string(),
            },
        ],
    };
    let setup = find_setup_asset(&release).expect("setup asset");
    assert_eq!(setup.name, "LauncherSetup.exe");
}

#[test]
fn source_files_have_no_mojibake_or_c1_controls() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let exts = ["rs", "toml", "json", "iss", "manifest"];
    let mojibake_patterns = [
        "áº",
        "á»",
        "Ä‘",
        "Æ°",
        "Â·",
        "\u{00C3}\u{00A0}",
        "\u{00C3}\u{00A1}",
        "\u{00C3}\u{00AA}",
        "\u{00C3}\u{00B4}",
        "\u{00C3}\u{00A9}",
        "\u{00C3}\u{00A8}",
        "\u{00C3}\u{00BD}",
        "\u{00C3}\u{00B2}",
        "\u{00C3}\u{00B3}",
        "\u{00C3}\u{00B9}",
        "\u{00C3}\u{00BA}",
    ];

    let mut violations = Vec::new();
    for entry in WalkDir::new(root)
        .into_iter()
        .filter_entry(|e| {
            let name = e.file_name().to_string_lossy();
            !matches!(
                name.as_ref(),
                "target" | "bin" | "obj" | "dist" | "Output" | ".git" | ".superpowers" | "tests"
            )
        })
        .filter_map(Result::ok)
    {
        if !entry.file_type().is_file() {
            continue;
        }
        let ext = entry
            .path()
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        if !exts.contains(&ext.as_str()) {
            continue;
        }
        let content = fs::read_to_string(entry.path()).expect("utf8 source");
        for (idx, line) in content.lines().enumerate() {
            if line.chars().any(|c| ('\u{0080}'..='\u{009F}').contains(&c)) {
                violations.push(format!("{}:{} C1 control char", entry.path().display(), idx + 1));
            }
            for pat in mojibake_patterns {
                if line.contains(pat) && !line.contains("á»") {
                    violations.push(format!(
                        "{}:{} mojibake '{pat}'",
                        entry.path().display(),
                        idx + 1
                    ));
                }
            }
        }
    }
    assert!(violations.is_empty(), "Violations: {violations:#?}");
}

#[test]
fn ui_sources_contain_expected_english_labels() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src").join("ui");
    let mut combined = String::new();
    for entry in WalkDir::new(&root).into_iter().filter_map(Result::ok) {
        if entry.file_type().is_file() {
            combined.push_str(&fs::read_to_string(entry.path()).expect("read ui rs"));
            combined.push('\n');
        }
    }

    for expected in [
        "\"OFF\"",
        "\"ON\"",
        "\"System Settings\"",
        "\"LIBRARY & APP MANAGEMENT\"",
        "\"Auto-Scan & Cleanup Applications\"",
        "\"CLEAN MISSING APPS\"",
        "\"AUTO SCAN\"",
        "\"STOP\"",
        "\"Recent Software\"",
        "\"Game Drives (Steam/Epic/D:)\"",
        "\"BROWSE FOLDER\"",
        "\"SELECT ALL\"",
        "\"DESELECT ALL\"",
        "\"ADD SELECTED\"",
        "\"BEHAVIOR & STARTUP\"",
        "\"Start with Windows\"",
        "\"Launch in Fullscreen\"",
        "\"Minimize After Launch\"",
        "\"APPEARANCE & UPDATES\"",
        "\"Light Theme\"",
        "\"Launcher Updates\"",
        "\"CHECK NOW\"",
        "\"UPDATE\"",
        "\"No favorite applications yet.\"",
    ] {
        assert!(combined.contains(expected), "Missing UI label {expected}");
    }
}
