use std::collections::HashMap;

use crate::chart::SongInfo;
use crate::error::{Error, Result};
use crate::score::ScoreMap;

/// Check that scores are listed under the songs they were played on.
///
/// A game update can move the song table without making it unreadable. Scores
/// then land on other songs, where some exceed the maximum or belong to charts
/// that do not exist. Shifting real data by one song made 9% of scores impossible.
pub fn verify_score_alignment(
    song_db: &HashMap<u32, SongInfo>,
    score_map: &ScoreMap,
) -> Result<()> {
    let (mut played, mut impossible) = (0usize, 0usize);
    for (song_id, scores) in score_map.iter() {
        let Some(song) = song_db.get(song_id) else {
            continue;
        };
        for (chart, &score) in scores.score.iter().enumerate().filter(|(_, s)| **s > 0) {
            played += 1;
            let notes = song.total_notes[chart];
            if song.levels[chart] == 0 || (notes > 0 && score > notes * 2) {
                impossible += 1;
            }
        }
    }
    if impossible > 2 && impossible * 50 > played {
        return Err(Error::InvalidOffset(format!(
            "{impossible} of {played} scores are impossible for the songs they are listed under; \
             the song table layout has probably changed"
        )));
    }
    Ok(())
}
