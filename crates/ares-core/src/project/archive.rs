mod central;
mod limits;
mod path;

use crate::SliceError;

use central::{CentralEntry, read_central_directory};
pub(crate) use limits::ArchiveLimits;
pub(crate) use path::PackagePath;

pub(crate) struct ProjectArchive<'a> {
    input: &'a [u8],
    entries: Vec<CentralEntry>,
    sorted: Vec<usize>,
}

impl<'a> ProjectArchive<'a> {
    pub(crate) fn open(input: &'a [u8], limits: ArchiveLimits) -> Result<Self, SliceError> {
        let entries = read_central_directory(input, limits)?;
        let sorted = sort_entries(&entries);
        Ok(Self {
            input,
            entries,
            sorted,
        })
    }

    pub(crate) fn read(&mut self, path: &PackagePath) -> Result<Vec<u8>, SliceError> {
        let index = self
            .locate_index(path)
            .ok_or_else(|| invalid_entry(path, "is missing"))?;
        self.read_index(index)
    }

    pub(crate) fn read_index(&mut self, index: usize) -> Result<Vec<u8>, SliceError> {
        let entry = self
            .entries
            .get(index)
            .ok_or_else(|| invalid_archive("entry index is out of range"))?;
        if entry.is_directory || entry.compressed_size == 0 {
            return Ok(Vec::new());
        }
        if entry.flags & (1 | 64 | 32) != 0 {
            return Err(invalid_entry(&entry.path, "is encrypted or patched"));
        }
        if entry.method != 0 && entry.method != 8 {
            return Err(invalid_entry(&entry.path, "uses unsupported compression"));
        }
        let local = usize::try_from(entry.local_header_offset)
            .map_err(|_| invalid_entry(&entry.path, "has an oversized local-header offset"))?;
        let header_end = local
            .checked_add(30)
            .filter(|&end| end <= self.input.len())
            .ok_or_else(|| invalid_entry(&entry.path, "local header exceeds the archive"))?;
        let local_header = &self.input[local..header_end];
        if &local_header[..4] != b"PK\x03\x04" {
            return Err(invalid_entry(&entry.path, "has an invalid local header"));
        }
        let name_len = usize::from(u16::from_le_bytes([local_header[26], local_header[27]]));
        let extra_len = usize::from(u16::from_le_bytes([local_header[28], local_header[29]]));
        let data_start = header_end
            .checked_add(name_len)
            .and_then(|value| value.checked_add(extra_len))
            .ok_or_else(|| invalid_entry(&entry.path, "local data offset overflows"))?;
        let compressed = usize::try_from(entry.compressed_size)
            .map_err(|_| invalid_entry(&entry.path, "compressed size is too large"))?;
        let data_end = data_start
            .checked_add(compressed)
            .filter(|&end| end <= self.input.len())
            .ok_or_else(|| invalid_entry(&entry.path, "compressed payload exceeds the archive"))?;
        if entry.method == 8 {
            let limit = usize::try_from(entry.uncompressed_size)
                .map_err(|_| invalid_entry(&entry.path, "uncompressed size is too large"))?;
            let bytes = miniz_oxide::inflate::decompress_to_vec_with_limit(
                &self.input[data_start..data_end],
                limit,
            )
            .map_err(|_| invalid_entry(&entry.path, "deflate decompression failed"))?;
            if bytes.len() as u64 != entry.uncompressed_size {
                return Err(invalid_entry(
                    &entry.path,
                    "expanded size differs from metadata",
                ));
            }
            verify_crc(entry, &bytes)?;
            return Ok(bytes);
        }
        if entry.uncompressed_size != entry.compressed_size {
            return Err(invalid_entry(
                &entry.path,
                "stored sizes differ from metadata",
            ));
        }
        let bytes = self.input[data_start..data_end].to_vec();
        verify_crc(entry, &bytes)?;
        Ok(bytes)
    }

    pub(crate) fn paths(&self) -> impl Iterator<Item = &PackagePath> {
        self.entries
            .iter()
            .filter(|entry| visible(&entry.path, entry.is_directory))
            .map(|entry| &entry.path)
    }

    pub(crate) fn visible_entries(&self) -> impl Iterator<Item = (usize, &PackagePath)> {
        self.entries
            .iter()
            .enumerate()
            .filter(|(_, entry)| visible(&entry.path, entry.is_directory))
            .map(|(index, entry)| (index, &entry.path))
    }

    pub(crate) fn matching_entries(&self, name: &str) -> Vec<usize> {
        self.entries
            .iter()
            .enumerate()
            .filter(|(_, entry)| {
                visible(&entry.path, entry.is_directory)
                    && entry.path.as_str().eq_ignore_ascii_case(name)
            })
            .map(|(index, _)| index)
            .collect()
    }

    /// `mz_zip_reader_locate_file(..., flags = 0)` resolves by raw central
    /// filename using miniz's heap-sorted binary search.
    pub(crate) fn locate(&self, path: &PackagePath) -> Option<&PackagePath> {
        self.locate_index(path)
            .map(|index| &self.entries[index].path)
    }

    fn locate_index(&self, path: &PackagePath) -> Option<usize> {
        let query = path.as_str().as_bytes();
        let mut low = 0i64;
        let mut high = self.sorted.len() as i64 - 1;
        while low <= high {
            let middle = low + ((high - low) >> 1);
            let index = self.sorted[middle as usize];
            let order = filename_compare(&self.entries[index].raw_name, query);
            if order == 0 {
                return Some(index);
            }
            if order < 0 {
                low = middle + 1;
            } else {
                high = middle - 1;
            }
        }
        None
    }

    pub(crate) fn entry_index(&self, path: &PackagePath) -> usize {
        self.entries
            .iter()
            .position(|entry| &entry.path == path)
            .expect("archive path exists")
    }

    pub(crate) fn entry_name(&mut self, path: &PackagePath) -> Result<String, SliceError> {
        let index = self.entry_index(path);
        let entry = &self.entries[index];
        std::str::from_utf8(&entry.raw_name)
            .map(str::to_owned)
            .map_err(|_| invalid_entry(path, "does not have a UTF-8 name"))
    }
}

fn verify_crc(entry: &CentralEntry, bytes: &[u8]) -> Result<(), SliceError> {
    if crc32fast::hash(bytes) != entry.crc32 {
        return Err(invalid_entry(&entry.path, "failed CRC check"));
    }
    Ok(())
}

fn visible(path: &PackagePath, is_directory: bool) -> bool {
    let name = path.as_str();
    if is_directory || name.is_empty() || name == ".." || name.starts_with("../") {
        return false;
    }
    !(name.contains("/../") || name.ends_with("/.."))
}

fn sort_entries(entries: &[CentralEntry]) -> Vec<usize> {
    let mut indices: Vec<usize> = (0..entries.len()).collect();
    let size = indices.len();
    if size <= 1 {
        return indices;
    }
    let mut start = (size - 2) >> 1;
    loop {
        let mut root = start;
        loop {
            let mut child = (root << 1) + 1;
            if child >= size {
                break;
            }
            if child + 1 < size
                && filename_less(
                    &entries[indices[child]].raw_name,
                    &entries[indices[child + 1]].raw_name,
                )
            {
                child += 1;
            }
            if !filename_less(
                &entries[indices[root]].raw_name,
                &entries[indices[child]].raw_name,
            ) {
                break;
            }
            indices.swap(root, child);
            root = child;
        }
        if start == 0 {
            break;
        }
        start -= 1;
    }
    let mut end = size - 1;
    while end > 0 {
        indices.swap(end, 0);
        let mut root = 0;
        loop {
            let mut child = (root << 1) + 1;
            if child >= end {
                break;
            }
            if child + 1 < end
                && filename_less(
                    &entries[indices[child]].raw_name,
                    &entries[indices[child + 1]].raw_name,
                )
            {
                child += 1;
            }
            if !filename_less(
                &entries[indices[root]].raw_name,
                &entries[indices[child]].raw_name,
            ) {
                break;
            }
            indices.swap(root, child);
            root = child;
        }
        end -= 1;
    }
    indices
}

fn lower(byte: u8) -> u8 {
    if byte.is_ascii_uppercase() {
        byte + (b'a' - b'A')
    } else {
        byte
    }
}

fn filename_less(left: &[u8], right: &[u8]) -> bool {
    let common = left.len().min(right.len());
    for index in 0..common {
        let l = lower(left[index]);
        let r = lower(right[index]);
        if l != r {
            return l < r;
        }
    }
    left.len() < right.len()
}

fn filename_compare(left: &[u8], right: &[u8]) -> i64 {
    let common = left.len().min(right.len());
    for index in 0..common {
        let l = lower(left[index]);
        let r = lower(right[index]);
        if l != r {
            return i64::from(l) - i64::from(r);
        }
    }
    left.len() as i64 - right.len() as i64
}

fn invalid_archive(reason: impl Into<String>) -> SliceError {
    SliceError::InvalidInput(format!("invalid project archive: {}", reason.into()))
}

fn invalid_entry(path: &PackagePath, reason: &str) -> SliceError {
    invalid_archive(format!("entry {:?} {reason}", path.as_str()))
}
