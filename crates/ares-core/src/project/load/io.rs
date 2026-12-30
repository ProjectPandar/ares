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
