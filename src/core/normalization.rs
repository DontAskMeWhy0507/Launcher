use crate::core::models::{APP_CATEGORY, FAVORITE_TAB, GAME_CATEGORY};

pub fn normalize_vietnamese_text(value: Option<&str>) -> String {
    let Some(raw) = value else {
        return String::new();
    };
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }

    if trimmed.contains('Ã') || trimmed.contains("á»") || trimmed.contains('Ä') {
        let bytes: Option<Vec<u8>> = trimmed
            .chars()
            .map(|ch| u8::try_from(ch as u32).ok())
            .collect();
        if let Some(latin1_bytes) = bytes
            && let Ok(repaired) = String::from_utf8(latin1_bytes)
            && !repaired.contains('\u{FFFD}')
            && !repaired.contains('?')
        {
            return repaired;
        }
    }

    trimmed.to_string()
}

pub fn normalize_tab(tab: Option<&str>) -> &'static str {
    let normalized = normalize_vietnamese_text(tab);
    let upper = normalized.to_uppercase();
    if upper.contains("FAVORITE")
        || upper.contains("YÊU")
        || upper.contains("YEU")
        || upper.contains("YÃ")
    {
        return FAVORITE_TAB;
    }

    if upper.contains(GAME_CATEGORY)
        || upper.contains("KHO GAME")
        || upper.contains("GAME")
        || upper.contains("CHƠI")
        || upper.contains("CHOI")
    {
        return GAME_CATEGORY;
    }

    APP_CATEGORY
}

pub fn normalize_category(category: Option<&str>) -> &'static str {
    let normalized = normalize_vietnamese_text(category);
    let upper = normalized.to_uppercase();
    if upper.contains(GAME_CATEGORY)
        || upper.contains("KHO GAME")
        || upper.contains("GAME")
        || upper.contains("CHƠI")
        || upper.contains("CHOI")
    {
        GAME_CATEGORY
    } else {
        APP_CATEGORY
    }
}

pub fn clean_display_name(name: &str) -> String {
    let mut out = replace_ascii_case_insensitive(name, " - Shortcut", "");
    out = replace_ascii_case_insensitive(&out, ".exe", "");
    out.trim().to_uppercase()
}

fn replace_ascii_case_insensitive(haystack: &str, needle: &str, replacement: &str) -> String {
    let lower_haystack = haystack.to_lowercase();
    let lower_needle = needle.to_lowercase();
    let mut result = String::with_capacity(haystack.len());
    let mut i = 0;
    while i < haystack.len() {
        if lower_haystack[i..].starts_with(&lower_needle) {
            result.push_str(replacement);
            i += needle.len();
        } else if let Some(ch) = haystack[i..].chars().next() {
            result.push(ch);
            i += ch.len_utf8();
        } else {
            break;
        }
    }
    result
}
