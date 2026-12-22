//! Minimal instruction/data excerpts from 2026111100, checked against the result UI.
use infst::offset::OffsetSearcher;
use infst::offset::{OffsetsCollection, builtin_signatures};
use infst::process::{MockMemoryReader, ReadMemory};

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
        (
            0x1300,
            "48 8d 2d 7f de 6c 02 48 89 6c 24 60 33 f6 89 35",
            0,
            3,
            7,
            0x142888250,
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
    assert_eq!(offsets.current_song, 0x142888370);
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
    assert_eq!(reader.read_u32(offsets.current_song).unwrap(), 27108);
}

#[test]
fn rejects_missing_code_references_instead_of_guessing_from_scores() {
    let mut reader = snapshot();
    let mut code = reader.0[0].read_bytes(0x140000000, 0x2000).unwrap();
    code[0x1000] = 0;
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
    assert_eq!(offsets.current_song, 0x142888370);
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
