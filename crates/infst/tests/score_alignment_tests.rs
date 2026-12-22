//! A song's score-map ID is stored after its metadata, where the next record
//! begins. Reading the ID in front of the title shifts every score by one song.
use infst::chart::fetch_song_database_from_memory_scan;
use infst::process::MockMemoryReader;
use infst::{OffsetSearcher, chart::read_text_table};

const BASE: u64 = 0x140000000;
const STRIDE: usize = 0x730;
const FIRST_ID: usize = 0x2000;

/// Observed order: 5.1.1. (1000), GRADIUSIC CYBER (1001), R3 (1003), ...
fn game_memory() -> MockMemoryReader {
    let mut memory = vec![0; 12 * 1024 * 1024];
    let mut put = |at: usize, bytes: &[u8]| memory[at..at + bytes.len()].copy_from_slice(bytes);
    for i in 0..1100 {
        let id_at = FIRST_ID + i * STRIDE;
        let record = id_at - STRIDE;
        let (title, id) = match i {
            0 => ("5.1.1.".to_string(), 1000),
            1 => ("GRADIUSIC CYBER".to_string(), 1001),
            2 => ("R3".to_string(), 1003),
            _ => (format!("SONG {i}"), 1003 + i as u32),
        };
        let localized: Vec<u8> = title.encode_utf16().flat_map(u16::to_le_bytes).collect();
        put(record + 0x180, &localized);
        put(record + 0x280, if i == 0 { b"5.1.1." } else { b"SONG  " });
        put(record + 0x463, &[11]);
        put(record + 0x4fc, &(500 + i as u32).to_le_bytes());
        put(id_at, &id.to_le_bytes());
        put(id_at + 4, &43u32.to_le_bytes());
    }
    MockMemoryReader::with_base(memory, BASE)
}

#[test]
fn export_and_tracking_ids_agree_with_sync() {
    let reader = game_memory();
    let anchor = BASE + (FIRST_ID - STRIDE + 0x280) as u64;
    let offsets = OffsetSearcher::builder(&reader)
        .with_song_list_hint(anchor)
        .build()
        .search_song_list_only()
        .unwrap();
    let layout = offsets.effective_layout().unwrap();
    let address = offsets.song_db_address();
    let bulk =
        infst::chart::fetch_song_database_bulk_with_layout(&reader, address, STRIDE, Some(&layout))
            .unwrap();
    let scan =
        fetch_song_database_from_memory_scan(&reader, address, STRIDE * 2000, STRIDE, &layout);
    for (name, db) in [("bulk", &bulk), ("scan", &scan)] {
        assert_eq!(db.len(), 1100, "{name}");
        assert_eq!(db[&1000].title.as_ref(), "5.1.1.", "{name}");
        assert_eq!(db[&1001].title.as_ref(), "GRADIUSIC CYBER", "{name}");
        assert_eq!(db[&1003].title.as_ref(), "R3", "{name}");
        assert_eq!(db[&1003].total_notes[3], 502, "{name}");
    }
    for entry in read_text_table(&reader, offsets.song_list).unwrap() {
        assert_eq!(bulk[&entry.game_id].title.as_ref(), entry.title);
        assert_eq!(bulk[&entry.game_id].levels, entry.levels);
    }
}
