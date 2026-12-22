//! Resolve gameplay addresses from executable RIP-relative references.

use crate::error::{Error, Result};
use crate::offset::{OffsetSignatureSet, OffsetsCollection};
use crate::process::ReadMemory;

use super::OffsetSearcher;

fn invalid(message: impl Into<String>) -> Error {
    Error::offset_search_failed(message)
}

impl<R: ReadMemory> OffsetSearcher<'_, R> {
    /// Locate gameplay structures using unique code references, independent of
    /// current scores/options. Missing or ambiguous signatures fail closed.
    pub fn search_gameplay_offsets(
        &self,
        signatures: &OffsetSignatureSet,
        offsets: &mut OffsetsCollection,
    ) -> Result<()> {
        let base = self.reader.base_address();
        if self.reader.read_bytes(base, 2)? != b"MZ" {
            return Err(invalid("Invalid DOS header"));
        }
        let pe_offset = self.reader.read_u32(base + 0x3c)? as u64;
        if !(0x40..=0x100000).contains(&pe_offset) {
            return Err(invalid("Invalid PE header offset"));
        }
        let pe = base + pe_offset;
        if self.reader.read_bytes(pe, 4)? != b"PE\0\0" {
            return Err(invalid("Invalid PE signature"));
        }
        let sections = (self.reader.read_u32(pe + 6)? & 0xffff) as u64;
        let optional_size = (self.reader.read_u32(pe + 20)? & 0xffff) as u64;
        if !(1..=96).contains(&sections)
            || !(64..=4096).contains(&optional_size)
            || self.reader.read_u32(pe + 24)? & 0xffff != 0x20b
        {
            return Err(invalid("Unsupported PE section table"));
        }
        let image_size = self.reader.read_u32(pe + 24 + 56)? as u64;
        if image_size == 0 || image_size > 512 * 1024 * 1024 {
            return Err(invalid("Invalid PE image size"));
        }
        let mut code = Vec::new();
        for index in 0..sections {
            let section = pe + 24 + optional_size + index * 40;
            let flags = self.reader.read_u32(section + 36)?;
            if flags & 0x20000000 == 0 {
                continue;
            }
            let size = self.reader.read_u32(section + 8)? as u64;
            let rva = self.reader.read_u32(section + 12)? as u64;
            if size == 0 || size > 128 * 1024 * 1024 || rva + size > image_size {
                return Err(invalid("Invalid executable section bounds"));
            }
            code.push((
                base + rva,
                self.reader.read_bytes(base + rva, size as usize)?,
            ));
        }

        let mut addresses = [0; 4];
        for (index, name) in ["judgeData", "playSettings", "playData", "currentSong"]
            .iter()
            .enumerate()
        {
            let entry = signatures
                .entry(name)
                .ok_or_else(|| invalid(format!("Missing {name} signature")))?;
            let mut targets = Vec::new();
            for signature in &entry.signatures {
                let pattern = signature.pattern_bytes()?;
                let prefix: Vec<u8> = pattern
                    .iter()
                    .take_while(|b| b.is_some())
                    .flatten()
                    .copied()
                    .collect();
                if prefix.is_empty() {
                    return Err(invalid("Signature must have a fixed prefix"));
                }
                for (code_base, bytes) in &code {
                    for start in memchr::memmem::find_iter(bytes, &prefix) {
                        let Some(candidate) = bytes.get(start..start + pattern.len()) else {
                            continue;
                        };
                        if !pattern
                            .iter()
                            .zip(candidate)
                            .all(|(p, b)| p.is_none_or(|p| p == *b))
                        {
                            continue;
                        }
                        let displacement = start
                            .checked_add(signature.instr_offset)
                            .and_then(|p| p.checked_add(signature.disp_offset))
                            .ok_or_else(|| invalid("Invalid signature displacement"))?;
                        let raw = bytes
                            .get(displacement..displacement.saturating_add(4))
                            .ok_or_else(|| invalid("Truncated signature instruction"))?;
                        let disp = i32::from_le_bytes(raw.try_into().unwrap());
                        let next_ip = code_base
                            + start as u64
                            + signature.instr_offset as u64
                            + signature.instr_len as u64;
                        let mut target = next_ip
                            .checked_add_signed(disp as i64)
                            .ok_or_else(|| invalid("Signature address overflow"))?;
                        if signature.deref {
                            target = self.reader.read_u64(target)?;
                        }
                        target = target
                            .checked_add_signed(signature.addend)
                            .ok_or_else(|| invalid("Signature addend overflow"))?;
                        if target < base
                            || target + 4 > base + image_size
                            || !target.is_multiple_of(4)
                        {
                            return Err(invalid(format!("Invalid {name} target: {target:#x}")));
                        }
                        self.reader.read_u32(target)?;
                        targets.push(target);
                    }
                }
            }
            targets.sort_unstable();
            targets.dedup();
            if targets.len() != 1 {
                return Err(invalid(format!(
                    "Expected one {name} code target, found {}; gameplay layout unsupported",
                    targets.len()
                )));
            }
            addresses[index] = targets[0];
        }
        // Publish only after every structure has an unambiguous reference.
        [
            offsets.judge_data,
            offsets.play_settings,
            offsets.play_data,
            offsets.current_song,
        ] = addresses;
        tracing::info!(
            "Gameplay code targets: judge={:#x}, settings={:#x}, play={:#x}, current={:#x}",
            addresses[0],
            addresses[1],
            addresses[2],
            addresses[3]
        );
        Ok(())
    }
}
