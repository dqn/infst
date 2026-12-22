//! Core offset searcher structure and basic methods

use tracing::{debug, info};

use crate::chart::EntryLayout;
use crate::error::{Error, Result};
use crate::offset::{OffsetSignatureSet, OffsetsCollection};
use crate::process::ReadMemory;

use super::constants::*;
use super::validation::{validate_basic_memory_access, validate_signature_offsets};

/// Builder for creating OffsetSearcher with optional configuration
pub struct OffsetSearcherBuilder<'a, R: ReadMemory> {
    reader: &'a R,
    initial_buffer_size: usize,
    song_list_hint: Option<u64>,
}

impl<'a, R: ReadMemory> OffsetSearcherBuilder<'a, R> {
    /// Create a new builder with the given memory reader
    pub fn new(reader: &'a R) -> Self {
        Self {
            reader,
            initial_buffer_size: INITIAL_SEARCH_SIZE,
            song_list_hint: None,
        }
    }

    /// Set the initial buffer size for searching
    pub fn with_buffer_size(mut self, size: usize) -> Self {
        self.initial_buffer_size = size;
        self
    }

    /// Set a hint for the SongList address to speed up searching
    pub fn with_song_list_hint(mut self, hint: u64) -> Self {
        self.song_list_hint = Some(hint);
        self
    }

    /// Build the OffsetSearcher
    pub fn build(self) -> OffsetSearcher<'a, R> {
        OffsetSearcher {
            reader: self.reader,
            buffer: Vec::with_capacity(self.initial_buffer_size),
            buffer_base: 0,
            song_list_hint: self.song_list_hint,
        }
    }
}

/// Core offset searcher for INFINITAS memory
pub struct OffsetSearcher<'a, R: ReadMemory> {
    pub(crate) reader: &'a R,
    pub(crate) buffer: Vec<u8>,
    pub(crate) buffer_base: u64,
    pub(crate) song_list_hint: Option<u64>,
}

impl<'a, R: ReadMemory> OffsetSearcher<'a, R> {
    /// Create a new offset searcher
    pub fn new(reader: &'a R) -> Self {
        Self {
            reader,
            buffer: Vec::new(),
            buffer_base: 0,
            song_list_hint: None,
        }
    }

    /// Create a builder for configuring the offset searcher
    pub fn builder(reader: &'a R) -> OffsetSearcherBuilder<'a, R> {
        OffsetSearcherBuilder::new(reader)
    }

    /// Get the underlying reader
    pub fn reader(&self) -> &R {
        self.reader
    }

    /// Search for all offsets using code signatures (AOB scan)
    ///
    /// This method relies on RIP-relative code references instead of data patterns,
    /// making it more resilient to data layout changes.
    pub fn search_all_with_signatures(
        &mut self,
        signatures: &OffsetSignatureSet,
    ) -> Result<OffsetsCollection> {
        let (offsets, gameplay) = self.search_tracking_offsets(signatures)?;
        gameplay?;
        Ok(offsets)
    }

    /// Search score data and, separately, gameplay state.
    ///
    /// Scores, lamps and unlocks are found from their data, which outlives most
    /// updates. Gameplay state is found from code, which any rebuild can change.
    /// A gameplay failure is returned beside usable data offsets.
    pub fn search_tracking_offsets(
        &mut self,
        signatures: &OffsetSignatureSet,
    ) -> Result<(OffsetsCollection, Result<()>)> {
        debug!("Starting signature-based offset detection...");
        let version = if signatures.version.trim().is_empty() {
            "unknown".to_string()
        } else {
            signatures.version.clone()
        };
        let mut offsets = OffsetsCollection {
            version,
            ..Default::default()
        };

        // Phase 1: SongList (anchor)
        debug!("Phase 1: Searching SongList via pattern search...");
        let base = self.reader.base_address();
        let song_list_hint = self
            .song_list_hint
            .unwrap_or(base + EXPECTED_SONG_LIST_OFFSET);
        offsets.song_list = self.search_song_list_offset(song_list_hint)?;
        debug!("  SongList: 0x{:X}", offsets.song_list);

        // Detect song entry stride. If detection fails, song_list points to a
        // text table header (e.g., "5.1.1."), not the entry table itself.
        // In that case, search for the entry table separately.
        self.resolve_song_entry_layout(&mut offsets)?;

        // Phase 6: DataMap / UnlockData (pattern search, using SongList as hint)
        debug!("Phase 6: Searching remaining offsets with patterns...");
        let base = self.reader.base_address();
        offsets.data_map = self.search_data_map_offset(base).or_else(|e| {
            debug!(
                "  DataMap search from base failed: {}, trying from SongList",
                e
            );
            self.search_data_map_offset(offsets.song_list)
        })?;
        debug!("  DataMap: 0x{:X}", offsets.data_map);

        offsets.unlock_data = self.search_unlock_data_offset(offsets.song_list)?;
        debug!("  UnlockData: 0x{:X}", offsets.unlock_data);

        let gameplay = self.search_gameplay_offsets(signatures, &mut offsets);
        Ok((offsets, gameplay))
    }

    /// Search offsets required for score export/sync operations.
    ///
    /// Unlike `search_all_with_signatures`, this method does not require
    /// gameplay-state offsets such as PlayData/CurrentSong. This allows
    /// export/sync to work even when those regions are not initialized.
    pub fn search_data_offsets(&mut self) -> Result<OffsetsCollection> {
        debug!("Starting data-offset detection for export/sync...");

        let mut offsets = OffsetsCollection {
            version: "unknown".to_string(),
            ..Default::default()
        };

        let base = self.reader.base_address();
        let song_list_hint = self
            .song_list_hint
            .unwrap_or(base + EXPECTED_SONG_LIST_OFFSET);

        offsets.song_list = self.search_song_list_offset(song_list_hint)?;
        debug!("  SongList: 0x{:X}", offsets.song_list);

        self.resolve_song_entry_layout(&mut offsets)?;

        offsets.data_map = self.search_data_map_offset(base).or_else(|e| {
            debug!(
                "  DataMap search from base failed: {}, trying from SongList",
                e
            );
            self.search_data_map_offset(offsets.song_list)
        })?;
        debug!("  DataMap: 0x{:X}", offsets.data_map);

        offsets.unlock_data = self.search_unlock_data_offset(offsets.song_list)?;
        debug!("  UnlockData: 0x{:X}", offsets.unlock_data);

        if offsets.song_list == 0 || offsets.data_map == 0 || offsets.unlock_data == 0 {
            return Err(Error::offset_search_failed(
                "Validation failed: required data offsets are zero".to_string(),
            ));
        }

        debug!("Data-offset detection completed successfully");
        Ok(offsets)
    }

    /// Search offsets required for sync operations (without unlock data).
    ///
    /// This is a lighter variant of `search_data_offsets` that skips
    /// the unlock_data search, since sync only needs song_list and data_map.
    pub fn search_sync_offsets(&mut self) -> Result<OffsetsCollection> {
        debug!("Starting sync-offset detection...");

        let mut offsets = OffsetsCollection {
            version: "unknown".to_string(),
            ..Default::default()
        };

        let base = self.reader.base_address();
        let song_list_hint = self
            .song_list_hint
            .unwrap_or(base + EXPECTED_SONG_LIST_OFFSET);

        offsets.song_list = self.search_song_list_offset(song_list_hint)?;
        debug!("  SongList: 0x{:X}", offsets.song_list);

        self.resolve_song_entry_layout(&mut offsets)?;

        offsets.data_map = self.search_data_map_offset(base).or_else(|e| {
            debug!(
                "  DataMap search from base failed: {}, trying from SongList",
                e
            );
            self.search_data_map_offset(offsets.song_list)
        })?;
        debug!("  DataMap: 0x{:X}", offsets.data_map);

        if offsets.song_list == 0 || offsets.data_map == 0 {
            return Err(Error::offset_search_failed(
                "Validation failed: required sync offsets are zero".to_string(),
            ));
        }

        debug!("Sync-offset detection completed successfully");
        Ok(offsets)
    }

    /// Search offsets required for export operations (song list + unlock data, no data_map).
    ///
    /// Scores are read from the entry table's embedded fields, so DataMap is not needed.
    pub fn search_export_offsets(&mut self) -> Result<OffsetsCollection> {
        debug!("Starting export-offset detection...");

        let mut offsets = OffsetsCollection {
            version: "unknown".to_string(),
            ..Default::default()
        };

        let base = self.reader.base_address();
        let song_list_hint = self
            .song_list_hint
            .unwrap_or(base + EXPECTED_SONG_LIST_OFFSET);

        offsets.song_list = self.search_song_list_offset(song_list_hint)?;
        debug!("  SongList: 0x{:X}", offsets.song_list);

        self.resolve_song_entry_layout(&mut offsets)?;

        offsets.unlock_data = self.search_unlock_data_offset(offsets.song_list)?;
        debug!("  UnlockData: 0x{:X}", offsets.unlock_data);

        if offsets.song_list == 0 || offsets.unlock_data == 0 {
            return Err(Error::offset_search_failed(
                "Validation failed: required export offsets are zero".to_string(),
            ));
        }

        debug!("Export-offset detection completed successfully");
        Ok(offsets)
    }

    /// Search only the song list offset (no data_map or unlock_data).
    ///
    /// This is the lightest variant, used when scores come from
    /// the entry table's embedded fields and no unlock data is needed.
    pub fn search_song_list_only(&mut self) -> Result<OffsetsCollection> {
        debug!("Starting song-list-only offset detection...");

        let mut offsets = OffsetsCollection {
            version: "unknown".to_string(),
            ..Default::default()
        };

        let base = self.reader.base_address();
        let song_list_hint = self
            .song_list_hint
            .unwrap_or(base + EXPECTED_SONG_LIST_OFFSET);

        offsets.song_list = self.search_song_list_offset(song_list_hint)?;
        debug!("  SongList: 0x{:X}", offsets.song_list);

        self.resolve_song_entry_layout(&mut offsets)?;

        if offsets.song_list == 0 {
            return Err(Error::offset_search_failed(
                "Validation failed: song_list offset is zero".to_string(),
            ));
        }

        debug!("Song-list-only offset detection completed successfully");
        Ok(offsets)
    }

    /// Validate all offsets in a collection (delegates to validation module)
    #[inline]
    pub fn validate_signature_offsets(&self, offsets: &OffsetsCollection) -> bool {
        validate_signature_offsets(self.reader, offsets) && self.validate_song_layout(offsets)
    }

    /// Validate basic memory access for file-loaded offsets (delegates to validation module)
    #[inline]
    pub fn validate_basic_memory_access(&self, offsets: &OffsetsCollection) -> bool {
        validate_basic_memory_access(self.reader, offsets) && self.validate_song_layout(offsets)
    }

    /// Validate cached offsets by re-verifying key derived positions.
    ///
    /// Memory layout can shift slightly between game sessions even with the
    /// same game version. Basic memory access checks only confirm the addresses
    /// are readable, not that they point to the correct structures. This method
    /// re-resolves all gameplay code references to detect drift.
    pub fn validate_cached_offsets(&self, offsets: &OffsetsCollection) -> bool {
        if !self.validate_basic_memory_access(offsets) {
            return false;
        }

        // Re-resolve code references so plausible values cannot preserve a stale cache.
        let mut detected = offsets.clone();
        self.search_gameplay_offsets(&crate::offset::builtin_signatures(), &mut detected)
            .is_ok()
            && detected.judge_data == offsets.judge_data
            && detected.play_settings == offsets.play_settings
            && detected.play_data == offsets.play_data
    }

    fn validate_song_layout(&self, offsets: &OffsetsCollection) -> bool {
        let Ok(layout) = offsets.effective_layout() else {
            return false;
        };
        let Ok(sample) = self
            .reader
            .read_bytes(offsets.song_db_address(), layout.entry_size * 3)
        else {
            return false;
        };
        EntryLayout::detect_supported(&sample, layout.entry_size).as_ref() == Some(&layout)
    }

    /// Resolve a supported entry table; never substitute a guessed V3 layout.
    fn resolve_song_entry_layout(&mut self, offsets: &mut OffsetsCollection) -> Result<()> {
        let mut id_addr = if self.detect_entry_stride(offsets.song_list).is_some() {
            offsets.song_list
        } else {
            self.search_song_list_by_song_id(offsets.song_list)?
        };
        let stride = self.detect_entry_stride(id_addr).ok_or_else(|| {
            Error::offset_search_failed(
                "Unknown song entry stride; run probe-entry for diagnostics",
            )
        })?;
        // The search anchors on ID 1001, but lower IDs can precede it.
        while let Some(previous) = id_addr.checked_sub(stride as u64)
            && let Ok(id) = self.reader.read_i32(previous)
            && let Ok(folder) = self.reader.read_i32(previous + 4)
            && crate::chart::GAME_SONG_ID_RANGE.contains(&id)
            && (1..=200).contains(&folder)
        {
            id_addr = previous;
        }
        let entry_addr = EntryLayout::record_start(id_addr, stride);
        let sample = self.reader.read_bytes(entry_addr, stride * 3)?;
        let layout = EntryLayout::detect_supported(&sample, stride).ok_or_else(|| {
            Error::offset_search_failed(format!(
                "Unsupported song layout (stride {stride:#x}); run probe-entry for diagnostics"
            ))
        })?;
        info!(
            "  Verified song layout: stride={:#x}, encoding={:?}",
            stride, layout.text_encoding
        );
        offsets.song_entry_table = entry_addr;
        offsets.song_entry_size = stride;
        offsets.entry_layout = Some(layout);
        Ok(())
    }

    /// Find all matches of a pattern in the current buffer
    ///
    /// Uses SIMD-optimized search via `memchr::memmem` for best performance.
    pub fn find_all_matches(&self, pattern: &[u8]) -> Vec<u64> {
        use memchr::memmem;
        memmem::find_iter(&self.buffer, pattern)
            .map(|pos| self.buffer_base + pos as u64)
            .collect()
    }

    /// Load buffer around a center address for searching
    pub fn load_buffer_around(&mut self, center: u64, distance: usize) -> Result<()> {
        let base = self.reader.base_address();
        // Don't go below base address (unmapped memory region)
        let start = center.saturating_sub(distance as u64).max(base);
        let data = self.reader.read_bytes(start, distance * 2)?;
        self.buffer_base = start;
        self.buffer = data;
        Ok(())
    }
}
