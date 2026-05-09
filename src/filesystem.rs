use std::marker::PhantomData;
use std::path::{Component, Path, PathBuf};

use serde::de::DeserializeOwned;
use serde::Serialize;

use crate::{PersistenceError, Store};

/// JSON filesystem-backed [`Store`] for string keys.
///
/// Values are stored as pretty JSON files under the configured root directory.
/// Keys must be simple file-name stems: empty keys, absolute paths, separators,
/// parent-directory components, and other multi-component paths are rejected.
///
/// Writes create parent directories, write a `*.json.tmp` file, then rename it
/// into place. This is useful for live app persistence, but does not by itself
/// guarantee crash or power-loss durability because it does not fsync files or
/// directories.
pub struct FileSystemStore<V> {
    root: PathBuf,
    _value: PhantomData<fn() -> V>,
}

impl<V> Clone for FileSystemStore<V> {
    fn clone(&self) -> Self {
        Self {
            root: self.root.clone(),
            _value: PhantomData,
        }
    }
}

impl<V> FileSystemStore<V> {
    /// Create a store rooted at `root`.
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self {
            root: root.into(),
            _value: PhantomData,
        }
    }

    /// Return the root directory used by this store.
    pub fn root(&self) -> &Path {
        &self.root
    }

    fn path_for(&self, key: &str) -> Result<PathBuf, PersistenceError> {
        if key.is_empty()
            || key.contains(std::path::MAIN_SEPARATOR)
            || key.contains('/')
            || key.contains('\\')
        {
            return Err(PersistenceError::Serialize(format!(
                "unsafe filesystem key: {key:?}"
            )));
        }

        let path = Path::new(key);
        if path.is_absolute()
            || path
                .components()
                .any(|component| !matches!(component, Component::Normal(_)))
        {
            return Err(PersistenceError::Serialize(format!(
                "unsafe filesystem key: {key:?}"
            )));
        }

        Ok(self.root.join(format!("{key}.json")))
    }
}

impl<V> Store<String, V> for FileSystemStore<V>
where
    V: Serialize + DeserializeOwned + Send + Sync + 'static,
{
    fn save(&self, key: &String, value: &V) -> Result<(), PersistenceError> {
        let path = self.path_for(key)?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }

        let bytes = serde_json::to_vec_pretty(value)
            .map_err(|error| PersistenceError::Serialize(error.to_string()))?;
        let tmp_path = path.with_extension("json.tmp");
        std::fs::write(&tmp_path, bytes)?;
        std::fs::rename(&tmp_path, &path)?;
        Ok(())
    }

    fn load(&self, key: &String) -> Result<Option<V>, PersistenceError> {
        let path = self.path_for(key)?;
        if !path.exists() {
            return Ok(None);
        }

        let bytes = std::fs::read(&path)?;
        serde_json::from_slice(&bytes)
            .map(Some)
            .map_err(|error| PersistenceError::Deserialize(error.to_string()))
    }
}
