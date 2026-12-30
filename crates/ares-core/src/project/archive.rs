mod bytes;
mod central;
mod limits;
mod local;
mod path;

use std::{collections::BTreeMap, io::Cursor, io::Read};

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
        let mut collapsed: Vec<central::EntryMetadata> = Vec::with_capacity(expected.len());
        let mut positions: BTreeMap<PackagePath, usize> = BTreeMap::new();
        for entry in expected {
            if let Some(&position) = positions.get(&entry.path) {
                collapsed[position] = entry;
            } else {
                positions.insert(entry.path.clone(), collapsed.len());
                collapsed.push(entry);
            }
        }
        let mut archive = ZipArchive::new(Cursor::new(input))
            .map_err(|error| invalid_archive(format!("ZIP metadata is malformed: {error}")))?;
        if archive.len() != collapsed.len() {
            return Err(invalid_archive("central-directory entry count changed"));
        }

        let mut entries = BTreeMap::new();
        for (index, expected) in collapsed.into_iter().enumerate() {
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

    pub(crate) fn stream_entry<T>(
        &mut self,
        path: &PackagePath,
        f: impl FnOnce(&mut dyn Read, u64) -> Result<T, SliceError>,
    ) -> Result<T, SliceError> {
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
        let mut reader = EntryReader {
            inner: file.take(limit),
            count: 0,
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
        result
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

struct EntryReader<R> {
    inner: std::io::Take<R>,
    count: u64,
    error: Option<String>,
}

impl<R: Read> Read for EntryReader<R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if self.error.is_some() {
            return Ok(0);
        }
        match self.inner.read(buf) {
            Ok(n) => {
                self.count += n as u64;
                Ok(n)
            }
            Err(error) => {
                self.error = Some(error.to_string());
                Ok(0)
            }
        }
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
