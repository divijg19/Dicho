//! Saved-entry state.

use std::collections::{BTreeMap, HashSet};
use std::fs::File;
use std::path::{Path, PathBuf};

use anyhow::Result;
use serde::{Deserialize, Serialize};

use crate::storage::{data_dir, load_versioned, lock_state, save_versioned, source_key};

const STATE_VERSION: u32 = 1;

#[derive(Debug, Default, Serialize, Deserialize)]
struct SavedData {
    /// Ids saved before entries were tied to a content source.
    #[serde(default)]
    ids: Vec<String>,
    /// Saved ids per content source key.
    #[serde(default)]
    sources: BTreeMap<String, Vec<String>>,
}

impl SavedData {
    fn ids_for(&self, key: &str) -> Vec<String> {
        self.ids
            .iter()
            .chain(self.sources.get(key).into_iter().flatten())
            .cloned()
            .collect()
    }
}

pub struct Store {
    path: PathBuf,
}

impl Store {
    /// Resolve the path of the saved entries file.
    pub fn default_path() -> Result<PathBuf> {
        Ok(data_dir()?.join("saved.json"))
    }

    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    /// Hold the state lock across a read-modify-write.
    pub fn lock(&self) -> Result<File> {
        lock_state(&self.path)
    }

    /// Every saved id, whatever its source.
    pub fn load(&self) -> Result<Vec<String>> {
        let data: SavedData = load_versioned(&self.path, STATE_VERSION)?;
        let ids: Vec<String> = data
            .ids
            .iter()
            .chain(data.sources.values().flatten())
            .cloned()
            .collect();
        Ok(dedup(ids))
    }

    /// Saved ids for one source, plus unqualified legacy ids.
    pub fn load_for(&self, source: Option<&Path>) -> Result<Vec<String>> {
        let data: SavedData = load_versioned(&self.path, STATE_VERSION)?;
        Ok(dedup(data.ids_for(&source_key(source)?)))
    }

    /// Save an id for one source, reporting whether it was new.
    pub fn add(&self, source: Option<&Path>, id: &str) -> Result<bool> {
        let _lock = self.lock()?;
        let mut data: SavedData = load_versioned(&self.path, STATE_VERSION)?;
        let key = source_key(source)?;
        if data.ids_for(&key).iter().any(|saved| saved == id) {
            return Ok(false);
        }
        data.sources.entry(key).or_default().push(id.to_owned());
        save_versioned(&self.path, STATE_VERSION, &data)?;
        Ok(true)
    }

    /// Remove an id from one source and the legacy list, reporting whether anything changed.
    pub fn remove(&self, source: Option<&Path>, id: &str) -> Result<bool> {
        let _lock = self.lock()?;
        let mut data: SavedData = load_versioned(&self.path, STATE_VERSION)?;
        let before = data.ids.len() + data.sources.values().flatten().count();
        data.ids.retain(|saved| saved != id);
        let key = source_key(source)?;
        if let Some(ids) = data.sources.get_mut(&key) {
            ids.retain(|saved| saved != id);
            if ids.is_empty() {
                data.sources.remove(&key);
            }
        }
        let after = data.ids.len() + data.sources.values().flatten().count();
        if before == after {
            return Ok(false);
        }
        save_versioned(&self.path, STATE_VERSION, &data)?;
        Ok(true)
    }
}

fn dedup(ids: Vec<String>) -> Vec<String> {
    let mut seen = HashSet::new();
    ids.into_iter()
        .filter(|id| seen.insert(id.clone()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn test_dir(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("dicho-saved-test-{name}-{}", std::process::id()))
    }

    #[test]
    fn save_and_load_round_trip() {
        let dir = test_dir("round-trip");
        let store = Store::new(dir.join("saved.json"));
        assert!(store.add(None, "refran-001").expect("save should succeed"));
        assert!(store.add(None, "refran-040").expect("save should succeed"));
        assert!(
            !store
                .add(None, "refran-001")
                .expect("repeat should be a no-op")
        );
        assert_eq!(
            store.load().expect("load should succeed"),
            ["refran-001", "refran-040"]
        );
        assert!(
            store
                .remove(None, "refran-001")
                .expect("remove should succeed")
        );
        assert!(
            !store
                .remove(None, "refran-001")
                .expect("repeat should be a no-op")
        );
        assert_eq!(store.load().expect("load should succeed"), ["refran-040"]);
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn entries_are_saved_per_source() {
        let dir = test_dir("source");
        let store = Store::new(dir.join("saved.json"));
        let first = dir.join("first.jsonl");
        let second = dir.join("second.jsonl");
        fs::create_dir_all(&dir).ok();
        fs::write(&first, "").ok();
        fs::write(&second, "").ok();
        store.add(Some(&first), "shared").expect("save first");
        store.add(Some(&second), "shared").expect("save second");
        assert_eq!(store.load_for(Some(&first)).unwrap(), ["shared"]);
        store.remove(Some(&first), "shared").expect("remove first");
        assert_eq!(store.load_for(Some(&first)).unwrap(), Vec::<String>::new());
        assert_eq!(store.load_for(Some(&second)).unwrap(), ["shared"]);
        // Legacy unqualified ids stay visible for every source.
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn missing_file_loads_as_empty() {
        let store = Store::new(test_dir("missing").join("missing.json"));
        assert_eq!(
            store.load().expect("load should succeed"),
            Vec::<String>::new()
        );
    }

    #[test]
    fn legacy_ids_are_kept_and_shared() {
        let dir = test_dir("legacy");
        fs::create_dir_all(&dir).ok();
        let path = dir.join("saved.json");
        fs::write(&path, "{\"version\":1,\"ids\":[\"refran-001\"]}").ok();
        let store = Store::new(path);
        let source = dir.join("collection.jsonl");
        fs::write(&source, "").ok();
        assert_eq!(store.load_for(Some(&source)).unwrap(), ["refran-001"]);
        assert!(store.add(Some(&source), "refran-002").unwrap());
        assert_eq!(store.load().unwrap(), ["refran-001", "refran-002"]);
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn lock_is_exclusive() {
        let dir = test_dir("lock");
        let store = Store::new(dir.join("saved.json"));
        let held = store.lock().expect("lock should succeed");
        let second = File::options()
            .read(true)
            .write(true)
            .open(dir.join("saved.lock"))
            .expect("lock file should exist");
        assert!(second.try_lock().is_err());
        drop(held);
        assert!(second.try_lock().is_ok());
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn load_rejects_unknown_version() {
        let dir = test_dir("version");
        let path = dir.join("saved.json");
        fs::create_dir_all(&dir).expect("directory should be created");
        fs::write(&path, "{\"version\":9,\"ids\":[]}").expect("fixture should be written");
        let store = Store::new(path);
        assert!(store.load().is_err());
        fs::remove_dir_all(&dir).ok();
    }
}
