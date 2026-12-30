use std::borrow::Cow;
use std::collections::BTreeMap;

use quick_xml::NsReader;
use serde::de::DeserializeOwned;

use crate::SliceError;

mod attribute;
mod element;
mod encoding;
pub(crate) mod expat;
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

fn deserialize_with_backup_ids<T: DeserializeOwned>(
    input: &[u8],
    role: XmlRole,
    backup_ids: Option<&mut BTreeMap<u32, i32>>,
) -> Result<T, SliceError> {
    if role.uses_expat_buffer() && input.len() > EXPAT_BUFFER_LIMIT {
        return Err(invalid_xml(
            role,
            format_args!("document exceeds {EXPAT_BUFFER_LIMIT} bytes"),
        ));
    }
    let normalized =
        expat::normalize(input, role, backup_ids).map_err(|error| invalid_xml(role, error))?;
    let mut deserializer =
        quick_xml::de::Deserializer::borrowing(configured_reader(normalized.as_ref()));
    T::deserialize(&mut deserializer).map_err(|error| invalid_xml(role, error))
}

pub(crate) fn normalize_xml<'a>(
    input: &'a [u8],
    role: XmlRole,
) -> Result<Cow<'a, [u8]>, SliceError> {
    expat::normalize(input, role, None).map_err(|error| invalid_xml(role, error))
}

pub(crate) fn deserialize_normalized<T: DeserializeOwned>(
    input: &[u8],
    role: XmlRole,
) -> Result<T, SliceError> {
    let mut deserializer = quick_xml::de::Deserializer::borrowing(configured_reader(input));
    T::deserialize(&mut deserializer).map_err(|error| invalid_xml(role, error))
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

pub(crate) fn invalid_xml(role: XmlRole, reason: impl std::fmt::Display) -> SliceError {
    SliceError::InvalidInput(format!("invalid project {} XML: {reason}", role.name()))
}
