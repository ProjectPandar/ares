mod central;
mod limits;
mod path;

use serde::Serialize;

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

    pub(crate) fn read_member(&mut self, path: &PackagePath) -> Result<Vec<u8>, SliceError> {
        let index = self
            .member_index(path)
            .ok_or_else(|| invalid_entry(path, "is missing"))?;
        self.read_index(index)
    }

    pub(crate) fn read_asset(&mut self, path: &PackagePath) -> Result<Vec<u8>, SliceError> {
        let index = self
            .member_index(path)
            .ok_or_else(|| invalid_entry(path, "is missing"))?;
        self.read_index_with_crc(index, false)
    }

    pub(crate) fn read_index(&mut self, index: usize) -> Result<Vec<u8>, SliceError> {
        self.read_index_with_crc(index, true)
    }

    /// `mz_zip_reader_extract_file_to_mem(stat.m_filename)`: the entry is looked up
    /// again by its name and must fit the buffer of its own size.
    pub(crate) fn read_located(&mut self, index: usize) -> Result<Vec<u8>, SliceError> {
        let entry = &self.entries[index];
        let located = self
            .locate_name(&entry.raw_name)
            .ok_or_else(|| invalid_entry(&entry.path, "is missing"))?;
        if self.entries[located].uncompressed_size > entry.uncompressed_size {
            return Err(invalid_entry(&entry.path, "is larger than its buffer"));
        }
        self.read_index(located)
    }

    fn read_index_with_crc(
        &mut self,
        index: usize,
        check_crc: bool,
    ) -> Result<Vec<u8>, SliceError> {
        let entry = self
            .entries
            .get(index)
            .ok_or_else(|| invalid_archive("entry index is out of range"))?;
        read_central_entry(self.input, entry, check_crc)
    }
}

fn read_central_entry(
    input: &[u8],
    entry: &CentralEntry,
    check_crc: bool,
) -> Result<Vec<u8>, SliceError> {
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
        .filter(|&end| end <= input.len())
        .ok_or_else(|| invalid_entry(&entry.path, "local header exceeds the archive"))?;
    let local_header = &input[local..header_end];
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
        .filter(|&end| end <= input.len())
        .ok_or_else(|| invalid_entry(&entry.path, "compressed payload exceeds the archive"))?;
    if entry.method == 8 {
        let limit = usize::try_from(entry.uncompressed_size)
            .map_err(|_| invalid_entry(&entry.path, "uncompressed size is too large"))?;
        let bytes =
            miniz_oxide::inflate::decompress_to_vec_with_limit(&input[data_start..data_end], limit)
                .map_err(|_| invalid_entry(&entry.path, "deflate decompression failed"))?;
        if bytes.len() as u64 != entry.uncompressed_size {
            return Err(invalid_entry(
                &entry.path,
                "expanded size differs from metadata",
            ));
        }
        if check_crc {
            verify_crc(entry, &bytes)?;
        }
        return Ok(bytes);
    }
    if entry.uncompressed_size != entry.compressed_size {
        return Err(invalid_entry(
            &entry.path,
            "stored sizes differ from metadata",
        ));
    }
    let bytes = input[data_start..data_end].to_vec();
    if check_crc {
        verify_crc(entry, &bytes)?;
    }
    Ok(bytes)
}

impl ProjectArchive<'_> {
    pub(crate) fn declared_size(&self, index: usize) -> u64 {
        self.entries[index].uncompressed_size
    }

    pub(crate) fn entry_is_directory(&self, index: usize) -> bool {
        self.entries[index].is_directory
    }

    pub(crate) fn raw_entry_name(&self, index: usize) -> String {
        String::from_utf8_lossy(&self.entries[index].raw_name).into_owned()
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
                !has_traversal(entry.path.as_str())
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

    pub(crate) fn locate_index(&self, path: &PackagePath) -> Option<usize> {
        self.locate_name(path.as_str().as_bytes())
    }

    fn locate_name(&self, query: &[u8]) -> Option<usize> {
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

    fn member_index(&self, path: &PackagePath) -> Option<usize> {
        self.entries.iter().position(|entry| &entry.path == path)
    }

    /// `_extract_from_archive` (`bbs_3mf.cpp:2533-2564`) locates relationship
    /// parts by the raw ZIP name, so a backslash spelling is not found.
    pub(crate) fn locate_relationship(&self, path: &PackagePath) -> Option<&PackagePath> {
        self.entries
            .iter()
            .find(|entry| {
                entry
                    .raw_name
                    .eq_ignore_ascii_case(path.as_str().as_bytes())
            })
            .map(|entry| &entry.path)
    }

    pub(crate) fn read_relationship(&mut self, path: &PackagePath) -> Result<Vec<u8>, SliceError> {
        let index = self
            .entries
            .iter()
            .position(|entry| {
                entry
                    .raw_name
                    .eq_ignore_ascii_case(path.as_str().as_bytes())
            })
            .ok_or_else(|| invalid_entry(path, "is missing"))?;
        self.read_index(index)
    }

    pub(crate) fn entry_index(&self, path: &PackagePath) -> usize {
        self.member_index(path).expect("archive path exists")
    }
}

fn verify_crc(entry: &CentralEntry, bytes: &[u8]) -> Result<(), SliceError> {
    if crc32fast::hash(bytes) != entry.crc32 {
        return Err(invalid_entry(&entry.path, "failed CRC check"));
    }
    Ok(())
}

fn has_traversal(name: &str) -> bool {
    name == ".." || name.starts_with("../") || name.contains("/../") || name.ends_with("/..")
}

fn visible(path: &PackagePath, is_directory: bool) -> bool {
    let name = path.as_str();
    !is_directory && !name.is_empty() && !has_traversal(name)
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

/// One entry shown by `FileArchiveDialog`'s archive listing.
#[derive(Clone, Debug, Serialize)]
pub struct ArchiveBrowseEntry {
    pub index: usize,
    pub name: String,
    pub size: u64,
}

/// Keeps an opened ZIP's central directory and bytes for reading chosen entries later.
pub struct ZipArchiveReader {
    input: Vec<u8>,
    entries: Vec<CentralEntry>,
    browse: Vec<ArchiveBrowseEntry>,
}

impl ZipArchiveReader {
    /// Lists names and uncompressed sizes without expanding entries; only the ZIP metadata is validated.
    pub fn open(input: Vec<u8>) -> Result<Self, SliceError> {
        let entries = read_central_directory(&input, ArchiveLimits::PROJECT)?;
        let browse = entries
            .iter()
            .enumerate()
            .map(|(index, entry)| ArchiveBrowseEntry {
                index,
                name: entry_name(entry),
                size: entry.uncompressed_size,
            })
            .collect();
        Ok(Self {
            input,
            entries,
            browse,
        })
    }

    /// The archive's entries in central-directory order.
    pub fn entries(&self) -> &[ArchiveBrowseEntry] {
        &self.browse
    }

    pub fn read(&mut self, index: usize) -> Result<Vec<u8>, SliceError> {
        let entry = self
            .entries
            .get(index)
            .ok_or_else(|| invalid_archive(format!("entry {index} is missing")))?;
        read_central_entry(&self.input, entry, true)
    }
}

/// `decode_archive_entry_path` (`miniz_extension.cpp:162-170`): UTF-8 names as stored, otherwise the
/// Unicode path extra field when its CRC matches, otherwise the raw bytes.
fn entry_name(entry: &CentralEntry) -> String {
    let raw = &entry.raw_name;
    if entry.flags & 0x0800 == 0
        && let Some(name) = unicode_path_extra(&entry.extra, raw)
    {
        return crate::project::replace_invalid_utf8(&name);
    }
    crate::project::replace_invalid_utf8(raw)
}

/// The `0x7075` Info-ZIP Unicode Path field (`miniz_extension.cpp:32-57`).
fn unicode_path_extra(extra: &[u8], raw: &[u8]) -> Option<Vec<u8>> {
    let crc = crc32fast::hash(raw);
    let mut offset = 0usize;
    while offset + 4 <= extra.len() {
        let len = usize::from(u16::from_le_bytes([extra[offset + 2], extra[offset + 3]]));
        let end = offset + 4 + len;
        if end > extra.len() {
            break;
        }
        let field = &extra[offset..end];
        if field[0] == 0x75 && field[1] == 0x70 && len >= 5 && field[4] == 1 {
            let stored = u32::from_le_bytes([field[5], field[6], field[7], field[8]]);
            if stored == crc {
                return Some(field[9..].to_vec());
            }
        }
        offset = end;
    }
    None
}
