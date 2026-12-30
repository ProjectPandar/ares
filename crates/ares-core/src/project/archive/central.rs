use crate::SliceError;

use super::{ArchiveLimits, PackagePath, invalid_archive};

const CENTRAL_HEADER: &[u8; 4] = b"PK\x01\x02";
const CENTRAL_HEADER_SIZE: usize = 46;
const EOCD: &[u8; 4] = b"PK\x05\x06";
const EOCD_SIZE: usize = 22;
const ZIP64_LOCATOR: &[u8; 4] = b"PK\x06\x07";
const ZIP64_LOCATOR_SIZE: usize = 20;
const ZIP64_HEADER: &[u8; 4] = b"PK\x06\x06";
const ZIP64_HEADER_SIZE: usize = 56;

pub(super) struct CentralEntry {
    pub raw_name: Box<[u8]>,
    pub extra: Box<[u8]>,
    pub path: PackagePath,
    pub is_directory: bool,
    pub flags: u16,
    pub method: u16,
    pub crc32: u32,
    pub compressed_size: u64,
    pub uncompressed_size: u64,
    pub local_header_offset: u64,
}

pub(super) fn read_central_directory(
    input: &[u8],
    limits: ArchiveLimits,
) -> Result<Vec<CentralEntry>, SliceError> {
    if input.len() < EOCD_SIZE {
        return Err(invalid_archive(
            "is missing an end-of-central-directory record",
        ));
    }
    let eocd =
        locate_eocd(input).ok_or_else(|| invalid_archive("is missing a valid end record"))?;
    let facts = match zip64_directory(input, eocd)? {
        Some(facts) => facts,
        None => DirectoryFacts {
            total_files: u64::from(read_u16(input, eocd, 10)?),
            entries_on_disk: u64::from(read_u16(input, eocd, 8)?),
            cdir_size: u64::from(read_u32(input, eocd, 12)?),
            cdir_ofs: u64::from(read_u32(input, eocd, 16)?),
            num_this_disk: u32::from(read_u16(input, eocd, 4)?),
            cdir_disk_index: u32::from(read_u16(input, eocd, 6)?),
        },
    };
    let DirectoryFacts {
        total_files,
        entries_on_disk,
        cdir_size,
        cdir_ofs,
        num_this_disk,
        cdir_disk_index,
    } = facts;

    if total_files != entries_on_disk {
        return Err(invalid_archive("central-directory counts conflict"));
    }
    if (num_this_disk | cdir_disk_index) != 0 && (num_this_disk != 1 || cdir_disk_index != 1) {
        return Err(invalid_archive("multi-disk ZIP archives are unsupported"));
    }
    if cdir_size < total_files * CENTRAL_HEADER_SIZE as u64 {
        return Err(invalid_archive(
            "central directory is too small for its entry count",
        ));
    }
    if cdir_ofs
        .checked_add(cdir_size)
        .is_none_or(|end| end > input.len() as u64)
    {
        return Err(invalid_archive("central-directory range is inconsistent"));
    }
    if total_files > limits.max_entries as u64 || cdir_size > limits.max_directory_size as u64 {
        return Err(invalid_archive(
            "central directory exceeds the reader limits",
        ));
    }
    let total_files =
        usize::try_from(total_files).map_err(|_| invalid_archive("entry count is too large"))?;
    let cdir = slice(input, cdir_ofs as usize, cdir_size as usize)?;
    let mut entries = Vec::with_capacity(total_files);
    let mut offset = 0usize;
    let mut remaining = cdir.len();
    for index in 0..total_files {
        if remaining < CENTRAL_HEADER_SIZE || &cdir[offset..offset + 4] != CENTRAL_HEADER {
            return Err(invalid_archive(format!(
                "entry {index} has an invalid central header"
            )));
        }
        let header = &cdir[offset..];
        let flags = u16_at(header, 8)?;
        let method = u16_at(header, 10)?;
        let crc32 = u32_at(header, 16)?;
        let compressed32 = u32_at(header, 20)?;
        let uncompressed32 = u32_at(header, 24)?;
        let name_len = usize::from(u16_at(header, 28)?);
        let extra_len = usize::from(u16_at(header, 30)?);
        let comment_len = usize::from(u16_at(header, 32)?);
        let disk_index = u16_at(header, 34)?;
        let external_attr = u32_at(header, 38)?;
        let local32 = u32_at(header, 42)?;
        let name_start = CENTRAL_HEADER_SIZE;
        let extra_start = name_start + name_len;
        let comment_start = extra_start + extra_len;
        let total_header = comment_start + comment_len;
        if total_header > remaining {
            return Err(invalid_archive(format!(
                "entry {index} header is truncated"
            )));
        }
        let raw_name = header[name_start..extra_start].to_vec().into_boxed_slice();
        let extra = &header[extra_start..comment_start];
        let needs_zip64 =
            compressed32 == u32::MAX || uncompressed32 == u32::MAX || local32 == u32::MAX;
        let mut zip64 = None;
        if needs_zip64
            && !extra.is_empty()
            && let Some(field) = zip64_field(extra, index)?
        {
            zip64 = Some(parse_zip64_values(
                field,
                index,
                uncompressed32,
                compressed32,
                local32,
            )?);
        }
        let (uncompressed_size, compressed_size, local_header_offset) = zip64.unwrap_or((
            u64::from(uncompressed32),
            u64::from(compressed32),
            u64::from(local32),
        ));
        if compressed32 != u32::MAX
            && u64::from(local32) + 30 + u64::from(compressed32) > input.len() as u64
        {
            return Err(invalid_archive(format!(
                "entry {index} payload exceeds archive"
            )));
        }
        if compressed32 != u32::MAX
            && uncompressed32 != u32::MAX
            && ((method == 0 && uncompressed32 != compressed32)
                || (uncompressed32 != 0 && compressed32 == 0))
        {
            return Err(invalid_archive(format!(
                "entry {index} has invalid stored sizes"
            )));
        }
        if disk_index == u16::MAX || (u32::from(disk_index) != num_this_disk && disk_index != 1) {
            return Err(invalid_archive(format!(
                "entry {index} uses an unsupported disk"
            )));
        }
        if flags & 0x2000 != 0 {
            return Err(invalid_archive(format!(
                "entry {index} is masked/encrypted"
            )));
        }
        let path = PackagePath::member_stat(&raw_name);
        let is_directory = raw_name.last() == Some(&b'/') || external_attr & 0x10 != 0;
        entries.push(CentralEntry {
            raw_name,
            extra: extra.to_vec().into_boxed_slice(),
            path,
            is_directory,
            flags,
            method,
            crc32,
            compressed_size,
            uncompressed_size,
            local_header_offset,
        });
        offset += total_header;
        remaining -= total_header;
    }
    Ok(entries)
}

#[derive(Clone, Copy)]
struct DirectoryFacts {
    total_files: u64,
    entries_on_disk: u64,
    cdir_size: u64,
    cdir_ofs: u64,
    num_this_disk: u32,
    cdir_disk_index: u32,
}

fn zip64_directory(input: &[u8], eocd: usize) -> Result<Option<DirectoryFacts>, SliceError> {
    if eocd < ZIP64_LOCATOR_SIZE + ZIP64_HEADER_SIZE {
        return Ok(None);
    }
    let locator = eocd - ZIP64_LOCATOR_SIZE;
    if read_u32(input, locator, 0)? != u32::from_le_bytes(*ZIP64_LOCATOR) {
        return Ok(None);
    }
    let header_ofs = read_u64(input, locator, 8)?;
    if header_ofs > (input.len() - ZIP64_HEADER_SIZE) as u64 {
        return Err(invalid_archive("ZIP64 end offset is out of range"));
    }
    let header = slice(input, header_ofs as usize, ZIP64_HEADER_SIZE)?;
    if &header[..4] != ZIP64_HEADER {
        return Ok(None);
    }
    let record_size = u64::from_le_bytes(header[4..12].try_into().unwrap());
    if record_size < (ZIP64_HEADER_SIZE - 12) as u64 {
        return Err(invalid_archive("invalid ZIP64 end record size"));
    }
    if read_u32(input, locator, 16)? != 1 {
        return Err(invalid_archive("multi-disk ZIP64 archives are unsupported"));
    }
    let at = header_ofs as usize;
    let total_files = read_u64(input, at, 32)?;
    let entries_on_disk = read_u64(input, at, 24)?;
    if total_files > u64::from(u32::MAX) || entries_on_disk > u64::from(u32::MAX) {
        return Err(invalid_archive("too many ZIP64 entries"));
    }
    let cdir_size = read_u64(input, at, 40)?;
    if cdir_size > u64::from(u32::MAX) {
        return Err(invalid_archive("unsupported ZIP64 central-directory size"));
    }
    Ok(Some(DirectoryFacts {
        total_files,
        entries_on_disk,
        cdir_size,
        cdir_ofs: read_u64(input, at, 48)?,
        num_this_disk: read_u32(input, at, 16)?,
        cdir_disk_index: read_u32(input, at, 20)?,
    }))
}

fn zip64_field(extra: &[u8], index: usize) -> Result<Option<&[u8]>, SliceError> {
    let mut rest = extra;
    while !rest.is_empty() {
        if rest.len() < 4 {
            return Err(invalid_archive(format!(
                "entry {index} has a truncated extra field"
            )));
        }
        let id = u16::from_le_bytes([rest[0], rest[1]]);
        let len = usize::from(u16::from_le_bytes([rest[2], rest[3]]));
        if rest.len() < 4 + len {
            return Err(invalid_archive(format!(
                "entry {index} has an invalid extra field length"
            )));
        }
        if id == 1 {
            return Ok(Some(&rest[4..4 + len]));
        }
        rest = &rest[4 + len..];
    }
    Ok(None)
}

fn parse_zip64_values(
    field: &[u8],
    index: usize,
    uncompressed32: u32,
    compressed32: u32,
    local32: u32,
) -> Result<(u64, u64, u64), SliceError> {
    let mut position = 0usize;
    let mut next = |raw: u32| -> Result<u64, SliceError> {
        if raw != u32::MAX {
            return Ok(u64::from(raw));
        }
        if position + 8 > field.len() {
            return Err(invalid_archive(format!(
                "entry {index} ZIP64 field is truncated"
            )));
        }
        let value = u64::from_le_bytes(field[position..position + 8].try_into().unwrap());
        position += 8;
        Ok(value)
    };
    let uncompressed = next(uncompressed32)?;
    let compressed = next(compressed32)?;
    let local = next(local32)?;
    Ok((uncompressed, compressed, local))
}

fn locate_eocd(input: &[u8]) -> Option<usize> {
    if input.len() < EOCD_SIZE {
        return None;
    }
    let mut current = input.len().saturating_sub(4096);
    loop {
        let end = (current + 4096).min(input.len());
        if let Some(offset) = find_eocd(&input[current..end], current, input.len()) {
            return Some(offset);
        }
        if current == 0 || input.len() - current >= usize::from(u16::MAX) + EOCD_SIZE {
            return None;
        }
        current = current.saturating_sub(4096 - 3);
    }
}

fn find_eocd(buffer: &[u8], current: usize, total: usize) -> Option<usize> {
    if buffer.len() < 4 {
        return None;
    }
    for index in (0..=buffer.len() - 4).rev() {
        if &buffer[index..index + 4] == EOCD && total - (current + index) >= EOCD_SIZE {
            return Some(current + index);
        }
    }
    None
}

fn slice(input: &[u8], offset: usize, len: usize) -> Result<&[u8], SliceError> {
    input
        .get(
            offset
                ..offset
                    .checked_add(len)
                    .ok_or_else(|| invalid_archive("metadata range overflows"))?,
        )
        .ok_or_else(|| invalid_archive("metadata byte range is truncated"))
}

fn read_u16(input: &[u8], base: usize, relative: usize) -> Result<u16, SliceError> {
    let offset = base
        .checked_add(relative)
        .ok_or_else(|| invalid_archive("metadata offset overflows"))?;
    Ok(u16::from_le_bytes(
        slice(input, offset, 2)?.try_into().unwrap(),
    ))
}

fn read_u32(input: &[u8], base: usize, relative: usize) -> Result<u32, SliceError> {
    let offset = base
        .checked_add(relative)
        .ok_or_else(|| invalid_archive("metadata offset overflows"))?;
    Ok(u32::from_le_bytes(
        slice(input, offset, 4)?.try_into().unwrap(),
    ))
}

fn read_u64(input: &[u8], base: usize, relative: usize) -> Result<u64, SliceError> {
    let offset = base
        .checked_add(relative)
        .ok_or_else(|| invalid_archive("metadata offset overflows"))?;
    Ok(u64::from_le_bytes(
        slice(input, offset, 8)?.try_into().unwrap(),
    ))
}

fn u16_at(input: &[u8], offset: usize) -> Result<u16, SliceError> {
    Ok(u16::from_le_bytes(
        input
            .get(offset..offset + 2)
            .ok_or_else(|| invalid_archive("central header is truncated"))?
            .try_into()
            .unwrap(),
    ))
}

fn u32_at(input: &[u8], offset: usize) -> Result<u32, SliceError> {
    Ok(u32::from_le_bytes(
        input
            .get(offset..offset + 4)
            .ok_or_else(|| invalid_archive("central header is truncated"))?
            .try_into()
            .unwrap(),
    ))
}
