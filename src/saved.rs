//! Saved-entry state.

use std::collections::HashSet;
use std::fs::File;
use std::path::PathBuf;

use anyhow::Result;
use serde::{Deserialize, Serialize};

use crate::storage::{data_dir, load_versioned, lock_state, save_versioned};

const STATE_VERSION: u32 = 1;

#[derive(Debug, Default, Serialize, Deserialize)]
struct SavedData {
    ids: Vec<String>,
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

    pub fn load(&self) -> Result<Vec<String>> {
        let data: SavedData = load_versioned(&self.path, STATE_VERSION)?;
        let mut seen = HashSet::new();
        Ok(data
            .ids
            .into_iter()
            .filter(|id| seen.insert(id.clone()))
            .collect())
    }

    pub fn save(&self, ids: &[String]) -> Result<()> {
        save_versioned(&self.path, STATE_VERSION, &SavedData { ids: ids.to_vec() })
    }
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
        let ids = vec!["refran-001".to_owned(), "refran-040".to_owned()];
        store.save(&ids).expect("save should succeed");
        assert_eq!(store.load().expect("load should succeed"), ids);
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn missing_file_loads_as_empty() {
        let store = Store::new(test_dir("missing").join("missing.json"));
        assert!(store.load().expect("load should succeed").is_empty());
    }

    #[test]
    fn load_deduplicates_ids() {
        let dir = test_dir("dedupe");
        let store = Store::new(dir.join("saved.json"));
        let ids = vec!["refran-001".to_owned(), "refran-001".to_owned()];
        store.save(&ids).expect("save should succeed");
        assert_eq!(store.load().expect("load should succeed").len(), 1);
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
