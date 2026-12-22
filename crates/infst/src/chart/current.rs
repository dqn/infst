use std::collections::HashMap;

use super::{Difficulty, GAME_SONG_ID_RANGE, SongInfo};
use crate::process::{ByteBuffer, ReadMemory};

/// Bytes from JudgeData that can hold the current chart.
const SEARCH_SIZE: usize = 0x800;
/// Distance from JudgeData in every version whose song table lacks note counts.
const LEGACY_DISTANCE: usize = 0x1E4;
const NOTES_OFFSET: usize = 0x10;

/// The chart being played, or played last.
#[derive(Debug, Clone, PartialEq)]
pub struct CurrentChart {
    pub address: u64,
    pub song_id: u32,
    pub difficulty: Difficulty,
    pub total_notes: u32,
}

/// Find the current chart in the data that follows JudgeData.
///
/// Updates move it: it was at `+0x1E4` until 2026111100 and is at `+0x224` in
/// 2026121600. It is recognized by its content instead: a song ID and difficulty
/// followed by the note count that the song table lists for that chart.
/// Returns `None` before the first play, or when two charts match.
pub fn find_current_chart<R: ReadMemory + ?Sized>(
    reader: &R,
    judge_data: u64,
    song_db: &HashMap<u32, SongInfo>,
) -> Option<CurrentChart> {
    let bytes = reader.read_bytes(judge_data, SEARCH_SIZE).ok()?;
    let buffer = ByteBuffer::new(&bytes);
    let mut found: Option<CurrentChart> = None;
    for offset in (0..=SEARCH_SIZE - NOTES_OFFSET - 4).step_by(4) {
        let song_id = buffer.read_i32_at(offset).ok()?;
        if !GAME_SONG_ID_RANGE.contains(&song_id) {
            continue;
        }
        let Some(song) = song_db.get(&(song_id as u32)) else {
            continue;
        };
        let index = buffer.read_i32_at(offset + 4).ok()?;
        let Some(difficulty) = u8::try_from(index).ok().and_then(Difficulty::from_u8) else {
            continue;
        };
        let notes = buffer.read_i32_at(offset + NOTES_OFFSET).ok()?;
        if !(1..=10000).contains(&notes) {
            continue;
        }
        let listed = song.total_notes[difficulty as usize];
        if listed != notes as u32 && (listed != 0 || offset != LEGACY_DISTANCE) {
            continue;
        }
        let chart = CurrentChart {
            address: judge_data + offset as u64,
            song_id: song_id as u32,
            difficulty,
            total_notes: notes as u32,
        };
        match &found {
            Some(first) if (first.song_id, first.difficulty) != (chart.song_id, difficulty) => {
                return None;
            }
            Some(_) => {}
            None => found = Some(chart),
        }
    }
    found
}
