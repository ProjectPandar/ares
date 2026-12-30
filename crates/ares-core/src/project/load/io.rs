use super::super::{
    PackagePath, ProjectArchive,
    xml::{XmlRole, deserialize_xml},
};
use crate::SliceError;

pub(in crate::project) fn read_optional(
    archive: &mut ProjectArchive<'_>,
    path: &str,
) -> Result<Option<Vec<u8>>, SliceError> {
    for index in archive.matching_entries(path) {
        if let Ok(bytes) = archive.read_index(index) {
            return Ok(Some(bytes));
        }
    }
    Ok(None)
}

/// `_extract_xml_from_archive`, `_extract_filament_sequence_from_archive`
/// (`bbs_3mf.cpp:2636,3509`) read the entry their name leads to.
pub(super) fn read_located(archive: &mut ProjectArchive<'_>, path: &str) -> Option<Vec<u8>> {
    archive
        .matching_entries(path)
        .into_iter()
        .find_map(|index| archive.read_located(index).ok())
}

pub(super) fn read(archive: &mut ProjectArchive<'_>, path: &str) -> Result<Vec<u8>, SliceError> {
    archive.read(&PackagePath::entry(path.as_bytes()))
}

pub(super) fn read_xml<T: serde::de::DeserializeOwned>(
    archive: &mut ProjectArchive<'_>,
    path: &str,
    role: XmlRole,
) -> Result<T, SliceError> {
    deserialize_xml(&read(archive, path)?, role)
}
