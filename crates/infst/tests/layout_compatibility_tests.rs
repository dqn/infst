use infst::chart::{EntryLayout, SongInfo};

// Independent fixture offsets from the November 2026 memory inspection.
fn utf16_entries() -> Vec<u8> {
    let mut memory = vec![0; 0x730 * 3];
    for (i, title) in ["R3", "THE EARTH LIGHT", "青龍 Ω"].into_iter().enumerate() {
        let entry = &mut memory[i * 0x730..(i + 1) * 0x730];
        entry[0x728..0x72c].copy_from_slice(&(1001u32 + i as u32).to_le_bytes());
        entry[0x72c..0x730].copy_from_slice(&43u32.to_le_bytes());
        for (offset, text) in [(0x178, title), (0x2b8, "RAVE"), (0x338, "tiger YAMATO")] {
            let bytes: Vec<u8> = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
            entry[offset..offset + bytes.len()].copy_from_slice(&bytes);
        }
        entry[0x278..0x27a].copy_from_slice(b"R3");
        entry[0x458..0x462].copy_from_slice(&[0, 4, 5, 11, 0, 0, 4, 6, 12, 0]);
        // R3's observed BPM and per-chart notes are separate fields.
        for chart in [1, 2, 3, 6, 7, 8] {
            entry[0x470 + chart * 8..0x474 + chart * 8].copy_from_slice(&157u32.to_le_bytes());
        }
        for (chart, notes) in [
            (1, 330u32),
            (2, 368),
            (3, 454),
            (6, 384),
            (7, 392),
            (8, 475),
        ] {
            entry[0x4e8 + chart * 4..0x4ec + chart * 4].copy_from_slice(&notes.to_le_bytes());
        }
    }
    memory
}

#[test]
fn reads_utf16_metadata_through_shared_song_parser() {
    let bytes = utf16_entries();
    let layout = EntryLayout::detect(&bytes, 0x730).expect("supported UTF-16 layout");
    let song = SongInfo::parse_from_buffer_with_layout(&bytes, 2 * 0x730, &layout)
        .unwrap()
        .unwrap();
    assert_eq!(song.title.as_ref(), "青龍 Ω");
    assert_eq!(song.title_english.as_ref(), "R3");
    assert_eq!(song.genre.as_ref(), "RAVE");
    assert_eq!(song.artist.as_ref(), "tiger YAMATO");
    assert_eq!(song.levels[3], 11);
    assert_eq!(song.levels[8], 12);
}

#[test]
fn unknown_stride_does_not_fall_back_to_v3_metadata() {
    let mut memory = vec![0; 0x740 * 5000];
    for i in 0..3 {
        let entry = &mut memory[i * 0x740..(i + 1) * 0x740];
        entry[..4].copy_from_slice(&(1001u32 + i as u32).to_le_bytes());
        entry[4..8].copy_from_slice(&43u32.to_le_bytes());
        entry[0x180..0x182].copy_from_slice(b"R3");
        entry[0x363] = 11;
    }
    let reader = infst::process::MockMemoryReader::new(memory);
    assert!(infst::chart::fetch_song_database_bulk(&reader, 0x1000, 0x740).is_err());
}

#[test]
fn utf16_metadata_separates_bpm_from_chart_note_counts() {
    let bytes = utf16_entries();
    let layout = EntryLayout::detect(&bytes, 0x730).unwrap();
    let song = SongInfo::parse_from_buffer_with_layout(&bytes, 0, &layout)
        .unwrap()
        .unwrap();
    assert_eq!(song.bpm.as_ref(), "157");
    assert_eq!(song.total_notes, [0, 330, 368, 454, 0, 0, 384, 392, 475, 0]);
}
