use bevy::tasks::{AsyncComputeTaskPool, TaskPoolBuilder};
use bevy_persistence::{FileSystemStore, PendingStoreOps, Store};
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize, PartialEq, Serialize)]
struct ExampleDataToSave {
    name: String,
    level: u32,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    AsyncComputeTaskPool::get_or_init(|| TaskPoolBuilder::new().num_threads(1).build());

    let temp_dir = tempfile::tempdir()?;
    let store = FileSystemStore::<ExampleDataToSave>::new(temp_dir.path());
    let key = "player-slot-1".to_string();
    let value = ExampleDataToSave {
        name: "Ada".to_string(),
        level: 7,
    };

    store.save(&key, &value)?;
    assert_eq!(store.load(&key)?, Some(value));
    assert_eq!(store.load(&"missing-slot".to_string())?, None);

    let mut ops = PendingStoreOps::<String, ExampleDataToSave>::default();
    ops.spawn_load(&store, key.clone());
    ops.flush();

    assert_eq!(ops.completed_loads.len(), 1);
    assert_eq!(ops.completed_loads.remove(0).0, key);
    assert!(ops.load_errors.is_empty());
    assert!(ops.save_errors.is_empty());

    println!("FileSystemStore example saved and loaded a value successfully.");
    Ok(())
}
