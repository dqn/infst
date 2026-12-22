use serde::{Deserialize, Serialize};

use crate::chart::EntryLayout;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OffsetsCollection {
    pub version: String,
    pub song_list: u64,
    pub data_map: u64,
    pub judge_data: u64,
    pub play_data: u64,
    pub play_settings: u64,
    pub unlock_data: u64,
    /// Last known address, for diagnostics. Updates move it, so tracking looks the
    /// chart up with [`crate::chart::find_current_chart`] each time.
    pub current_song: u64,
    /// Song entry table address (records laid out as in `entry_layout`).
    /// When non-zero, use this instead of song_list for database loading.
    /// song_list remains the anchor for relative offset detection.
    #[serde(default)]
    pub song_entry_table: u64,
    /// Auto-detected song entry size in bytes.
    /// 0 means not detected; runtime consumers must first validate the profile.
    #[serde(default)]
    pub song_entry_size: usize,
    /// Validated supported entry field layout.
    /// When `None`, runtime consumers must detect and validate the layout.
    #[serde(default)]
    pub entry_layout: Option<EntryLayout>,
}

impl OffsetsCollection {
    /// Check if all required offsets are valid
    pub fn is_valid(&self) -> bool {
        !self.version.is_empty()
            && self.song_list != 0
            && self.data_map != 0
            && self.judge_data != 0
            && self.play_data != 0
            && self.play_settings != 0
            && self.unlock_data != 0
    }

    /// Check if individual plays can be followed, not only the stored bests
    pub fn has_gameplay_offsets(&self) -> bool {
        self.has_state_detection_offsets() && self.play_data != 0
    }

    /// Check if offsets required for state detection are valid
    pub fn has_state_detection_offsets(&self) -> bool {
        self.judge_data != 0 && self.play_settings != 0
    }

    /// Get the address to use for song database loading.
    /// Prefers song_entry_table (new-format) over song_list (text table anchor).
    pub fn song_db_address(&self) -> u64 {
        if self.song_entry_table != 0 {
            self.song_entry_table
        } else {
            self.song_list
        }
    }

    /// Get the entry stride for song database iteration.
    pub fn entry_stride(&self) -> usize {
        if self.song_entry_size > 0 {
            self.song_entry_size
        } else {
            crate::chart::SongInfo::MEMORY_SIZE
        }
    }

    /// Require an explicitly detected supported layout; missing/stale profiles are errors.
    pub fn effective_layout(&self) -> crate::error::Result<EntryLayout> {
        self.entry_layout
            .as_ref()
            .filter(|layout| {
                layout.entry_size == self.song_entry_size
                    && EntryLayout::supported().contains(layout)
            })
            .cloned()
            .ok_or_else(|| {
                crate::error::Error::InvalidOffset(
                    "Missing or unsupported song layout; detect offsets again".into(),
                )
            })
    }
}
