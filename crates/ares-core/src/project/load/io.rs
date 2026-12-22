use super::super::{
    PackagePath, ProjectArchive,
    xml::{JsonRole, XmlRole, deserialize_json, deserialize_xml},
};
use crate::SliceError;

pub(in crate::project) fn read_optional(
    archive: &mut ProjectArchive<'_>,
    path: &str,
) -> Result<Option<Vec<u8>>, SliceError> {
    let path = PackagePath::entry(path.as_bytes())?;
    if archive.paths().any(|entry| entry == &path) {
        archive.read(&path).map(Some)
    } else {
        Ok(None)
    }
}

pub(super) fn read(archive: &mut ProjectArchive<'_>, path: &str) -> Result<Vec<u8>, SliceError> {
    archive.read(&PackagePath::entry(path.as_bytes())?)
}

pub(super) fn read_xml<T: serde::de::DeserializeOwned>(
    archive: &mut ProjectArchive<'_>,
    path: &str,
    role: XmlRole,
) -> Result<T, SliceError> {
    deserialize_xml(&read(archive, path)?, role)
}

pub(super) fn read_json<T: serde::de::DeserializeOwned>(
    archive: &mut ProjectArchive<'_>,
    path: &str,
    role: JsonRole,
) -> Result<T, SliceError> {
    deserialize_json(&read(archive, path)?, role)
}
