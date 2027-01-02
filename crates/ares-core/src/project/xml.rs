use std::borrow::Cow;
use std::collections::BTreeMap;

use quick_xml::NsReader;
use serde::de::DeserializeOwned;

use crate::SliceError;

use super::model_xml::{Mesh, ModelDocument};

mod attribute;
mod element;
mod encoding;
mod expat;
mod model;
mod role;

pub(crate) use attribute::is_xml_name;
pub(crate) use role::XmlRole;

const EXPAT_BUFFER_LIMIT: usize = i32::MAX as usize;

pub(crate) fn deserialize_xml<T: DeserializeOwned>(
    input: &[u8],
    role: XmlRole,
) -> Result<T, SliceError> {
    deserialize_with_backup_ids(input, role, None)
}

pub(super) fn deserialize_root_model(
    input: &[u8],
    backup_ids: &mut BTreeMap<u32, i32>,
) -> Result<ModelDocument, SliceError> {
    let (normalized, meshes) = normalize_model_checked(input, XmlRole::Model, Some(backup_ids))?;
    let mut document = deserialize_normalized::<ModelDocument>(&normalized, XmlRole::Model)?;
    attach_meshes(&mut document, meshes)?;
    Ok(document)
}

pub(super) fn deserialize_resource_model(
    input: &[u8],
) -> Result<ModelDocument<Option<serde::de::IgnoredAny>>, SliceError> {
    let (normalized, meshes) = normalize_model_checked(input, XmlRole::Model, None)?;
    let mut document = deserialize_normalized::<ModelDocument<Option<serde::de::IgnoredAny>>>(
        &normalized,
        XmlRole::Model,
    )?;
    attach_meshes(&mut document, meshes)?;
    Ok(document)
}

fn attach_meshes<B>(doc: &mut ModelDocument<B>, meshes: Vec<Mesh>) -> Result<(), SliceError> {
    let mut meshes = meshes.into_iter();
    for object in &mut doc.resources.objects {
        let Some(mesh) = &mut object.mesh else {
            continue;
        };
        *mesh = meshes
            .next()
            .ok_or_else(|| invalid_xml(XmlRole::Model, "mesh count mismatch"))?;
    }
    if meshes.next().is_some() {
        return Err(invalid_xml(XmlRole::Model, "mesh count mismatch"));
    }
    Ok(())
}

fn normalize_checked<'a>(
    input: &'a [u8],
    role: XmlRole,
    backup_ids: Option<&mut BTreeMap<u32, i32>>,
) -> Result<Cow<'a, [u8]>, SliceError> {
    if role.uses_expat_buffer() && input.len() > EXPAT_BUFFER_LIMIT {
        return Err(invalid_xml(
            role,
            format_args!("document exceeds {EXPAT_BUFFER_LIMIT} bytes"),
        ));
    }
    expat::normalize(input, role, backup_ids).map_err(|error| invalid_xml(role, error))
}

fn normalize_model_checked<'a>(
    input: &'a [u8],
    role: XmlRole,
    backup_ids: Option<&mut BTreeMap<u32, i32>>,
) -> Result<(Cow<'a, [u8]>, Vec<Mesh>), SliceError> {
    if role.uses_expat_buffer() && input.len() > EXPAT_BUFFER_LIMIT {
        return Err(invalid_xml(
            role,
            format_args!("document exceeds {EXPAT_BUFFER_LIMIT} bytes"),
        ));
    }
    expat::normalize_with_meshes(input, role, backup_ids).map_err(|error| invalid_xml(role, error))
}

fn deserialize_normalized<T: DeserializeOwned>(
    normalized: &[u8],
    role: XmlRole,
) -> Result<T, SliceError> {
    let mut deserializer = quick_xml::de::Deserializer::borrowing(configured_reader(normalized));
    T::deserialize(&mut deserializer).map_err(|error| invalid_xml(role, error))
}

fn deserialize_with_backup_ids<T: DeserializeOwned>(
    input: &[u8],
    role: XmlRole,
    backup_ids: Option<&mut BTreeMap<u32, i32>>,
) -> Result<T, SliceError> {
    let normalized = normalize_checked(input, role, backup_ids)?;
    deserialize_normalized::<T>(&normalized, role)
}

/// Whether a triangle of the model carries painting that the reader does not keep.
pub(crate) fn has_unread_paint(input: &[u8]) -> Result<bool, SliceError> {
    let (_, meshes) = normalize_model_checked(input, XmlRole::Model, None)?;
    Ok(meshes.iter().any(|mesh| mesh.unread_paint))
}

pub(crate) fn normalize_xml<'a>(
    input: &'a [u8],
    role: XmlRole,
) -> Result<Cow<'a, [u8]>, SliceError> {
    expat::normalize(input, role, None).map_err(|error| invalid_xml(role, error))
}

pub(crate) fn normalize_xml_tolerant(input: &[u8], role: XmlRole) -> Vec<u8> {
    expat::normalize_tolerant(input, role)
}
pub(super) fn configured_reader(input: &[u8]) -> NsReader<&[u8]> {
    let mut reader = NsReader::from_reader(input);
    reader.config_mut().enable_all_checks(true);
    reader
        .resolver_mut()
        .set_max_declarations_per_element(usize::MAX);
    reader
}

fn invalid_xml(role: XmlRole, reason: impl std::fmt::Display) -> SliceError {
    SliceError::InvalidInput(format!("invalid project {} XML: {reason}", role.name()))
}
