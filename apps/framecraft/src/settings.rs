//! The window's settings, kept between runs in `settings.toml` in the user's config folder
//! (`%APPDATA%\FrameCraft` on Windows, `~/Library/Application Support/FrameCraft` on macOS,
//! `$XDG_CONFIG_HOME/framecraft` or `~/.config/framecraft` elsewhere). A missing or unreadable
//! file gives the defaults; a value the app doesn't know is ignored. Holding the assistant's API
//! key, the file is readable by its owner only (on Windows the user folder already is).

use std::fmt;
use std::path::{Path, PathBuf};

use framecraft_assistant::Config;

use framecraft_engine::cmd::database::CeSetup;
use framecraft_engine::cmd::offer::OfferSetup;
use framecraft_i18n::Lang;
use serde::{Deserialize, Serialize};

/// The settings file holds no more than this; a bigger one is not read, so a corrupt or hostile
/// file can't fill memory. Room for the customer offer's four long texts (`offer.setup` caps each
/// at 16 KiB) written out with their escapes, and the rest.
pub(crate) const MAX_BYTES: u64 = 256 * 1024;

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// The interface language the user last chose (`en`, `it`); unset follows the system.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    /// `light` or `dark`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub theme: Option<String>,
    /// The catalog new jobs start on (Options).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub catalog: Option<String>,
    /// The company's CE-marking details (CE setup).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ce: Option<CeSetup>,
    /// How the customer offer looks (Customer offer setup).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub offer: Option<OfferSetup>,
    /// Where Check for updates looks (`owner/repo` or an `https://` address); unset is
    /// FrameCraft's own repository. Only edited in the file.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub update_source: Option<String>,
    /// The assistant's endpoint, model and API key (its settings window); unset: DeepSeek V4.1
    /// Flash on OpenRouter, with no key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub assistant: Option<AssistantSettings>,
}

/// The assistant's settings as the file keeps them; an empty endpoint or model is the default.
#[derive(Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AssistantSettings {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub endpoint: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub model: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub key: String,
}

/// The key is never printed or logged.
impl fmt::Debug for AssistantSettings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AssistantSettings")
            .field("endpoint", &self.endpoint)
            .field("model", &self.model)
            .field("key", &if self.key.is_empty() { "(none)" } else { "(set)" })
            .finish()
    }
}

impl AssistantSettings {
    /// The assistant's configuration: the defaults where the file names nothing.
    pub fn config(&self) -> Config {
        let d = Config::default();
        let or = |v: &str, d: String| if v.trim().is_empty() { d } else { v.trim().to_string() };
        Config { endpoint: or(&self.endpoint, d.endpoint), model: or(&self.model, d.model), key: self.key.trim().to_string() }
    }

    /// What the file keeps for `c`: nothing when it is the default.
    pub fn of(c: &Config) -> Option<AssistantSettings> {
        let d = Config::default();
        let keep = |v: &str, d: &str| if v == d { String::new() } else { v.to_string() };
        let s = AssistantSettings { endpoint: keep(&c.endpoint, &d.endpoint), model: keep(&c.model, &d.model), key: c.key.clone() };
        (s != AssistantSettings::default()).then_some(s)
    }
}

/// The folder FrameCraft keeps its settings in, if the environment names one.
pub fn config_dir() -> Option<PathBuf> {
    let var = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    if cfg!(windows) {
        return var("APPDATA").map(|d| d.join("FrameCraft"));
    }
    if cfg!(target_os = "macos") {
        return var("HOME").map(|h| h.join("Library/Application Support/FrameCraft"));
    }
    var("XDG_CONFIG_HOME").or_else(|| var("HOME").map(|h| h.join(".config"))).map(|d| d.join("framecraft"))
}

impl Settings {
    /// The settings in `dir`, or the defaults.
    pub fn load(dir: &Path) -> Settings {
        let path = dir.join("settings.toml");
        let Ok(meta) = std::fs::metadata(&path) else { return Settings::default() };
        if meta.len() > MAX_BYTES {
            log::warn!("{}: larger than {MAX_BYTES} bytes; using the default settings", path.display());
            return Settings::default();
        }
        match std::fs::read_to_string(&path).map_err(|e| e.to_string()).and_then(|t| toml::from_str(&t).map_err(|e| e.to_string())) {
            Ok(s) => s,
            Err(e) => {
                log::warn!("{}: {e}; using the default settings", path.display());
                Settings::default()
            }
        }
    }

    /// Write the settings to `dir`, creating it.
    pub fn save(&self, dir: &Path) -> Result<(), String> {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        let text = toml::to_string(self).map_err(|e| e.to_string())?;
        let path = dir.join("settings.toml");
        craft_atomic::atomic_write(&path, text.as_bytes()).map_err(|e| format!("{}: {e}", path.display()))?;
        owner_only(&path)
    }
}

/// Let only the file's owner read it: it may hold the assistant's API key.
#[cfg(unix)]
fn owner_only(path: &Path) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600)).map_err(|e| format!("{}: {e}", path.display()))
}

/// The user folder the file is in is the owner's alone.
#[cfg(not(unix))]
fn owner_only(_path: &Path) -> Result<(), String> {
    Ok(())
}

/// The language to start in: `--lang`, then `FRAMECRAFT_LANG`, then the saved choice, then the
/// system's, then English. A code no language matches is passed over.
pub fn start_language(flag: Option<&str>, env: Option<&str>, saved: Option<&str>, system: Option<&str>) -> Lang {
    [flag, env, saved, system].into_iter().flatten().find_map(Lang::from_code).unwrap_or_default()
}
