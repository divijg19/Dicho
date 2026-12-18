use std::fmt::Write as _;
use std::fs::{self, File, OpenOptions};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

/// Resolve the data directory from a project override, XDG, or the home directory.
pub fn data_dir() -> Result<PathBuf> {
    if let Some(dir) = std::env::var_os("DICHO_DATA_DIR")
        && !dir.is_empty()
    {
        return Ok(PathBuf::from(dir));
    }
    if let Some(dir) = std::env::var_os("XDG_DATA_HOME")
        && !dir.is_empty()
    {
        return Ok(PathBuf::from(dir).join("dicho"));
    }
    let home = std::env::var_os("HOME").context("HOME is not set")?;
    Ok(PathBuf::from(home)
        .join(".local")
        .join("share")
        .join("dicho"))
}

/// Stable key for the active content source. The embedded collection is `embedded`.
pub fn source_key(source: Option<&Path>) -> Result<String> {
    match source {
        None => Ok("embedded".to_owned()),
        Some(path) => {
            // Resolve symlinks when the source exists; a missing source still
            // gets a stable key so local bookkeeping commands keep working.
            let canonical = match path.canonicalize() {
                Ok(canonical) => canonical,
                Err(_) => std::env::current_dir()
                    .context("current directory is not available")?
                    .join(path),
            };
            // Encode every byte so non-UTF-8 paths also have distinct keys.
            let mut key = String::with_capacity(canonical.as_os_str().len() * 2);
            for byte in canonical.as_os_str().as_encoded_bytes() {
                let _ = write!(key, "{byte:02x}");
            }
            Ok(key)
        }
    }
}

/// Human-readable label for a source key, for messages and listings.
pub fn source_display(key: &str) -> String {
    if key == "embedded" || !key.is_ascii() || !key.len().is_multiple_of(2) {
        return key.to_owned();
    }
    let mut bytes = Vec::new();
    for pair in key.as_bytes().chunks(2) {
        let Ok(hex) = std::str::from_utf8(pair) else {
            return key.to_owned();
        };
        let Ok(byte) = u8::from_str_radix(hex, 16) else {
            return key.to_owned();
        };
        bytes.push(byte);
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

/// Lock a state file through a sibling lock file.
///
/// The lock file is separate from the state so atomic replacement of the
/// state keeps the lock valid.
pub fn lock_state(path: &Path) -> Result<File> {
    let lock = path.with_extension("lock");
    fs::create_dir_all(lock.parent().context("state path has no parent")?)?;
    let file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .open(&lock)
        .with_context(|| format!("cannot open {}", lock.display()))?;
    file.lock()
        .with_context(|| format!("cannot lock {}", lock.display()))?;
    Ok(file)
}

/// A versioned JSON envelope. The version stays a sibling of the stored data
/// so existing files keep their original shape.
#[derive(Deserialize)]
struct Envelope<T> {
    version: u32,
    #[serde(flatten)]
    data: T,
}

#[derive(Serialize)]
struct EnvelopeRef<'a, T: Serialize> {
    version: u32,
    #[serde(flatten)]
    data: &'a T,
}

/// Write a local state file atomically through a temporary file and rename.
pub fn write_atomic(path: &Path, text: &str) -> Result<()> {
    let parent = path
        .parent()
        .context("state path has no parent directory")?;
    fs::create_dir_all(parent)?;
    let file_name = path
        .file_name()
        .context("state path has no file name")?
        .to_string_lossy();
    let temporary = parent.join(format!(".{file_name}.{}.tmp", std::process::id()));
    fs::write(&temporary, text).with_context(|| format!("cannot write {}", temporary.display()))?;
    fs::rename(&temporary, path).with_context(|| format!("cannot replace {}", path.display()))?;
    Ok(())
}

/// Load versioned state, returning its default when the file does not exist.
pub fn load_versioned<T>(path: &Path, version: u32) -> Result<T>
where
    T: DeserializeOwned + Default,
{
    if !path.exists() {
        return Ok(T::default());
    }
    let text =
        fs::read_to_string(path).with_context(|| format!("cannot read {}", path.display()))?;
    let envelope: Envelope<T> = serde_json::from_str(&text)
        .with_context(|| format!("invalid state data in {}", path.display()))?;
    if envelope.version != version {
        bail!(
            "unsupported state version {} in {}",
            envelope.version,
            path.display()
        );
    }
    Ok(envelope.data)
}

/// Write versioned state atomically.
pub fn save_versioned<T>(path: &Path, version: u32, data: &T) -> Result<()>
where
    T: Serialize,
{
    let envelope = EnvelopeRef { version, data };
    let text = serde_json::to_string_pretty(&envelope)?;
    write_atomic(path, &format!("{text}\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_dir(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("dicho-store-test-{name}-{}", std::process::id()))
    }

    #[test]
    fn versioned_state_migrates_missing_optional_fields() {
        #[derive(Debug, Default, Deserialize)]
        struct Sample {
            #[serde(default)]
            note: String,
        }

        let dir = test_dir("migration");
        let path = dir.join("state.json");
        fs::create_dir_all(&dir).expect("directory should be created");
        fs::write(&path, "{\"version\":1}").expect("fixture should be written");
        let state: Sample = load_versioned(&path, 1).expect("state should load");
        assert_eq!(state.note, "");
        fs::remove_dir_all(&dir).ok();
    }
}
