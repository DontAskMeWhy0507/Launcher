use std::cmp::Ordering;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParsedVersion {
    pub major: u32,
    pub minor: u32,
    pub patch: Option<u32>,
}

impl ParsedVersion {
    pub fn new(major: u32, minor: u32, patch: Option<u32>) -> Self {
        Self {
            major,
            minor,
            patch,
        }
    }
}

impl Ord for ParsedVersion {
    fn cmp(&self, other: &Self) -> Ordering {
        self.major
            .cmp(&other.major)
            .then_with(|| self.minor.cmp(&other.minor))
            .then_with(|| self.patch.cmp(&other.patch))
    }
}

impl PartialOrd for ParsedVersion {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl fmt::Display for ParsedVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.patch {
            Some(p) => write!(f, "{}.{}.{}", self.major, self.minor, p),
            None => write!(f, "{}.{}", self.major, self.minor),
        }
    }
}

pub fn parse_version(tag_name: Option<&str>) -> Option<ParsedVersion> {
    let raw = tag_name?.trim();
    if raw.is_empty() {
        return None;
    }

    let normalized = raw.trim_start_matches(['v', 'V']);
    let parts: Vec<&str> = normalized.split('.').collect();
    if parts.len() < 2 || parts.len() > 4 {
        return None;
    }

    let major = parts[0].parse::<u32>().ok()?;
    let minor = parts[1].parse::<u32>().ok()?;
    let patch = if parts.len() >= 3 {
        Some(parts[2].parse::<u32>().ok()?)
    } else {
        None
    };
    if parts.len() == 4 {
        let _ = parts[3].parse::<u32>().ok()?;
    }

    Some(ParsedVersion {
        major,
        minor,
        patch,
    })
}

pub fn format_version_number(version: Option<&ParsedVersion>) -> Option<String> {
    version.map(|v| v.to_string())
}

pub fn format_version(version: Option<&ParsedVersion>) -> String {
    match format_version_number(version) {
        Some(num) => format!("v{num}"),
        None => "unknown".to_string(),
    }
}

pub fn format_release_version(tag_name: &str, parsed: Option<&ParsedVersion>) -> String {
    let Some(v) = parsed else {
        return tag_name.to_string();
    };
    let formatted = format!("v{v}");
    if tag_name.eq_ignore_ascii_case(&formatted) {
        formatted
    } else {
        format!("{formatted} ({tag_name})")
    }
}
