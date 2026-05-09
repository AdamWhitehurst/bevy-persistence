/// Persistence error types returned by [`Store`] implementations.
#[derive(Debug)]
pub enum PersistenceError {
    /// Underlying filesystem or IO failure.
    Io(std::io::Error),
    /// Value serialization failed.
    Serialize(String),
    /// Value deserialization failed.
    Deserialize(String),
    /// Stored data uses a different version than the backend expects.
    VersionMismatch { expected: u32, actual: u32 },
}

impl std::fmt::Display for PersistenceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(e) => write!(f, "IO error: {e}"),
            Self::Serialize(e) => write!(f, "Serialize error: {e}"),
            Self::Deserialize(e) => write!(f, "Deserialize error: {e}"),
            Self::VersionMismatch { expected, actual } => {
                write!(f, "Version mismatch: expected {expected}, got {actual}")
            }
        }
    }
}

impl std::error::Error for PersistenceError {}

impl From<std::io::Error> for PersistenceError {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e)
    }
}

/// Synchronous key-value persistence backend.
///
/// Implement this trait for concrete storage backends such as filesystem,
/// database, browser storage, or in-memory test stores. These methods may block;
/// [`PendingStoreOps`](crate::PendingStoreOps) runs them on Bevy's async compute
/// task pool so caller systems can poll for completion later.
///
/// `Clone` is required because store handles are cloned into spawned task
/// closures. Backends should keep any expensive shared state behind cloneable
/// handles such as `Arc` when needed.
pub trait Store<K, V>: Send + Sync + Clone + 'static {
    /// Save `value` under `key`.
    fn save(&self, key: &K, value: &V) -> Result<(), PersistenceError>;

    /// Load the value for `key`.
    ///
    /// Return `Ok(None)` when the key is absent. Reserve errors for failed IO,
    /// invalid serialized data, version mismatches, or backend-specific failures.
    fn load(&self, key: &K) -> Result<Option<V>, PersistenceError>;
}
