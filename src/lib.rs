//! Bevy-adjacent persistence helpers.
//!
//! This crate provides small generic building blocks for running blocking
//! key-value persistence backends on Bevy task pools. It does not register
//! systems or resources for you: consuming apps and plugins own their polling,
//! result handling, save/load triggers, and shutdown flushing.

pub mod backend;
pub mod filesystem;
pub mod ops;
pub mod store;

pub use backend::StoreBackend;
pub use filesystem::FileSystemStore;
pub use ops::PendingStoreOps;
pub use store::*;
