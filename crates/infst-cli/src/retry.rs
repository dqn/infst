//! Retry utilities for data loading.

use std::collections::HashMap;

use anyhow::{Result, bail};
use infst::config::database;
use infst::{
    MemoryReader, OffsetSearcher, OffsetsCollection, SongInfo, builtin_signatures,
    chart::{EntryLayout, fetch_song_database_bulk_with_layout},
};
use tracing::{debug, warn};

use crate::shutdown::ShutdownSignal;
use crate::validation::{ValidationResult, validate_song_database};

/// Load song database with retry logic.
///
/// Waits for the game to fully populate the song database before returning.
/// Returns `Ok(None)` if shutdown was signaled.
pub fn load_song_database_with_retry(
    reader: &MemoryReader,
    song_list: u64,
    entry_stride: usize,
    layout: Option<&EntryLayout>,
    shutdown: &ShutdownSignal,
) -> Result<Option<HashMap<u32, SongInfo>>> {
    let mut attempts = 0u32;
    let mut last_error: Option<String> = None;
    loop {
        // Check for shutdown signal
        if shutdown.is_shutdown() {
            return Ok(None);
        }

        if attempts >= database::MAX_LOAD_ATTEMPTS {
            bail!(
                "Failed to load song database after {} attempts: {}",
                database::MAX_LOAD_ATTEMPTS,
                last_error.unwrap_or_else(|| "unknown error".to_string())
            );
        }
        attempts += 1;

        // Wait for data initialization on retry only (interruptible)
        if attempts > 1 && shutdown.wait(database::EXTRA_DELAY) {
            return Ok(None);
        }

        match fetch_song_database_bulk_with_layout(reader, song_list, entry_stride, layout) {
            Ok(db) => match validate_song_database(&db) {
                ValidationResult::Valid => return Ok(Some(db)),
                ValidationResult::TooFewSongs(count) => {
                    last_error = Some(format!("song list too small ({})", count));
                    warn!(
                        "Song list not fully populated ({} songs), retrying in {}s (attempt {}/{})",
                        count,
                        database::RETRY_DELAY.as_secs(),
                        attempts,
                        database::MAX_LOAD_ATTEMPTS
                    );
                }
                ValidationResult::NotecountTooSmall(notes) => {
                    last_error = Some(format!("notecount too small ({})", notes));
                    warn!(
                        "Song data not fully loaded (reference song notecount: {}), retrying in {}s (attempt {}/{})",
                        notes,
                        database::RETRY_DELAY.as_secs(),
                        attempts,
                        database::MAX_LOAD_ATTEMPTS
                    );
                }
                ValidationResult::ReferenceSongMissing => {
                    last_error = Some("reference song missing".to_string());
                    warn!(
                        "Reference song not yet loaded, retrying in {}s (attempt {}/{})",
                        database::RETRY_DELAY.as_secs(),
                        attempts,
                        database::MAX_LOAD_ATTEMPTS
                    );
                }
            },
            Err(e) => {
                last_error = Some(e.to_string());
                debug!(
                    "Error loading song database: {}. Retrying in {}s (attempt {}/{})",
                    e,
                    database::RETRY_DELAY.as_secs(),
                    attempts,
                    database::MAX_LOAD_ATTEMPTS
                );
            }
        }

        // Wait before retry (interruptible)
        if shutdown.wait(database::RETRY_DELAY) {
            return Ok(None);
        }
    }
}

/// Search for offsets with retry logic.
///
/// Returns `Ok(None)` if shutdown was signaled.
pub fn search_offsets_with_retry(
    reader: &MemoryReader,
    game_version: Option<&String>,
    shutdown: &ShutdownSignal,
) -> Result<Option<OffsetsCollection>> {
    let signatures = builtin_signatures();
    let mut attempts = 0u32;
    let mut last_error: Option<String> = None;

    loop {
        // Check for shutdown signal
        if shutdown.is_shutdown() {
            return Ok(None);
        }

        if attempts >= database::MAX_SEARCH_ATTEMPTS {
            bail!(
                "Failed to detect offsets after {} attempts ({}s): {}. \
                 Ensure INFINITAS is running and fully loaded past the title screen.",
                database::MAX_SEARCH_ATTEMPTS,
                database::MAX_SEARCH_ATTEMPTS as u64 * database::RETRY_DELAY.as_secs(),
                last_error.unwrap_or_else(|| "unknown error".to_string())
            );
        }
        attempts += 1;

        let mut searcher = OffsetSearcher::new(reader);

        match searcher.search_tracking_offsets(&signatures) {
            Ok((mut offsets, Err(e))) => {
                // Code does not change while the game runs, so retrying cannot help.
                warn!("Gameplay state not found: {e}");
                if let Some(version) = game_version {
                    offsets.version = version.clone();
                }
                return Ok(Some(offsets));
            }
            Ok((mut offsets, Ok(()))) => {
                if let Some(version) = game_version {
                    offsets.version = version.clone();
                }

                // search_tracking_offsets validates song metadata and resolves
                // unique gameplay code references
                // so we only need to check that all offsets are non-zero
                if offsets.is_valid() {
                    return Ok(Some(offsets));
                }

                last_error = Some("offset detection incomplete".to_string());
                warn!(
                    "Offset detection incomplete, retrying in {}s (attempt {}/{})",
                    database::RETRY_DELAY.as_secs(),
                    attempts,
                    database::MAX_SEARCH_ATTEMPTS
                );
            }
            Err(e) => {
                last_error = Some(e.to_string());
                warn!(
                    "Offset detection failed ({}), retrying in {}s (attempt {}/{})",
                    e,
                    database::RETRY_DELAY.as_secs(),
                    attempts,
                    database::MAX_SEARCH_ATTEMPTS
                );
            }
        }

        // Wait before retry (interruptible)
        if shutdown.wait(database::RETRY_DELAY) {
            return Ok(None);
        }
    }
}
