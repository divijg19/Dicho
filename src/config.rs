//! Minimal user configuration for colour and content source defaults.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use crate::lesson_state::Direction;
use crate::lesson_state::{LessonMode, LessonTheme};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ColorPolicy {
    #[default]
    Auto,
    Always,
    Never,
}

impl ColorPolicy {
    pub fn name(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Always => "always",
            Self::Never => "never",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DisplayPolicy {
    /// Replace the lesson screen in place.
    #[default]
    Pages,
    /// Append output like a normal command.
    Scroll,
}

impl DisplayPolicy {
    pub fn name(self) -> &'static str {
        match self {
            Self::Pages => "pages",
            Self::Scroll => "scroll",
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    #[serde(default)]
    pub color: ColorPolicy,
    #[serde(default)]
    pub source: Option<PathBuf>,
    /// Mode used when a new lesson starts without an explicit choice.
    #[serde(default)]
    pub lesson_mode: Option<LessonMode>,
    /// Activity mix used when a new lesson starts without an explicit choice.
    #[serde(default)]
    pub lesson_theme: Option<LessonTheme>,
    /// Prompt language for recall and cloze in new lessons.
    #[serde(default)]
    pub direction: Option<Direction>,
    /// Whether interactive lessons replace the screen.
    #[serde(default)]
    pub display: DisplayPolicy,
}

impl Config {
    pub fn load() -> Result<Self> {
        Self::from_path(&Self::path()?)
    }

    pub fn from_path(path: &Path) -> Result<Self> {
        if !path.exists() {
            return Ok(Self::default());
        }
        let text =
            fs::read_to_string(path).with_context(|| format!("cannot read {}", path.display()))?;
        let config: Self = serde_json::from_str(&text)
            .with_context(|| format!("invalid configuration in {}", path.display()))?;
        if config.lesson_mode.is_some() && config.lesson_theme.is_some() {
            anyhow::bail!(
                "lesson_mode and lesson_theme cannot both be set in {}; choose one",
                path.display()
            );
        }
        Ok(config)
    }

    pub fn path() -> Result<PathBuf> {
        if let Some(dir) = std::env::var_os("DICHO_CONFIG_DIR")
            && !dir.is_empty()
        {
            return Ok(PathBuf::from(dir).join("config.json"));
        }
        if let Some(dir) = std::env::var_os("XDG_CONFIG_HOME")
            && !dir.is_empty()
        {
            return Ok(PathBuf::from(dir).join("dicho").join("config.json"));
        }
        let home = std::env::var_os("HOME").context("HOME is not set")?;
        Ok(PathBuf::from(home)
            .join(".config")
            .join("dicho")
            .join("config.json"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config_path(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "dicho-config-test-{name}-{}.json",
            std::process::id()
        ))
    }

    #[test]
    fn missing_config_uses_defaults() {
        let config = Config::from_path(&config_path("missing")).expect("config should load");
        assert_eq!(config.color, ColorPolicy::Auto);
        assert!(config.source.is_none());
    }

    #[test]
    fn config_file_is_parsed() {
        let path = config_path("parsed");
        fs::write(
            &path,
            "{\"color\":\"never\",\"source\":\"/tmp/collection.jsonl\"}",
        )
        .expect("fixture should be written");
        let config = Config::from_path(&path).expect("config should load");
        assert_eq!(config.color, ColorPolicy::Never);
        assert_eq!(config.source, Some(PathBuf::from("/tmp/collection.jsonl")));
        fs::remove_file(path).ok();
    }

    #[test]
    fn partial_config_uses_defaults_for_missing_fields() {
        let path = config_path("partial");
        fs::write(&path, "{}").expect("fixture should be written");
        let config = Config::from_path(&path).expect("config should load");
        assert_eq!(config.color, ColorPolicy::Auto);
        assert!(config.source.is_none());
        fs::remove_file(path).ok();
    }

    #[test]
    fn lesson_mode_is_parsed() {
        let path = config_path("lesson-mode");
        fs::write(&path, "{\"lesson_mode\":\"recall\"}").expect("fixture should be written");
        let config = Config::from_path(&path).expect("config should load");
        assert_eq!(config.lesson_mode, Some(LessonMode::Recall));
        fs::remove_file(path).ok();
    }

    #[test]
    fn display_policy_is_parsed() {
        let path = config_path("display");
        fs::write(&path, "{\"display\":\"scroll\"}").expect("fixture should be written");
        let config = Config::from_path(&path).expect("config should load");
        assert_eq!(config.display, DisplayPolicy::Scroll);
        fs::remove_file(path).ok();
    }

    #[test]
    fn lesson_preferences_are_parsed() {
        let path = config_path("preferences");
        fs::write(
            &path,
            "{\"lesson_theme\":\"words\",\"direction\":\"mixed\"}",
        )
        .expect("fixture should be written");
        let config = Config::from_path(&path).expect("config should load");
        assert_eq!(config.lesson_theme, Some(LessonTheme::Words));
        assert_eq!(
            config.direction,
            Some(crate::lesson_state::Direction::Mixed)
        );
        fs::remove_file(path).ok();
    }

    #[test]
    fn conflicting_or_unknown_settings_are_rejected() {
        for (content, expected) in [
            (
                "{\"lesson_mode\":\"read\",\"lesson_theme\":\"words\"}",
                "cannot both be set",
            ),
            ("{\"colour\":\"never\"}", "unknown field"),
        ] {
            let path = config_path("rejected");
            fs::write(&path, content).expect("fixture should be written");
            let error = Config::from_path(&path).expect_err("config should be rejected");
            assert!(format!("{error:#}").contains(expected), "{error:#}");
            fs::remove_file(path).ok();
        }
    }

    #[test]
    fn invalid_lesson_mode_is_rejected_with_the_path() {
        let path = config_path("bad-lesson-mode");
        fs::write(&path, "{\"lesson_mode\":\"quiz\"}").expect("fixture should be written");
        let error = Config::from_path(&path).expect_err("config should be rejected");
        assert!(format!("{error:#}").contains(&path.display().to_string()));
        fs::remove_file(path).ok();
    }

    #[test]
    fn malformed_config_is_rejected() {
        let path = config_path("malformed");
        fs::write(&path, "{bad").expect("fixture should be written");
        assert!(Config::from_path(&path).is_err());
        fs::remove_file(path).ok();
    }
}
