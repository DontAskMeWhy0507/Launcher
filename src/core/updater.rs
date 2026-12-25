use serde::Deserialize;
use std::fs::File;
use std::io::Write;
use std::path::PathBuf;

pub const LATEST_RELEASE_API_URL: &str =
    "https://api.github.com/repos/DontAskMeWhy0507/Launcher/releases/latest";
pub const LATEST_RELEASE_WEB_URL: &str =
    "https://github.com/DontAskMeWhy0507/Launcher/releases/latest";
const USER_AGENT: &str = "Launcher-Updater";

#[derive(Debug, Clone, Deserialize)]
pub struct GitHubRelease {
    #[serde(default)]
    pub tag_name: String,
    #[serde(default)]
    pub assets: Vec<GitHubReleaseAsset>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct GitHubReleaseAsset {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub browser_download_url: String,
}

pub fn find_setup_asset(release: &GitHubRelease) -> Option<GitHubReleaseAsset> {
    release
        .assets
        .iter()
        .find(|asset| {
            let lower = asset.name.to_ascii_lowercase();
            lower.ends_with(".exe") && lower.contains("setup")
        })
        .cloned()
}

pub async fn fetch_latest_release() -> Result<Option<GitHubRelease>, String> {
    let client = reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .build()
        .map_err(|e| e.to_string())?;

    if let Ok(resp) = client.get(LATEST_RELEASE_API_URL).send().await
        && resp.status().is_success()
        && let Ok(release) = resp.json::<GitHubRelease>().await
        && !release.tag_name.trim().is_empty()
    {
        return Ok(Some(release));
    }

    fetch_latest_release_from_web_redirect().await
}

async fn fetch_latest_release_from_web_redirect() -> Result<Option<GitHubRelease>, String> {
    let client = reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|e| e.to_string())?;

    let resp = client
        .get(LATEST_RELEASE_WEB_URL)
        .send()
        .await
        .map_err(|e| e.to_string())?;

    let Some(location) = resp.headers().get(reqwest::header::LOCATION) else {
        return Ok(None);
    };
    let loc_str = location.to_str().unwrap_or_default().trim_end_matches('/');
    let Some(tag_name) = loc_str.split('/').next_back().filter(|s| !s.is_empty()) else {
        return Ok(None);
    };

    Ok(Some(GitHubRelease {
        tag_name: tag_name.to_string(),
        assets: vec![GitHubReleaseAsset {
            name: "LauncherSetup.exe".to_string(),
            browser_download_url: format!(
                "https://github.com/DontAskMeWhy0507/Launcher/releases/download/{tag_name}/LauncherSetup.exe"
            ),
        }],
    }))
}

pub async fn download_installer(url: &str, file_name: &str) -> Result<PathBuf, String> {
    let client = reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .build()
        .map_err(|e| e.to_string())?;

    let mut resp = client
        .get(url)
        .send()
        .await
        .map_err(|e| e.to_string())?
        .error_for_status()
        .map_err(|e| e.to_string())?;

    let download_path = std::env::temp_dir().join(file_name);
    let mut file = File::create(&download_path).map_err(|e| e.to_string())?;

    while let Some(chunk) = resp.chunk().await.map_err(|e| e.to_string())? {
        file.write_all(&chunk).map_err(|e| e.to_string())?;
    }
    file.flush().map_err(|e| e.to_string())?;
    Ok(download_path)
}
