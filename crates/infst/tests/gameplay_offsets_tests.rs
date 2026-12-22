//! Minimal instruction/data excerpts from 2026111100, checked against the result UI.
use infst::chart::{SongInfo, find_current_chart};
use infst::offset::OffsetSearcher;
use infst::offset::{OffsetsCollection, builtin_signatures};
use infst::process::{MockMemoryReader, ReadMemory};
use std::collections::HashMap;

struct Snapshot(Vec<MockMemoryReader>);
impl ReadMemory for Snapshot {
    fn base_address(&self) -> u64 {
        0x140000000
    }
    fn read_bytes(&self, address: u64, size: usize) -> infst::Result<Vec<u8>> {
        self.0
            .iter()
            .find_map(|r| r.read_bytes(address, size).ok())
            .ok_or_else(|| infst::Error::offset_search_failed("outside snapshot"))
    }
}

fn put(data: &mut [u8], offset: usize, value: u32) {
    data[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}

fn snapshot() -> Snapshot {
    let mut code = vec![0; 0x2000];
    code[..2].copy_from_slice(b"MZ");
    put(&mut code, 0x3c, 0x80);
    code[0x80..0x84].copy_from_slice(b"PE\0\0");
    code[0x86] = 1; // NumberOfSections
    code[0x94] = 0xf0; // SizeOfOptionalHeader
    code[0x98..0x9a].copy_from_slice(&0x20bu16.to_le_bytes());
    put(&mut code, 0xd0, 0x4763000); // SizeOfImage
    code[0x188..0x18d].copy_from_slice(b".text");
    put(&mut code, 0x190, 0x1000); // VirtualSize
    put(&mut code, 0x194, 0x1000); // VirtualAddress
    put(&mut code, 0x1ac, 0x60000020); // executable, readable code
    // Relocate only RIP displacements; preserve the observed instruction bytes.
    for (rva, hex, instruction, displacement, length, target) in [
        (
            0x1000,
            "33 c0 48 8d 0d 17 42 4c 00 66 89 05 30 ae 87 02 48 89 05 2d ae 87 02 48 89 05 2e ae 87 02",
            23,
            26,
            7,
            0x14288818cu64,
        ),
        (
            0x1100,
            "89 2d e8 7a 48 02 eb 0c 48 8d 0d cf 7a 48 02 e8 2a f1 00 00 e8 d5 fc ff ff 85 c0 74 43 48 8d 0d ba 7a 48 02 eb",
            0,
            2,
            6,
            0x1425db150,
        ),
        (
            0x1200,
            "44 89 25 88 bc 3f 02 8b 00 89 05",
            0,
            3,
            7,
            0x1425db404,
        ),
        // Independent readers of the same structures.
        (
            0x1380,
            "44 8b 05 00 00 00 00 44 03 05 00 00 00 00 eb 0c 48 8d 04 9b 44 8b 84 81",
            0,
            3,
            7,
            0x1428881a0,
        ),
        (
            0x13c0,
            "89 1d 00 00 00 00 bb ff ff ff ff 8b 00 89 05 00 00 00 00 48 8b 45",
            0,
            2,
            6,
            0x1425db40c,
        ),
    ] {
        let bytes: Vec<u8> = hex
            .split_whitespace()
            .map(|s| u8::from_str_radix(s, 16).unwrap())
            .collect();
        code[rva..rva + bytes.len()].copy_from_slice(&bytes);
        let delta = (target as i64 - (0x140000000 + rva + instruction + length) as i64) as i32;
        code[rva + displacement..rva + displacement + 4].copy_from_slice(&delta.to_le_bytes());
    }
    let mut judge = vec![0; 0x400];
    for (i, v) in [
        766, 368, 141, 4, 18, 0, 0, 0, 0, 0, 11, 0, 349, 0, 160, 0, 0, 0,
    ]
    .iter()
    .enumerate()
    {
        put(&mut judge, i * 4, *v);
    }
    for (i, v) in [27108, 3, 1, 0, 1286].iter().enumerate() {
        put(&mut judge, 0x1e4 + i * 4, *v);
    }
    let mut settings = vec![0; 0x400];
    for (i, v) in [1, 3, 0, 0, 5].iter().enumerate() {
        put(&mut settings, 0x20 + i * 4, *v);
    }
    for (i, v) in [27108, 3, 1900, 22, 766, 368, 5, 3].iter().enumerate() {
        put(&mut settings, 0x2d0 + i * 4, *v);
    }
    Snapshot(vec![
        MockMemoryReader::with_base(code, 0x140000000),
        MockMemoryReader::with_base(judge, 0x14288818c),
        MockMemoryReader::with_base(settings, 0x1425db134),
    ])
}

#[test]
fn detects_result_fields_without_mistaking_note_count_for_song_id() {
    let reader = snapshot();
    let mut offsets = OffsetsCollection {
        song_list: 0x1431d6a10,
        ..Default::default()
    };
    OffsetSearcher::new(&reader)
        .search_gameplay_offsets(&builtin_signatures(), &mut offsets)
        .unwrap();
    assert_eq!(offsets.judge_data, 0x14288818c);
    assert_eq!(offsets.play_settings, 0x1425db154);
    assert_eq!(offsets.play_data, 0x1425db404);
    assert_eq!(reader.read_i32(offsets.play_settings).unwrap(), 1); // RANDOM
    let judges: Vec<_> = (0..5)
        .map(|i| reader.read_u32(offsets.judge_data + i * 4).unwrap())
        .collect();
    assert_eq!(judges, [766, 368, 141, 4, 18]);
    assert_eq!(judges[0] * 2 + judges[1], 1900);
    assert_eq!(judges[3] + judges[4], 22);
    assert_eq!(reader.read_u32(offsets.judge_data + 0x28).unwrap(), 11);
    assert_eq!(reader.read_u32(offsets.judge_data + 0x30).unwrap(), 349);
    assert_eq!(reader.read_u32(offsets.judge_data + 0x38).unwrap(), 160);
}

#[test]
fn rejects_missing_code_references_instead_of_guessing_from_scores() {
    let mut reader = snapshot();
    let mut code = reader.0[0].read_bytes(0x140000000, 0x2000).unwrap();
    code[0x1000] = 0;
    code[0x1380] = 0;
    reader.0[0] = MockMemoryReader::with_base(code, 0x140000000);
    let mut offsets = OffsetsCollection {
        song_list: 0x1431d6a10,
        judge_data: 123,
        ..Default::default()
    };
    assert!(
        OffsetSearcher::new(&reader)
            .search_gameplay_offsets(&builtin_signatures(), &mut offsets)
            .is_err()
    );
    assert_eq!(offsets.judge_data, 123); // No partially published addresses.
}

#[test]
fn rejects_ambiguous_code_references() {
    let mut reader = snapshot();
    let mut code = reader.0[0].read_bytes(0x140000000, 0x2000).unwrap();
    code.copy_within(0x1000..0x101e, 0x1400);
    // A second instruction points at a distinct, readable judge-like address.
    let disp = (0x14288819cu64 - (0x140001400 + 23 + 7)) as u32;
    put(&mut code, 0x1400 + 26, disp);
    reader.0[0] = MockMemoryReader::with_base(code, 0x140000000);
    let mut offsets = OffsetsCollection::default();
    assert!(
        OffsetSearcher::new(&reader)
            .search_gameplay_offsets(&builtin_signatures(), &mut offsets)
            .is_err()
    );
}

#[test]
fn detects_addresses_before_any_song_has_been_played() {
    let mut reader = snapshot();
    reader.0[1] = MockMemoryReader::with_base(vec![0; 0x400], 0x14288818c);
    reader.0[2] = MockMemoryReader::with_base(vec![0; 0x400], 0x1425db134);
    let mut offsets = OffsetsCollection::default();
    OffsetSearcher::new(&reader)
        .search_gameplay_offsets(&builtin_signatures(), &mut offsets)
        .unwrap();
    assert_eq!(offsets.judge_data, 0x14288818c);
    assert_eq!(offsets.play_settings, 0x1425db154);
}

#[test]
fn rejects_executable_sections_outside_the_image() {
    let mut reader = snapshot();
    let mut code = reader.0[0].read_bytes(0x140000000, 0x2000).unwrap();
    put(&mut code, 0x190, u32::MAX);
    reader.0[0] = MockMemoryReader::with_base(code, 0x140000000);
    assert!(
        OffsetSearcher::new(&reader)
            .search_gameplay_offsets(&builtin_signatures(), &mut OffsetsCollection::default())
            .is_err()
    );
}

/// Rewrite the snapshot's code, then resolve the gameplay addresses.
fn resolve_with(edit: impl FnOnce(&mut Vec<u8>)) -> infst::Result<OffsetsCollection> {
    let mut reader = snapshot();
    let mut code = reader.0[0].read_bytes(0x140000000, 0x2000).unwrap();
    edit(&mut code);
    reader.0[0] = MockMemoryReader::with_base(code, 0x140000000);
    let mut offsets = OffsetsCollection::default();
    OffsetSearcher::new(&reader).search_gameplay_offsets(&builtin_signatures(), &mut offsets)?;
    Ok(offsets)
}

#[test]
fn one_lost_landmark_does_not_lose_the_structure() {
    let offsets = resolve_with(|code| {
        code[0x1000] = 0; // JudgeData reset routine
        code[0x1200] = 0; // PlayData result write
    })
    .unwrap();
    assert_eq!(offsets.judge_data, 0x14288818c);
    assert_eq!(offsets.play_data, 0x1425db404);
}

const JUDGE: u64 = 0x14288818c;

fn songs(charts: &[(u32, usize, u32)]) -> HashMap<u32, SongInfo> {
    let mut songs = HashMap::new();
    for &(id, difficulty, notes) in charts {
        let song: &mut SongInfo = songs.entry(id).or_default();
        song.id = id;
        song.levels[difficulty] = 10;
        song.total_notes[difficulty] = notes;
    }
    songs
}

/// JudgeData and the bytes after it, holding the given values.
fn judge_memory(values: &[(usize, &[u32])]) -> MockMemoryReader {
    let mut memory = vec![0; 0x800];
    for (offset, fields) in values {
        for (i, value) in fields.iter().enumerate() {
            put(&mut memory, offset + i * 4, *value);
        }
    }
    MockMemoryReader::with_base(memory, JUDGE)
}

#[test]
fn finds_the_current_chart_where_each_version_keeps_it() {
    let songs = songs(&[(27108, 3, 1286), (80042, 2, 892), (11797, 1, 700)]);
    let old = judge_memory(&[(0x1e4, &[27108, 3, 1, 0, 1286])]);
    let chart = find_current_chart(&old, JUDGE, &songs).unwrap();
    assert_eq!((chart.song_id, chart.difficulty as u8), (27108, 3));

    // 2026121600 moved it by 0x40, left pointers behind, and has ID-like values near.
    let new = judge_memory(&[
        (0x1e4, &[0x42975fe8, 1, 0x42976250, 1, 0x429764b8]),
        (0x224, &[80042, 2, 14, 0, 892]),
        (0x118, &[0, 11797, 0]),
        (0x718, &[11797, 1]),
    ]);
    let chart = find_current_chart(&new, JUDGE, &songs).unwrap();
    assert_eq!((chart.song_id, chart.difficulty as u8), (80042, 2));
    assert_eq!((chart.address, chart.total_notes), (JUDGE + 0x224, 892));
}

#[test]
fn reports_no_current_chart_rather_than_guessing() {
    let songs = songs(&[(27108, 3, 1286), (80042, 2, 892)]);
    let find =
        |values: &[(usize, &[u32])]| find_current_chart(&judge_memory(values), JUDGE, &songs);
    assert!(find(&[]).is_none(), "nothing played yet");
    assert!(
        find(&[(0x224, &[80042, 2, 14, 0, 893])]).is_none(),
        "wrong note count"
    );
    let two: [(usize, &[u32]); 2] = [
        (0x1e4, &[27108, 3, 1, 0, 1286]),
        (0x224, &[80042, 2, 14, 0, 892]),
    ];
    assert!(find(&two).is_none(), "two different charts");
}

#[test]
fn trusts_only_the_known_position_when_note_counts_are_unknown() {
    let songs = songs(&[(27108, 3, 0)]);
    let at = |offset| judge_memory(&[(offset, &[27108, 3, 1, 0, 1286])]);
    assert!(find_current_chart(&at(0x1e4), JUDGE, &songs).is_some());
    assert!(find_current_chart(&at(0x224), JUDGE, &songs).is_none());
}
