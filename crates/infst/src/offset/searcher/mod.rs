//! Offset searcher for INFINITAS memory
//!
//! This module provides functionality to locate game data structures in memory.
//! It uses a combination of pattern matching and relative offset calculations.
//!
//! ## Architecture
//!
//! The searcher is split into several submodules:
//!
//! - [`core`]: Core `OffsetSearcher` structure and basic operations
//! - [`song_list`]: SongList detection using version string patterns
//! - [`gameplay`]: Gameplay addresses from executable code references
//! - [`data_map`]: DataMap and UnlockData detection
//! - [`buffer`]: Buffer management and pattern search helpers
//! - [`interactive`]: User-guided offset discovery workflow
//! - [`validation`]: Offset validation functions
//! - [`pattern`]: Pattern search utilities
//! - [`legacy`]: Legacy signature-based search (feature-gated)
//!
//! Gameplay structures are resolved from unique RIP-relative references in
//! executable PE sections. SongList and DataMap use validated data patterns.

mod buffer;
mod constants;
mod core;
mod data_map;
mod gameplay;
mod interactive;
#[cfg(feature = "legacy-signatures")]
pub mod legacy;
#[cfg(feature = "legacy-signatures")]
pub mod pattern;
#[cfg(feature = "legacy-signatures")]
pub mod search;
mod song_list;
mod types;
mod utils;
pub mod validation;

// Re-export core types
pub use core::{OffsetSearcher, OffsetSearcherBuilder};
pub use types::*;
pub use utils::merge_byte_representations;

// Re-export validation functions and trait
pub use validation::{
    OffsetValidation, validate_basic_memory_access, validate_new_version_text_table,
    validate_signature_offsets,
};
