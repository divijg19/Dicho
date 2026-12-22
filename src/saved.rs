//! Saved-entry state.

use std::collections::{BTreeMap, HashSet};
use std::fs::File;
use std::path::{Path, PathBuf};

use anyhow::Result;
use serde::{Deserialize, Serialize};

use crate::storage::{data_dir, load_state, lock_state, save_state, source_key};

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedData {
    /// Saved ids per content source key.
    sources: BTreeMap<String, Vec<String>>,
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
        let data: SavedData = load_state(&self.path)?;
        Ok(dedup(data.sources.into_values().flatten().collect()))
    }

    /// Saved ids for one source.
    pub fn load_for(&self, source: Option<&Path>) -> Result<Vec<String>> {
        let data: SavedData = load_state(&self.path)?;
        let key = source_key(source)?;
        Ok(dedup(data.sources.get(&key).cloned().unwrap_or_default()))
    }

    /// Save an id for one source, reporting whether it was new.
    pub fn add(&self, source: Option<&Path>, id: &str) -> Result<bool> {
        let _lock = self.lock()?;
        let mut data: SavedData = load_state(&self.path)?;
        let key = source_key(source)?;
        if data
            .sources
            .get(&key)
            .is_some_and(|ids| ids.iter().any(|saved| saved == id))
        {
            return Ok(false);
        }
        data.sources.entry(key).or_default().push(id.to_owned());
        save_state(&self.path, &data)?;
        Ok(true)
    }

    /// Remove an id from one source, reporting whether anything changed.
    pub fn remove(&self, source: Option<&Path>, id: &str) -> Result<bool> {
        let _lock = self.lock()?;
        let mut data: SavedData = load_state(&self.path)?;
        let key = source_key(source)?;
        let Some(ids) = data.sources.get_mut(&key) else {
            return Ok(false);
        };
        let before = ids.len();
        ids.retain(|saved| saved != id);
        let removed = before - ids.len();
        if ids.is_empty() {
            data.sources.remove(&key);
        }
        if removed == 0 {
            return Ok(false);
        }
        save_state(&self.path, &data)?;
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
