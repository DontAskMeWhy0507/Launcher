use crate::core::models::LauncherItem;
use std::path::Path;

pub fn looks_like_shell_command(path: &str) -> bool {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return false;
    }

    // Check URI schemes like steam://, com.epicgames.launcher://, https://, ms-clock:
    if let Some(colon_idx) = trimmed.find(':') {
        let scheme = &trimmed[..colon_idx];
        // Exclude Windows drive letter like C:\...
        let is_drive_letter = scheme.len() == 1 && scheme.chars().all(|c| c.is_ascii_alphabetic());
        let is_valid_scheme = !scheme.is_empty()
            && !is_drive_letter
            && scheme
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '+' || c == '-' || c == '.');
        if is_valid_scheme && !scheme.eq_ignore_ascii_case("file") {
            return true;
        }
    }

    if !trimmed.contains('\\') && !trimmed.contains('/') {
        let lower = trimmed.to_ascii_lowercase();
        if lower.ends_with(".exe") || lower == "calc" {
            return true;
        }
    }

    false
}

pub fn expand_env_vars(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(start) = rest.find('%') {
        out.push_str(&rest[..start]);
        let after_start = &rest[start + 1..];
        if let Some(end) = after_start.find('%') {
            let var_name = &after_start[..end];
            if !var_name.is_empty()
                && let Ok(val) = std::env::var(var_name)
            {
                out.push_str(&val);
            } else {
                out.push('%');
                out.push_str(var_name);
                out.push('%');
            }
            rest = &after_start[end + 1..];
        } else {
            out.push('%');
            rest = after_start;
            break;
        }
    }
    out.push_str(rest);
    out
}

pub fn clean_user_file_input(raw: &str) -> String {
    let trimmed = raw.trim_matches(|c: char| matches!(c, '"' | ' ' | '@' | '\'' | '\t' | '\n' | '\r'));
    if trimmed.to_ascii_lowercase().starts_with("file://") {
        let without_scheme = &trimmed[7..];
        let without_leading = without_scheme.trim_start_matches('/');
        let decoded = without_leading.replace("%20", " ");
        return decoded.replace('/', "\\");
    }
    trimmed.to_string()
}

pub fn is_valid_item<F>(item: &LauncherItem, resolve_lnk_target: F) -> bool
where
    F: Fn(&str) -> Option<String>,
{
    is_valid_path(&item.executable_path, resolve_lnk_target)
}

pub fn is_valid_path<F>(raw_path: &str, resolve_lnk_target: F) -> bool
where
    F: Fn(&str) -> Option<String>,
{
    let path = raw_path.trim();
    if path.is_empty() {
        return false;
    }

    if looks_like_shell_command(path) {
        return true;
    }

    let expanded = expand_env_vars(path);
    let expanded_path = Path::new(&expanded);
    if expanded_path.exists() {
        if path.to_ascii_lowercase().ends_with(".lnk")
            && let Some(target) = resolve_lnk_target(&expanded)
        {
            let target_trimmed = target.trim();
            if !target_trimmed.is_empty() {
                let expanded_target = expand_env_vars(target_trimmed);
                if !Path::new(&expanded_target).exists()
                    && !looks_like_shell_command(target_trimmed)
                {
                    return false;
                }
            }
        }
        return true;
    }

    if let Some(after_quote) = path.strip_prefix('"')
        && let Some(closing) = after_quote.find('"')
        && closing > 0
    {
        let inner = expand_env_vars(&after_quote[..closing]);
        if Path::new(&inner).exists() {
            return true;
        }
    }

    false
}
