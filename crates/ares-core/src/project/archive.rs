mod bytes;
mod central;
mod limits;
mod local;
mod path;

use std::{collections::BTreeMap, io::Cursor, io::Read};

use serde::Serialize;
use zip::{CompressionMethod, ZipArchive};

use crate::SliceError;

use central::preflight;
pub(crate) use limits::ArchiveLimits;
pub(crate) use path::PackagePath;

pub(crate) struct ProjectArchive<'a> {
    archive: ZipArchive<Cursor<&'a [u8]>>,
    entries: BTreeMap<PackagePath, (usize, u64)>,
}

impl<'a> ProjectArchive<'a> {
    pub(crate) fn open(input: &'a [u8], limits: ArchiveLimits) -> Result<Self, SliceError> {
        let expected = preflight(input, limits)?;
        let mut archive = ZipArchive::new(Cursor::new(input))
            .map_err(|error| invalid_archive(format!("ZIP metadata is malformed: {error}")))?;
        if archive.len() != expected.len() {
            return Err(invalid_archive("central-directory entry count changed"));
        }

        let mut entries = BTreeMap::new();
        for (index, expected) in expected.into_iter().enumerate() {
            let file = archive.by_index_raw(index).map_err(|error| {
                invalid_archive(format!("entry {index} metadata is unreadable: {error}"))
            })?;
            let path = PackagePath::zip_member(file.name_raw()).map_err(|_| {
                invalid_archive(format!("entry {index} has an invalid package path"))
            })?;
            let method = match file.compression() {
                CompressionMethod::Stored => 0,
                CompressionMethod::Deflated => 8,
                _ => return Err(invalid_entry(&path, "uses unsupported compression")),
            };
            if path != expected.path
                || file.encrypted()
                || method != expected.method
                || file.compressed_size() != expected.compressed_size
                || file.size() != expected.size
                || file.crc32() != expected.crc32
            {
                return Err(invalid_entry(&path, "metadata changed during ZIP parsing"));
            }
            // bbs_3mf.cpp:2132–2134 skips unrecognized members, including an empty name.
            if !file.name_raw().is_empty() {
                entries.insert(path, (index, expected.size));
            }
        }
        Ok(Self { archive, entries })
    }

    pub(crate) fn read(&mut self, path: &PackagePath) -> Result<Vec<u8>, SliceError> {
        let located = self
            .locate(path)
            .cloned()
            .ok_or_else(|| invalid_entry(path, "is missing"))?;
        let &(index, declared_size) = self
            .entries
            .get(&located)
            .ok_or_else(|| invalid_entry(path, "is missing"))?;
        let file = self
            .archive
            .by_index(index)
            .map_err(|error| invalid_entry(path, &format!("cannot be opened: {error}")))?;
        let limit = declared_size
            .checked_add(1)
            .ok_or_else(|| invalid_entry(path, "has an overflowing size"))?;
        let capacity = usize::try_from(declared_size)
            .map_err(|_| invalid_entry(path, "is too large for this platform"))?;
        let mut bytes = Vec::new();
        bytes.try_reserve_exact(capacity).map_err(|error| {
            invalid_entry(path, &format!("cannot allocate entry buffer: {error}"))
        })?;
        file.take(limit).read_to_end(&mut bytes).map_err(|error| {
            invalid_entry(path, &format!("failed CRC-checked expansion: {error}"))
        })?;
        if bytes.len() as u64 != declared_size {
            return Err(invalid_entry(path, "expanded size differs from metadata"));
        }
        Ok(bytes)
    }

    pub(crate) fn paths(&self) -> impl Iterator<Item = &PackagePath> {
        self.entries.keys()
    }

    /// `mz_zip_reader_locate_file(..., flags = 0)` (`deps_src/miniz/miniz.c:4248-4257,4316-4387`)
    /// resolves package members ASCII case-insensitively, keeping the exact spelling
    /// when both spellings exist.
    pub(crate) fn locate(&self, path: &PackagePath) -> Option<&PackagePath> {
        self.entries
            .get_key_value(path)
            .map(|(found, _)| found)
            .or_else(|| {
                self.entries
                    .keys()
                    .find(|candidate| candidate.as_str().eq_ignore_ascii_case(path.as_str()))
            })
    }

    pub(crate) fn entry_index(&self, path: &PackagePath) -> usize {
        self.entries[path].0
    }

    pub(crate) fn entry_name(&mut self, path: &PackagePath) -> Result<String, SliceError> {
        let index = self.entry_index(path);
        let file = self
            .archive
            .by_index_raw(index)
            .map_err(|error| invalid_entry(path, &error.to_string()))?;
        std::str::from_utf8(file.name_raw())
            .map(str::to_owned)
            .map_err(|_| invalid_entry(path, "does not have a UTF-8 name"))
    }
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
    archive: ZipArchive<Cursor<Vec<u8>>>,
    entries: Vec<ArchiveBrowseEntry>,
}

impl ZipArchiveReader {
    /// Lists names and uncompressed sizes after the project archive preflight, without expanding entries.
    pub fn open(input: Vec<u8>) -> Result<(Self, Vec<ArchiveBrowseEntry>), SliceError> {
        preflight(&input, ArchiveLimits::PROJECT)?;
        let mut archive = ZipArchive::new(Cursor::new(input))
            .map_err(|error| invalid_archive(format!("ZIP metadata is malformed: {error}")))?;
        let mut entries = Vec::with_capacity(archive.len());
        for index in 0..archive.len() {
            let file = archive.by_index_raw(index).map_err(|error| {
                invalid_archive(format!("entry {index} metadata is unreadable: {error}"))
            })?;
            entries.push(ArchiveBrowseEntry {
                index,
                name: file.name().to_owned(),
                size: file.size(),
            });
        }
        Ok((
            Self {
                archive,
                entries: entries.clone(),
            },
            entries,
        ))
    }

    pub fn read(&mut self, index: usize) -> Result<Vec<u8>, SliceError> {
        let entry = self
            .entries
            .get(index)
            .ok_or_else(|| invalid_archive(format!("entry {index} is missing")))?;
        let file = self
            .archive
            .by_index(index)
            .map_err(|error| invalid_entry(&PackagePath::root(), &error.to_string()))?;
        let limit = entry
            .size
            .checked_add(1)
            .ok_or_else(|| invalid_archive(format!("entry {index} has an overflowing size")))?;
        let capacity = usize::try_from(entry.size).map_err(|_| {
            invalid_archive(format!("entry {index} is too large for this platform"))
        })?;
        let mut bytes = Vec::new();
        bytes.try_reserve_exact(capacity).map_err(|error| {
            invalid_archive(format!("cannot allocate entry {index} buffer: {error}"))
        })?;
        file.take(limit).read_to_end(&mut bytes).map_err(|error| {
            invalid_archive(format!(
                "entry {index} failed CRC-checked expansion: {error}"
            ))
        })?;
        if bytes.len() as u64 != entry.size {
            return Err(invalid_archive(format!(
                "entry {index} expanded size differs from metadata"
            )));
        }
        Ok(bytes)
    }
}

fn invalid_archive(reason: impl Into<String>) -> SliceError {
    SliceError::InvalidInput(format!("invalid project archive: {}", reason.into()))
}

fn invalid_entry(path: &PackagePath, reason: &str) -> SliceError {
    invalid_archive(format!("entry {:?} {reason}", path.as_str()))
}

fn invalid_entry_metadata(path: &PackagePath, category: &str, error: SliceError) -> SliceError {
    invalid_entry(path, &format!("has invalid {category}: {error}"))
}
