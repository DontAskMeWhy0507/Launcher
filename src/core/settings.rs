use crate::core::models::LauncherSettings;
use crate::core::paths;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct SettingsStore {
    config_path: PathBuf,
}

impl Default for SettingsStore {
    fn default() -> Self {
        Self::new(paths::config_path())
    }
}

impl SettingsStore {
    pub fn new(config_path: impl Into<PathBuf>) -> Self {
        Self {
            config_path: config_path.into(),
        }
    }

    pub fn config_path(&self) -> &Path {
        &self.config_path
    }

    pub fn load(&self) -> io::Result<LauncherSettings> {
        let _ = paths::ensure_data_directories();

        if let Some(parent) = self.config_path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent)?;
        }

        let legacy_path = paths::exe_dir().join("launchers.json");
        if !self.config_path.exists() && legacy_path.exists() && legacy_path != self.config_path {
            let _ = fs::copy(&legacy_path, &self.config_path);
        }

        let seed_path = paths::seed_config_path();
        if !self.config_path.exists() && seed_path.exists() && seed_path != self.config_path {
            let _ = fs::copy(&seed_path, &self.config_path);
        }

        if !self.config_path.exists() {
            return Ok(LauncherSettings::default());
        }

        self.read_settings(&self.config_path)
    }

    pub fn save(&self, settings: &LauncherSettings) -> io::Result<()> {
        let _ = paths::ensure_data_directories();
        if let Some(parent) = self.config_path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent)?;
        }

        let tmp_path = PathBuf::from(format!("{}.tmp", self.config_path.display()));
        let bak_path = PathBuf::from(format!("{}.bak", self.config_path.display()));

        let json = serde_json::to_string_pretty(settings)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        fs::write(&tmp_path, json.as_bytes())?;

        if self.config_path.exists() {
            let _ = fs::copy(&self.config_path, &bak_path);
        }

        #[cfg(windows)]
        if self.config_path.exists() {
            let _ = fs::remove_file(&self.config_path);
        }
        fs::rename(&tmp_path, &self.config_path)?;
        Ok(())
    }

    fn read_settings(&self, path: &Path) -> io::Result<LauncherSettings> {
        let content = fs::read_to_string(path)?;
        let stripped = content.trim_start_matches('\u{FEFF}');
        match serde_json::from_str::<LauncherSettings>(stripped) {
            Ok(settings) => Ok(settings),
            Err(err) => {
                let bak_path = PathBuf::from(format!("{}.bak", self.config_path.display()));
                if bak_path.exists() {
                    let bak_content = fs::read_to_string(&bak_path)?;
                    let bak_stripped = bak_content.trim_start_matches('\u{FEFF}');
                    serde_json::from_str::<LauncherSettings>(bak_stripped)
                        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, err))
                } else {
                    Err(io::Error::new(io::ErrorKind::InvalidData, err))
                }
            }
        }
    }
}
