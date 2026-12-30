use std::io::{self, Read};

use miniz_oxide::{
    DataFormat, MZFlush, MZStatus,
    inflate::stream::{InflateState, inflate},
};

use super::{CentralEntry, PackagePath, ProjectArchive, invalid_entry};

enum Source<'a> {
    Stored {
        data: &'a [u8],
        pos: usize,
    },
    Deflate {
        state: Box<InflateState>,
        input: &'a [u8],
        pos: usize,
        done: bool,
    },
}

struct EntryReader<'a> {
    source: Source<'a>,
    count: u64,
    crc: crc32fast::Hasher,
    error: Option<String>,
}

impl Read for EntryReader<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.error.is_some() {
            return Ok(0);
        }
        let result = match &mut self.source {
            Source::Stored { data, pos } => {
                let n = (data.len() - *pos).min(buf.len());
                buf[..n].copy_from_slice(&data[*pos..*pos + n]);
                *pos += n;
                Ok(n)
            }
            Source::Deflate {
                state,
                input,
                pos,
                done,
            } => deflate_read(state, input, pos, done, buf),
        };
        match result {
            Ok(n) => {
                if n > 0 {
                    self.crc.update(&buf[..n]);
                    self.count += n as u64;
                }
                Ok(n)
            }
            Err(error) => {
                self.error = Some(error);
                Ok(0)
            }
        }
    }
}

fn deflate_read(
    state: &mut InflateState,
    input: &[u8],
    pos: &mut usize,
    done: &mut bool,
    buf: &mut [u8],
) -> Result<usize, String> {
    if *done {
        return Ok(0);
    }
    let mut total = 0;
    while total < buf.len() {
        let remaining = &input[*pos..];
        let flush = if remaining.is_empty() {
            MZFlush::Finish
        } else {
            MZFlush::None
        };
        let result = inflate(state, remaining, &mut buf[total..], flush);
        *pos += result.bytes_consumed;
        total += result.bytes_written;
        match result.status {
            Ok(MZStatus::StreamEnd) => {
                *done = true;
                break;
            }
            Ok(MZStatus::Ok) if result.bytes_consumed != 0 || result.bytes_written != 0 => {}
            Ok(MZStatus::Ok) if flush == MZFlush::Finish => {
                return Err("deflate decompression failed".to_owned());
            }
            Ok(MZStatus::Ok) => break,
            Ok(MZStatus::NeedDict) | Err(_) => {
                return Err("deflate decompression failed".to_owned());
            }
        }
    }
    Ok(total)
}

fn payload(input: &[u8], entry: &CentralEntry) -> Result<(usize, usize), super::SliceError> {
    let local = usize::try_from(entry.local_header_offset)
        .map_err(|_| invalid_entry(&entry.path, "has an oversized local-header offset"))?;
    let header_end = local
        .checked_add(30)
        .filter(|&end| end <= input.len())
        .ok_or_else(|| invalid_entry(&entry.path, "local header exceeds the archive"))?;
    let header = &input[local..header_end];
    if &header[..4] != b"PK\x03\x04" {
        return Err(invalid_entry(&entry.path, "has an invalid local header"));
    }
    let name_len = usize::from(u16::from_le_bytes([header[26], header[27]]));
    let extra_len = usize::from(u16::from_le_bytes([header[28], header[29]]));
    let start = header_end
        .checked_add(name_len)
        .and_then(|value| value.checked_add(extra_len))
        .ok_or_else(|| invalid_entry(&entry.path, "local data offset overflows"))?;
    let compressed = usize::try_from(entry.compressed_size)
        .map_err(|_| invalid_entry(&entry.path, "compressed size is too large"))?;
    let end = start
        .checked_add(compressed)
        .filter(|&end| end <= input.len())
        .ok_or_else(|| invalid_entry(&entry.path, "compressed payload exceeds the archive"))?;
    Ok((start, end))
}

impl ProjectArchive<'_> {
    pub(crate) fn stream_entry<T>(
        &mut self,
        path: &PackagePath,
        f: impl FnOnce(&mut dyn Read, u64) -> Result<T, crate::SliceError>,
    ) -> Result<T, crate::SliceError> {
        let index = self
            .locate_index(path)
            .ok_or_else(|| invalid_entry(path, "is missing"))?;
        let entry = self
            .entries
            .get(index)
            .ok_or_else(|| super::invalid_archive("entry index is out of range"))?;
        let declared_size = entry.uncompressed_size;
        let empty = entry.is_directory || entry.compressed_size == 0;
        if !empty && entry.flags & (1 | 64 | 32) != 0 {
            return Err(invalid_entry(&entry.path, "is encrypted or patched"));
        }
        if !empty && entry.method != 0 && entry.method != 8 {
            return Err(invalid_entry(&entry.path, "uses unsupported compression"));
        }
        let (start, end) = if empty {
            (0, 0)
        } else {
            payload(self.input, entry)?
        };
        let source = if empty {
            Source::Stored { data: &[], pos: 0 }
        } else if entry.method == 8 {
            Source::Deflate {
                state: InflateState::new_boxed(DataFormat::Raw),
                input: &self.input[start..end],
                pos: 0,
                done: false,
            }
        } else if entry.uncompressed_size != entry.compressed_size {
            return Err(invalid_entry(
                &entry.path,
                "stored sizes differ from metadata",
            ));
        } else {
            Source::Stored {
                data: &self.input[start..end],
                pos: 0,
            }
        };
        let crc = entry.crc32;
        let mut reader = EntryReader {
            source,
            count: 0,
            crc: crc32fast::Hasher::new(),
            error: None,
        };
        let result = f(&mut reader, declared_size);
        let mut scratch = [0u8; 8192];
        while reader.error.is_none() {
            match reader.read(&mut scratch) {
                Ok(0) | Err(_) => break,
                Ok(_) => {}
            }
        }
        if let Some(error) = reader.error {
            return Err(invalid_entry(
                path,
                &format!("failed CRC-checked expansion: {error}"),
            ));
        }
        if reader.count != declared_size {
            return Err(invalid_entry(path, "expanded size differs from metadata"));
        }
        if reader.crc.finalize() != crc {
            return Err(invalid_entry(path, "failed CRC check"));
        }
        result
    }
}
