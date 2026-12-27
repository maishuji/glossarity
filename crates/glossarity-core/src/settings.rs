//! What the user chose, kept in a small text file.

use std::collections::BTreeMap;
use std::env;
use std::error::Error;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// Limits of the text size, in percent of the desktop's own size.
pub const TEXT_SIZES: std::ops::RangeInclusive<u16> = 50..=300;
/// Change for one step of the mouse wheel.
const TEXT_SIZE_STEP: i32 = 10;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub enabled: bool,
    /// Language of the interface, such as `ko` or `ja`.
    pub source: String,
    /// Language of the translations, such as `en` or `fr`.
    pub target: String,
    /// Default text size in percent.
    pub text_size: u16,
    /// Sizes chosen with the mouse wheel, for each screen.
    pub screens: BTreeMap<String, u16>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: true,
            source: "ko".to_owned(),
            target: "en".to_owned(),
            text_size: 100,
            screens: BTreeMap::new(),
        }
    }
}

impl Settings {
    /// Reads the file. Without one, the defaults apply.
    pub fn load(path: &Path) -> Result<Self, Box<dyn Error>> {
        match fs::read_to_string(path) {
            Ok(text) => Ok(toml::from_str(&text)?),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(error) => Err(error.into()),
        }
    }

    /// Changes the file and returns the result. Reading it again first keeps
    /// what another process changed. A damaged file is left alone.
    pub fn update(path: &Path, change: impl FnOnce(&mut Self)) -> Result<Self, Box<dyn Error>> {
        let mut settings = Self::load(path)?;
        change(&mut settings);
        let text = toml::to_string(&settings)?;
        if let Some(directory) = path.parent() {
            fs::create_dir_all(directory)?;
        }
        // A reader sees the old file or the new one, never a half-written one.
        let temporary = path.with_extension(format!("tmp{}", std::process::id()));
        fs::write(&temporary, text)?;
        fs::rename(&temporary, path)?;
        Ok(settings)
    }

    /// Text size on a screen, in percent.
    pub fn text_size_on(&self, screen: &str) -> u16 {
        let size = self.screens.get(screen).unwrap_or(&self.text_size);
        *size.clamp(TEXT_SIZES.start(), TEXT_SIZES.end())
    }

    /// Makes the text on a screen larger (positive steps) or smaller.
    pub fn resize_on(&mut self, screen: &str, steps: i32) {
        let size = i32::from(self.text_size_on(screen)) + steps * TEXT_SIZE_STEP;
        let limits = i32::from(*TEXT_SIZES.start())..=i32::from(*TEXT_SIZES.end());
        let size = size.clamp(*limits.start(), *limits.end()) as u16;
        self.screens.insert(screen.to_owned(), size);
    }
}

/// Usual place of the file (XDG Base Directory).
pub fn default_path() -> PathBuf {
    let variable = |name| env::var_os(name).filter(|value| !value.is_empty());
    let directory = variable("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(variable("HOME").unwrap_or_default()).join(".config"));
    directory.join("glossarity/settings.toml")
}

#[cfg(test)]
mod tests {
    use super::Settings;
    use std::fs;

    #[test]
    fn changes_are_kept() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("new/settings.toml");
        assert_eq!(Settings::load(&path).unwrap(), Settings::default());
        Settings::update(&path, |settings| settings.target = "fr".to_owned()).unwrap();
        // The second change does not undo the first one.
        let settings = Settings::update(&path, |settings| settings.resize_on("eDP", 2)).unwrap();
        assert_eq!(settings.target, "fr");
        assert_eq!(settings, Settings::load(&path).unwrap());
        assert_eq!(fs::read_dir(path.parent().unwrap()).unwrap().count(), 1);
    }

    #[test]
    fn a_partial_file_uses_defaults_and_a_damaged_one_is_not_overwritten() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("settings.toml");
        fs::write(&path, "enabled = false\nunknown = 1\n").unwrap();
        let settings = Settings::load(&path).unwrap();
        assert!(!settings.enabled);
        assert_eq!(settings.source, "ko");
        assert_eq!(settings.target, "en");

        fs::write(&path, "enabled = maybe").unwrap();
        assert!(Settings::update(&path, |settings| settings.enabled = true).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "enabled = maybe");
    }

    #[test]
    fn each_screen_has_its_size_within_limits() {
        let mut settings = Settings::default();
        settings.resize_on("eDP", 3);
        settings.resize_on("HDMI", -1);
        assert_eq!(settings.text_size_on("eDP"), 130);
        assert_eq!(settings.text_size_on("HDMI"), 90);
        assert_eq!(settings.text_size_on("other"), 100);
        settings.resize_on("eDP", 100);
        settings.resize_on("HDMI", -100);
        assert_eq!(settings.text_size_on("eDP"), 300);
        assert_eq!(settings.text_size_on("HDMI"), 50);
        settings.text_size = 9999;
        assert_eq!(settings.text_size_on("other"), 300);
    }
}
