use bevy::ecs::component::Component;
use bevy::tasks::futures::check_ready;
use bevy::tasks::{block_on, AsyncComputeTaskPool, Task};

use crate::store::{PersistenceError, Store};

enum StoreOp<K, V> {
    Load {
        key: K,
        result: Result<Option<V>, PersistenceError>,
    },
    Save {
        key: K,
        result: Result<(), PersistenceError>,
    },
}

/// Manages asynchronous persistence tasks for a [`Store<K, V>`](Store).
///
/// Attach this component beside a [`StoreBackend`](crate::StoreBackend) for the
/// same key/value/backend types. Consumer systems call [`poll`](Self::poll),
/// drain completed loads and errors, and call [`flush`](Self::flush) during
/// shutdown when pending writes are important.
///
/// Save and load results are recorded in completion order. Operations for the
/// same key are not ordered, deduplicated, retried, or merged; callers that need
/// stronger semantics should serialize those operations before spawning them.
///
/// [`spawn_save`](Self::spawn_save) and [`spawn_load`](Self::spawn_load) require
/// Bevy's global [`AsyncComputeTaskPool`] to be initialized by the consuming app,
/// plugin, test harness, or example setup.
#[derive(Component)]
pub struct PendingStoreOps<K: Send + Sync + 'static, V: Send + Sync + 'static> {
    tasks: Vec<Task<StoreOp<K, V>>>,
    /// Completed load results, drained by consumer systems.
    pub completed_loads: Vec<(K, Option<V>)>,
    /// Load errors, drained by consumer systems.
    pub load_errors: Vec<(K, PersistenceError)>,
    /// Save errors, drained by consumer systems.
    pub save_errors: Vec<(K, PersistenceError)>,
}

impl<K: Send + Sync + 'static, V: Send + Sync + 'static> Default for PendingStoreOps<K, V> {
    fn default() -> Self {
        Self {
            tasks: Vec::new(),
            completed_loads: Vec::new(),
            load_errors: Vec::new(),
            save_errors: Vec::new(),
        }
    }
}

impl<K, V> PendingStoreOps<K, V>
where
    K: Send + Sync + Clone + std::fmt::Debug + 'static,
    V: Send + Sync + 'static,
{
    /// Returns `true` if there are in-flight tasks.
    pub fn has_pending(&self) -> bool {
        !self.tasks.is_empty()
    }

    /// Spawn an async save task.
    ///
    /// Panics if Bevy's global [`AsyncComputeTaskPool`] has not been initialized.
    /// Apps that use Bevy's normal plugin setup get this initialization from Bevy;
    /// tests and standalone examples can call [`AsyncComputeTaskPool::get_or_init`].
    pub fn spawn_save<B: Store<K, V>>(&mut self, store: &B, key: K, value: V) {
        let pool = AsyncComputeTaskPool::get();
        let store = store.clone();
        let key_clone = key.clone();
        self.tasks.push(pool.spawn(async move {
            let result = store.save(&key_clone, &value);
            StoreOp::Save {
                key: key_clone,
                result,
            }
        }));
    }

    /// Spawn an async load task.
    ///
    /// Panics if Bevy's global [`AsyncComputeTaskPool`] has not been initialized.
    pub fn spawn_load<B: Store<K, V>>(&mut self, store: &B, key: K) {
        let pool = AsyncComputeTaskPool::get();
        let store = store.clone();
        let key_clone = key.clone();
        self.tasks.push(pool.spawn(async move {
            let result = store.load(&key_clone);
            StoreOp::Load {
                key: key_clone,
                result,
            }
        }));
    }

    /// Poll completed tasks.
    ///
    /// Load successes move into [`completed_loads`](Self::completed_loads), load
    /// errors move into [`load_errors`](Self::load_errors), and save errors move
    /// into [`save_errors`](Self::save_errors). Callers own draining these
    /// vectors after polling.
    pub fn poll(&mut self) {
        let mut i = 0;
        while i < self.tasks.len() {
            if let Some(op) = check_ready(&mut self.tasks[i]) {
                let _ = self.tasks.swap_remove(i);
                self.record(op);
            } else {
                i += 1;
            }
        }
    }

    /// Block until all in-flight tasks complete.
    ///
    /// This waits for task completion and records results/errors. It does not
    /// guarantee crash or power-loss durability; that is the backend's
    /// responsibility.
    pub fn flush(&mut self) {
        for task in self.tasks.drain(..).collect::<Vec<_>>() {
            let op = block_on(task);
            self.record(op);
        }
    }

    fn record(&mut self, op: StoreOp<K, V>) {
        match op {
            StoreOp::Load {
                key,
                result: Ok(value),
            } => {
                self.completed_loads.push((key, value));
            }
            StoreOp::Load {
                key,
                result: Err(e),
            } => {
                self.load_errors.push((key, e));
            }
            StoreOp::Save { result: Ok(()), .. } => {}
            StoreOp::Save {
                key,
                result: Err(e),
            } => {
                self.save_errors.push((key, e));
            }
        }
    }
}
