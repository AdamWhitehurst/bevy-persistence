use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use bevy::tasks::{AsyncComputeTaskPool, TaskPoolBuilder};
use bevy_persistence::{FileSystemStore, PendingStoreOps, PersistenceError, Store};
use serde::{Deserialize, Serialize};

#[derive(Clone, Default)]
struct MemoryStore {
    values: Arc<Mutex<HashMap<String, String>>>,
}

impl Store<String, String> for MemoryStore {
    fn save(&self, key: &String, value: &String) -> Result<(), PersistenceError> {
        self.values
            .lock()
            .expect("memory store mutex poisoned")
            .insert(key.clone(), value.clone());
        Ok(())
    }

    fn load(&self, key: &String) -> Result<Option<String>, PersistenceError> {
        Ok(self
            .values
            .lock()
            .expect("memory store mutex poisoned")
            .get(key)
            .cloned())
    }
}

#[derive(Clone)]
struct FailingStore;

#[derive(Debug, Deserialize, PartialEq, Serialize)]
struct DiskRecord {
    name: String,
    level: u32,
}

impl Store<String, String> for FailingStore {
    fn save(&self, _key: &String, _value: &String) -> Result<(), PersistenceError> {
        Err(PersistenceError::Serialize("save failed".to_string()))
    }

    fn load(&self, _key: &String) -> Result<Option<String>, PersistenceError> {
        Err(PersistenceError::Deserialize("load failed".to_string()))
    }
}

fn init_task_pool() {
    AsyncComputeTaskPool::get_or_init(|| TaskPoolBuilder::new().num_threads(1).build());
}

#[test]
fn file_system_store_roundtrips_and_returns_none_for_missing_keys() {
    let temp_dir = tempfile::tempdir().expect("temp dir is created");
    let store = FileSystemStore::<DiskRecord>::new(temp_dir.path());
    let key = "slot-1".to_string();
    let value = DiskRecord {
        name: "Ada".to_string(),
        level: 7,
    };

    store.save(&key, &value).expect("save succeeds");

    assert_eq!(store.load(&key).expect("load succeeds"), Some(value));
    assert_eq!(
        store
            .load(&"missing".to_string())
            .expect("missing load succeeds"),
        None
    );
}

#[test]
fn file_system_store_rejects_path_escape_keys() {
    let temp_dir = tempfile::tempdir().expect("temp dir is created");
    let store = FileSystemStore::<DiskRecord>::new(temp_dir.path());
    let value = DiskRecord {
        name: "Ada".to_string(),
        level: 7,
    };

    let error = store
        .save(&"../outside".to_string(), &value)
        .expect_err("path escape key is rejected");

    assert!(matches!(error, PersistenceError::Serialize(_)));
}

#[test]
fn persistence_error_formats_display_messages() {
    assert_eq!(
        PersistenceError::Serialize("bad value".to_string()).to_string(),
        "Serialize error: bad value"
    );
    assert_eq!(
        PersistenceError::Deserialize("bad file".to_string()).to_string(),
        "Deserialize error: bad file"
    );
    assert_eq!(
        PersistenceError::VersionMismatch {
            expected: 1,
            actual: 2
        }
        .to_string(),
        "Version mismatch: expected 1, got 2"
    );
    let io_error = PersistenceError::from(std::io::Error::new(std::io::ErrorKind::Other, "disk"));
    assert!(io_error.to_string().contains("IO error: disk"));
}

#[test]
fn flush_records_completed_loads() {
    init_task_pool();
    let store = MemoryStore::default();
    store
        .save(&"slot".to_string(), &"value".to_string())
        .expect("memory store save succeeds");

    let mut ops = PendingStoreOps::<String, String>::default();
    ops.spawn_load(&store, "slot".to_string());
    assert!(ops.has_pending());

    ops.flush();

    assert!(!ops.has_pending());
    assert_eq!(
        ops.completed_loads,
        vec![("slot".to_string(), Some("value".to_string()))]
    );
    assert!(ops.load_errors.is_empty());
    assert!(ops.save_errors.is_empty());
}

#[test]
fn flush_records_load_errors() {
    init_task_pool();
    let mut ops = PendingStoreOps::<String, String>::default();

    ops.spawn_load(&FailingStore, "slot".to_string());
    ops.flush();

    assert!(ops.completed_loads.is_empty());
    assert_eq!(ops.load_errors.len(), 1);
    assert_eq!(ops.load_errors[0].0, "slot");
    assert!(matches!(
        ops.load_errors[0].1,
        PersistenceError::Deserialize(_)
    ));
}

#[test]
fn flush_records_save_errors() {
    init_task_pool();
    let mut ops = PendingStoreOps::<String, String>::default();

    ops.spawn_save(&FailingStore, "slot".to_string(), "value".to_string());
    ops.flush();

    assert!(ops.completed_loads.is_empty());
    assert!(ops.load_errors.is_empty());
    assert_eq!(ops.save_errors.len(), 1);
    assert_eq!(ops.save_errors[0].0, "slot");
    assert!(matches!(
        ops.save_errors[0].1,
        PersistenceError::Serialize(_)
    ));
}

#[test]
fn multiple_queued_loads_are_all_recorded() {
    init_task_pool();
    let store = MemoryStore::default();
    store
        .save(&"a".to_string(), &"one".to_string())
        .expect("memory store save succeeds");
    store
        .save(&"b".to_string(), &"two".to_string())
        .expect("memory store save succeeds");

    let mut ops = PendingStoreOps::<String, String>::default();
    ops.spawn_load(&store, "a".to_string());
    ops.spawn_load(&store, "b".to_string());
    ops.flush();

    ops.completed_loads
        .sort_by(|left, right| left.0.cmp(&right.0));
    assert_eq!(
        ops.completed_loads,
        vec![
            ("a".to_string(), Some("one".to_string())),
            ("b".to_string(), Some("two".to_string()))
        ]
    );
}
