use std::{borrow::Cow, collections::BTreeMap};

use quick_xml::{
    NsReader, XmlVersion,
    events::{BytesStart, Event},
    name::ResolveResult,
};
use serde::de::DeserializeOwned;

use crate::SliceError;

use super::model_xml::ModelDocument;
use super::xml_characters::{is_legal_character, is_xml11_restricted};

mod attribute;
mod element;
mod ignore;
mod model;
mod role;

pub(crate) use role::{JsonRole, XmlRole};

const EXPAT_BUFFER_LIMIT: usize = i32::MAX as usize;
const MAX_DEPTH: usize = 256;
const MAX_ATTRIBUTES: usize = 1_024;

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
    deserialize_with_backup_ids(input, XmlRole::Model, Some(backup_ids))
}

fn deserialize_with_backup_ids<T: DeserializeOwned>(
    input: &[u8],
    role: XmlRole,
    backup_ids: Option<&mut BTreeMap<u32, i32>>,
) -> Result<T, SliceError> {
    let validated = validate_xml(input, role, backup_ids)?;
    let mut deserializer = quick_xml::de::Deserializer::borrowing(configured_reader(&validated));
    T::deserialize(&mut deserializer).map_err(|error| invalid_xml(role, error))
}

pub(crate) fn deserialize_json<T: DeserializeOwned>(
    input: &[u8],
    role: JsonRole,
) -> Result<T, SliceError> {
    serde_json::from_slice(input).map_err(|error| {
        SliceError::InvalidInput(format!("invalid project {} JSON: {error}", role.name()))
    })
}

pub(super) fn configured_reader(input: &[u8]) -> NsReader<&[u8]> {
    let mut reader = NsReader::from_reader(input);
    reader.config_mut().enable_all_checks(true);
    reader
        .resolver_mut()
        .set_max_declarations_per_element(MAX_ATTRIBUTES);
    reader
}

fn validate_xml<'a>(
    input: &'a [u8],
    role: XmlRole,
    mut backup_ids: Option<&mut BTreeMap<u32, i32>>,
) -> Result<Cow<'a, [u8]>, SliceError> {
    if role.uses_expat_buffer() && input.len() > EXPAT_BUFFER_LIMIT {
        return Err(invalid_xml(
            role,
            format_args!("document exceeds {EXPAT_BUFFER_LIMIT} bytes"),
        ));
    }

    let mut reader = configured_reader(input);
    let mut rewrite = ignore::Rewrite::new(input, role);
    let mut depth = 0usize;
    let mut skipped = ignore::Ignored::default();
    let mut root_seen = false;
    let mut root_closed = false;
    let mut declaration_seen = false;
    let mut version = XmlVersion::Implicit1_0;
    let mut in_resources = false;
    let capture_backup_id = |in_resources, depth, element: &BytesStart<'_>| {
        in_resources && depth == 2 && element.name().as_ref() == b"object"
    };

    loop {
        let prev_pos = reader.buffer_position() as usize;
        let (namespace, event) = reader
            .read_resolved_event()
            .map_err(|error| invalid_xml(role, error))?;
        let was_ignoring = skipped.active();
        let mut drop_event = was_ignoring;
        let mut needs_rewrite = false;
        match event.borrow() {
            Event::Start(element) => {
                let ignored = skipped.start(role, depth, &element, &namespace);
                if depth == 0 {
                    begin_root(role, &namespace, &element, &mut root_seen, root_closed)?;
                } else if !ignored {
                    element::validate(role, element.local_name().as_ref(), &namespace)?;
                }
                if ignored {
                    validate_attributes(role, (&reader, &element), version, None, false)?;
                    drop_event = true;
                } else {
                    let ids = backup_ids
                        .as_deref_mut()
                        .filter(|_| capture_backup_id(in_resources, depth, &element));
                    needs_rewrite =
                        validate_attributes(role, (&reader, &element), version, ids, true)?;
                }
                if depth == 1 && !ignored {
                    in_resources = element.name().as_ref() == b"resources";
                }
                depth = depth
                    .checked_add(1)
                    .ok_or_else(|| invalid_xml(role, "element depth overflows"))?;
                if depth > MAX_DEPTH {
                    return Err(invalid_xml(
                        role,
                        format_args!("element depth exceeds {MAX_DEPTH}"),
                    ));
                }
            }
            Event::Empty(element) => {
                let ignored = skipped.empty(role, depth, &element, &namespace);
                if depth == 0 {
                    begin_root(role, &namespace, &element, &mut root_seen, root_closed)?;
                    root_closed = true;
                } else if !ignored {
                    element::validate(role, element.local_name().as_ref(), &namespace)?;
                }
                if ignored {
                    validate_attributes(role, (&reader, &element), version, None, false)?;
                    drop_event = true;
                } else {
                    let ids = backup_ids
                        .as_deref_mut()
                        .filter(|_| capture_backup_id(in_resources, depth, &element));
                    needs_rewrite =
                        validate_attributes(role, (&reader, &element), version, ids, true)?;
                }
            }
            Event::End(_) => {
                depth = depth
                    .checked_sub(1)
                    .ok_or_else(|| invalid_xml(role, "unmatched closing element"))?;
                if was_ignoring {
                    skipped.end();
                    drop_event = true;
                }
                if depth == 0 {
                    root_closed = true;
                } else if depth == 1 {
                    in_resources = false;
                }
            }
            Event::Text(text) => {
                if !is_clean_ascii_text(text.as_ref()) {
                    let literal = text.decode().map_err(|error| invalid_xml(role, error))?;
                    validate_literal_characters(role, &literal, version)?;
                }
            }
            Event::CData(text) => {
                if !is_clean_ascii_text(text.as_ref()) {
                    let literal = text.decode().map_err(|error| invalid_xml(role, error))?;
                    validate_literal_characters(role, &literal, version)?;
                }
            }
            Event::GeneralRef(reference) => {
                match reference
                    .resolve_char_ref()
                    .map_err(|error| invalid_xml(role, error))?
                {
                    Some(character) => validate_referenced_character(role, character, version)?,
                    None if is_predefined_reference(&reference) => {}
                    None => return Err(invalid_xml(role, "general entity reference is forbidden")),
                }
            }
            Event::DocType(_) => {
                return Err(invalid_xml(
                    role,
                    "document type declarations are forbidden",
                ));
            }
            Event::Decl(declaration) => {
                if declaration_seen || root_seen {
                    return Err(invalid_xml(role, "misplaced or repeated XML declaration"));
                }
                version = declaration
                    .xml_version()
                    .map_err(|error| invalid_xml(role, error))?;
                declaration_seen = true;
            }
            Event::Eof => break,
            Event::Comment(_) | Event::PI(_) => {}
        }
        if drop_event || needs_rewrite {
            rewrite.event(
                prev_pos..reader.buffer_position() as usize,
                match (drop_event, was_ignoring) {
                    (false, _) => ignore::Action::Rewrite,
                    (true, true) => ignore::Action::DropWithinIgnored,
                    (true, false) => ignore::Action::DropTag,
                },
                &event,
            );
        }
    }

    if !root_seen || !root_closed || depth != 0 || skipped.active() {
        return Err(invalid_xml(role, "missing or unclosed root element"));
    }
    Ok(rewrite.finish())
}

fn begin_root(
    role: XmlRole,
    namespace: &ResolveResult<'_>,
    element: &BytesStart<'_>,
    root_seen: &mut bool,
    root_closed: bool,
) -> Result<(), SliceError> {
    if *root_seen || root_closed {
        return Err(invalid_xml(role, "multiple root elements"));
    }
    if element.local_name().as_ref() != role.root() {
        return Err(invalid_xml(role, "unexpected root element"));
    }
    element::validate(role, element.local_name().as_ref(), namespace)?;
    *root_seen = true;
    Ok(())
}

#[inline]
fn is_fast_ascii_xml_name(bytes: &[u8]) -> bool {
    let Some((&first, rest)) = bytes.split_first() else {
        return false;
    };
    (first.is_ascii_alphabetic() || matches!(first, b'_' | b':'))
        && rest
            .iter()
            .all(|&b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b':' | b'-' | b'.'))
}

#[inline]
fn clean_ascii_attr_value(bytes: &[u8]) -> Option<&str> {
    if bytes.iter().all(|&b| matches!(b, 0x20..=0x7E) && b != b'&') {
        // All bytes are 0x20..=0x7E (7-bit ASCII), guaranteed valid UTF-8 and
        // unchanged by XML 1.0/1.1 CDATA attribute normalization.
        std::str::from_utf8(bytes).ok()
    } else {
        None
    }
}

#[inline]
fn is_clean_ascii_text(bytes: &[u8]) -> bool {
    bytes
        .iter()
        .all(|&b| matches!(b, b'\t' | b'\n' | b'\r' | 0x20..=0x7E))
}

fn validate_attributes(
    role: XmlRole,
    (reader, element): (&NsReader<&[u8]>, &BytesStart<'_>),
    version: XmlVersion,
    backup_ids: Option<&mut BTreeMap<u32, i32>>,
    validate_model_root: bool,
) -> Result<bool, SliceError> {
    let mut needs_rewrite = false;
    let mut required_extensions = None;
    let mut namespace_bindings = Vec::new();
    let mut object_backup = backup_ids.is_some().then(model::ObjectBackup::default);
    for (index, attribute) in element.attributes().enumerate() {
        if index >= MAX_ATTRIBUTES {
            return Err(invalid_xml(
                role,
                format_args!("element has more than {MAX_ATTRIBUTES} attributes"),
            ));
        }
        let attribute = attribute.map_err(|error| invalid_xml(role, error))?;
        let key_bytes = attribute.key.as_ref();
        if !is_fast_ascii_xml_name(key_bytes) {
            let name = reader
                .decoder()
                .decode(key_bytes)
                .map_err(|error| invalid_xml(role, error))?;
            if !attribute::is_xml_name(&name) {
                return Err(invalid_xml(role, "invalid attribute name"));
            }
        }
        if key_bytes.contains(&b':') && !key_bytes.starts_with(b"xmlns:") {
            needs_rewrite = true;
        }
        let value: Cow<'_, str> =
            if let Some(clean) = clean_ascii_attr_value(attribute.value.as_ref()) {
                Cow::Borrowed(clean)
            } else {
                let literal = reader
                    .decoder()
                    .decode(attribute.value.as_ref())
                    .map_err(|error| invalid_xml(role, error))?;
                validate_literal_characters(role, &literal, version)?;
                let decoded = attribute
                    .decoded_and_normalized_value(version, reader.decoder())
                    .map_err(|error| invalid_xml(role, error))?;
                validate_legal_characters(role, &decoded, version)?;
                decoded
            };
        if let Some(object_backup) = &mut object_backup {
            object_backup.attribute(key_bytes, &value);
        }
        if role == XmlRole::Model && key_bytes == b"requiredextensions" {
            required_extensions = Some(value.into_owned());
        } else if role == XmlRole::Model
            && let Some(prefix) = key_bytes.strip_prefix(b"xmlns:")
        {
            namespace_bindings.push((prefix.to_vec(), value.into_owned()));
        }
    }
    if validate_model_root && role == XmlRole::Model && element.local_name().as_ref() == b"model" {
        model::validate_required_extensions(required_extensions.as_deref(), &namespace_bindings)?;
    }
    if let Some(ids) = backup_ids
        && let Some((id, backup_id)) = object_backup.and_then(model::ObjectBackup::finish)
    {
        ids.insert(id, backup_id);
    }
    Ok(needs_rewrite)
}

fn is_predefined_reference(reference: &[u8]) -> bool {
    reference == b"lt"
        || reference == b"gt"
        || reference == b"amp"
        || reference == b"apos"
        || reference == b"quot"
}

fn validate_literal_characters(
    role: XmlRole,
    value: &str,
    version: XmlVersion,
) -> Result<(), SliceError> {
    if value.chars().all(|character| {
        is_legal_character(character, version)
            && (version != XmlVersion::Explicit1_1 || !is_xml11_restricted(character))
    }) {
        return Ok(());
    }
    Err(invalid_xml(role, "literal contains a forbidden character"))
}

fn validate_legal_characters(
    role: XmlRole,
    value: &str,
    version: XmlVersion,
) -> Result<(), SliceError> {
    if value
        .chars()
        .all(|character| is_legal_character(character, version))
    {
        return Ok(());
    }
    Err(invalid_xml(
        role,
        "character reference is not a legal XML character",
    ))
}

fn validate_referenced_character(
    role: XmlRole,
    character: char,
    version: XmlVersion,
) -> Result<(), SliceError> {
    if is_legal_character(character, version) {
        return Ok(());
    }
    Err(invalid_xml(
        role,
        "character reference is not a legal XML character",
    ))
}

fn invalid_xml(role: XmlRole, reason: impl std::fmt::Display) -> SliceError {
    SliceError::InvalidInput(format!("invalid project {} XML: {reason}", role.name()))
}
