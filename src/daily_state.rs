//! Encounter rotation state per content source.

use std::collections::BTreeMap;
use std::fs::File;
use std::path::{Path, PathBuf};

use anyhow::Result;
use serde::{Deserialize, Serialize};

use crate::storage::{data_dir, load_state, lock_state, save_state, source_key};

const RECENT_LIMIT: usize = 10;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct DailyData {
    #[serde(default)]
    date: String,
    #[serde(default)]
    count: u32,
    #[serde(default)]
    recent: Vec<String>,
}

/// Rotation state for every content source.
#[derive(Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct DailyState {
    #[serde(default)]
    sources: BTreeMap<String, DailyData>,
}

impl DailyState {
    fn get(&self, source: &str) -> DailyData {
        self.sources.get(source).cloned().unwrap_or_default()
    }

    fn set(&mut self, source: &str, data: DailyData) {
        self.sources.insert(source.to_owned(), data);
    }
}

/// Tracks how many times the default command ran on a given UTC date.
///
/// State is kept per content source. The lock covers the whole read, modify,
/// write cycle so overlapping invocations do not lose counts.
pub struct Rotation {
    path: PathBuf,
    source: String,
    state: DailyState,
    data: DailyData,
    _lock: File,
}

impl Rotation {
    pub fn load(source: Option<&Path>) -> Result<Self> {
        Self::from_path(data_dir()?.join("daily-state.json"), source)
    }

    fn from_path(path: PathBuf, source: Option<&Path>) -> Result<Self> {
        let source = source_key(source)?;
        let lock = lock_state(&path)?;
        let state: DailyState = load_state(&path)?;
        let data = state.get(&source);
        Ok(Self {
            path,
            source,
            state,
            data,
            _lock: lock,
        })
    }

    /// Record one invocation and return its count for the given date.
    pub fn advance(&mut self, date: &str) -> u32 {
        if self.data.date != date {
            date.clone_into(&mut self.data.date);
            self.data.count = 0;
        }
        self.data.count += 1;
        self.data.count
    }

    pub fn recent(&self) -> &[String] {
        &self.data.recent
    }

    /// Short description of the saved rotation, for diagnostics.
    pub fn summary(&self) -> String {
        if self.data.date.is_empty() {
            "no rotation yet".to_owned()
        } else {
            format!(
                "{} encounters on {}, {} recent",
                self.data.count,
                self.data.date,
                self.data.recent.len()
            )
        }
    }

    pub fn remember(&mut self, id: &str) {
        if let Some(position) = self.data.recent.iter().position(|value| value == id) {
            self.data.recent.remove(position);
        }
        self.data.recent.push(id.to_owned());
        while self.data.recent.len() > RECENT_LIMIT {
            self.data.recent.remove(0);
        }
    }

    /// Write the counter and recent list together.
    pub fn save(&mut self) -> Result<()> {
        self.state.set(&self.source, self.data.clone());
        save_state(&self.path, &self.state)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn test_path(name: &str) -> PathBuf {
        std::env::temp_dir()
            .join(format!("dicho-daily-state-{name}-{}", std::process::id()))
            .join("daily-state.json")
    }

    fn cleanup(path: &Path) {
        fs::remove_dir_all(path.parent().expect("parent")).ok();
    }

    #[test]
    fn count_resets_on_a_new_date() {
        let path = test_path("reset");
        fs::create_dir_all(path.parent().expect("parent")).expect("directory");
        let text = "{\"sources\":{\"embedded\":{\"date\":\"2026-11-29\",\"count\":3}}}\n";
        fs::write(&path, text).expect("fixture");
        let mut rotation = Rotation::from_path(path.clone(), None).expect("state should load");
        assert_eq!(rotation.advance("2026-11-29"), 4);
        assert_eq!(rotation.advance("2026-11-30"), 1);
        rotation.save().expect("save");
        cleanup(&path);
    }

    #[test]
    fn missing_recent_field_loads_and_remember_trims() {
        let path = test_path("migration");
        fs::create_dir_all(path.parent().expect("parent")).expect("directory");
        fs::write(
            &path,
            "{\"sources\":{\"embedded\":{\"date\":\"2026-11-29\",\"count\":1}}}",
        )
        .expect("fixture");
        let mut rotation = Rotation::from_path(path.clone(), None).expect("state should load");
        assert_eq!(rotation.recent(), Vec::<String>::new());
        for index in 0..12 {
            rotation.remember(&format!("entry-{index}"));
        }
        assert_eq!(rotation.recent().len(), RECENT_LIMIT);
        assert_eq!(
            rotation.recent().first().map(String::as_str),
            Some("entry-2")
        );
        rotation.save().expect("save");
        cleanup(&path);
    }

    #[test]
    fn sources_rotate_separately() {
        let path = test_path("sources");
        let dir = path.parent().expect("parent").to_path_buf();
        fs::create_dir_all(&dir).expect("directory");
        fs::write(
            &path,
            "{\"sources\":{\"embedded\":{\"date\":\"2026-12-01\",\"count\":2,\"recent\":[\"refran-001\"]}}}\n",
        )
        .expect("fixture");
        let custom = dir.join("custom.jsonl");
        fs::write(&custom, "{}\n").expect("source");

        let mut embedded = Rotation::from_path(path.clone(), None).expect("state should load");
        assert_eq!(embedded.advance("2026-12-01"), 3);
        embedded.save().expect("save");
        drop(embedded);

        let mut other =
            Rotation::from_path(path.clone(), Some(&custom)).expect("state should load");
        assert_eq!(other.advance("2026-12-01"), 1);
        other.save().expect("save");
        drop(other);

        let mut embedded = Rotation::from_path(path.clone(), None).expect("state should load");
        assert_eq!(embedded.advance("2026-12-01"), 4);
        assert_eq!(embedded.recent(), ["refran-001"]);
        embedded.save().expect("save");

        let text = fs::read_to_string(&path).expect("state");
        assert!(text.contains("\"embedded\""));
        assert!(text.contains("\"count\": 4"));
        drop(embedded);
        cleanup(&path);
    }

    #[test]
    fn an_old_shape_is_rejected() {
        let path = test_path("version");
        fs::create_dir_all(path.parent().expect("parent")).expect("directory");
        fs::write(&path, "{\"version\":1,\"date\":\"\",\"count\":0}").expect("fixture");
        assert!(Rotation::from_path(path.clone(), None).is_err());
        cleanup(&path);
    }
}
