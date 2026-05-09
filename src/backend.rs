use std::marker::PhantomData;

use bevy::ecs::component::Component;

use crate::store::Store;

/// Holds a persistence backend on an ECS entity.
///
/// Pair this component with [`PendingStoreOps`](crate::PendingStoreOps) for the
/// same key/value types. Consumer systems can then query the backend and pending
/// operations together, spawn save/load work, poll for completion, and drain
/// results.
#[derive(Component)]
pub struct StoreBackend<K, V, B>(pub B, PhantomData<fn(K, V)>)
where
    K: Send + Sync + 'static,
    V: Send + Sync + 'static,
    B: Store<K, V>;

impl<K, V, B> StoreBackend<K, V, B>
where
    K: Send + Sync + 'static,
    V: Send + Sync + 'static,
    B: Store<K, V>,
{
    /// Create a backend component from a concrete store handle.
    pub fn new(backend: B) -> Self {
        Self(backend, PhantomData)
    }
}
