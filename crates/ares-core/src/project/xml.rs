use std::collections::BTreeMap;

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
mod model;
mod role;

pub(crate) use role::{JsonRole, XmlRole};

const MAX_DOCUMENT_SIZE: usize = 64 * 1024 * 1024;
const MAX_DEPTH: usize = 256;
const MAX_ATTRIBUTES: usize = 1_024;
const MAX_DECODED_TEXT: usize = 64 * 1024 * 1024;

#[derive(Clone, Copy)]
struct XmlLimits {
    document_size: usize,
    decoded_text: usize,
}

impl XmlLimits {
    const PROJECT: Self = Self {
        document_size: MAX_DOCUMENT_SIZE,
        decoded_text: MAX_DECODED_TEXT,
    };
}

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
    validate_xml(input, role, XmlLimits::PROJECT, backup_ids)?;
    let mut deserializer = quick_xml::de::Deserializer::borrowing(configured_reader(input));
    T::deserialize(&mut deserializer).map_err(|error| invalid_xml(role, error))
}

pub(crate) fn deserialize_json<T: DeserializeOwned>(
    input: &[u8],
    role: JsonRole,
) -> Result<T, SliceError> {
    if input.len() > MAX_DOCUMENT_SIZE {
        return Err(SliceError::InvalidInput(format!(
            "invalid project {} JSON: document exceeds {MAX_DOCUMENT_SIZE} bytes",
            role.name()
        )));
    }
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

fn validate_xml(
    input: &[u8],
    role: XmlRole,
    limits: XmlLimits,
    mut backup_ids: Option<&mut BTreeMap<u32, i32>>,
) -> Result<(), SliceError> {
    if input.len() > limits.document_size {
        return Err(invalid_xml(
            role,
            format_args!("document exceeds {} bytes", limits.document_size),
        ));
    }

    let mut reader = configured_reader(input);
    let mut depth = 0usize;
    let mut decoded_text = DecodedText::new(limits.decoded_text);
    let mut root_seen = false;
    let mut root_closed = false;
    let mut declaration_seen = false;
    let mut version = XmlVersion::Implicit1_0;
    let mut in_resources = false;
    let capture_backup_id = |in_resources, depth, element: &BytesStart<'_>| {
        in_resources && depth == 2 && element.name().as_ref() == b"object"
    };

    loop {
        let (namespace, event) = reader
            .read_resolved_event()
            .map_err(|error| invalid_xml(role, error))?;
        match event {
            Event::Start(element) => {
                if depth == 0 {
                    begin_root(role, &namespace, &element, &mut root_seen, root_closed)?;
                } else {
                    element::validate(role, element.local_name().as_ref(), &namespace)?;
                }
                let ids = backup_ids
                    .as_deref_mut()
                    .filter(|_| capture_backup_id(in_resources, depth, &element));
                validate_attributes(role, (&reader, &element), version, &mut decoded_text, ids)?;
                if depth == 1 {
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
                if depth == 0 {
                    begin_root(role, &namespace, &element, &mut root_seen, root_closed)?;
                    root_closed = true;
                } else {
                    element::validate(role, element.local_name().as_ref(), &namespace)?;
                }
                let ids = backup_ids
                    .as_deref_mut()
                    .filter(|_| capture_backup_id(in_resources, depth, &element));
                validate_attributes(role, (&reader, &element), version, &mut decoded_text, ids)?;
            }
            Event::End(_) => {
                depth = depth
                    .checked_sub(1)
                    .ok_or_else(|| invalid_xml(role, "unmatched closing element"))?;
                if depth == 0 {
                    root_closed = true;
                } else if depth == 1 {
                    in_resources = false;
                }
            }
            Event::Text(text) => {
                let literal = text.decode().map_err(|error| invalid_xml(role, error))?;
                validate_literal_characters(role, &literal, version)?;
                let text = text
                    .xml_content(version)
                    .map_err(|error| invalid_xml(role, error))?;
                decoded_text.add(role, text.len())?;
            }
            Event::CData(text) => {
                let literal = text.decode().map_err(|error| invalid_xml(role, error))?;
                validate_literal_characters(role, &literal, version)?;
                let text = text
                    .xml_content(version)
                    .map_err(|error| invalid_xml(role, error))?;
                decoded_text.add(role, text.len())?;
            }
            Event::GeneralRef(reference) => {
                let len = match reference
                    .resolve_char_ref()
                    .map_err(|error| invalid_xml(role, error))?
                {
                    Some(character) => {
                        validate_referenced_character(role, character, version)?;
                        character.len_utf8()
                    }
                    None if is_predefined_reference(&reference) => 1,
                    None => return Err(invalid_xml(role, "general entity reference is forbidden")),
                };
                decoded_text.add(role, len)?;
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
    }

    if !root_seen || !root_closed || depth != 0 {
        return Err(invalid_xml(role, "missing or unclosed root element"));
    }
    Ok(())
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

fn validate_attributes(
    role: XmlRole,
    (reader, element): (&NsReader<&[u8]>, &BytesStart<'_>),
    version: XmlVersion,
    decoded_text: &mut DecodedText,
    backup_ids: Option<&mut BTreeMap<u32, i32>>,
) -> Result<(), SliceError> {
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
        let (namespace, local_name) = reader.resolver().resolve_attribute(attribute.key);
        if matches!(namespace, ResolveResult::Unknown(_)) {
            return Err(invalid_xml(role, "attribute uses an unresolved namespace"));
        }
        attribute::validate(
            role,
            element.local_name().as_ref(),
            attribute.key.as_ref(),
            local_name.as_ref(),
            &namespace,
        )?;
        let literal = reader
            .decoder()
            .decode(attribute.value.as_ref())
            .map_err(|error| invalid_xml(role, error))?;
        validate_literal_characters(role, &literal, version)?;
        let value = attribute
            .decoded_and_normalized_value(version, reader.decoder())
            .map_err(|error| invalid_xml(role, error))?;
        validate_legal_characters(role, &value, version)?;
        decoded_text.add(role, value.len())?;
        if let Some(object_backup) = &mut object_backup {
            object_backup.attribute(attribute.key.as_ref(), &value);
        }
        if role == XmlRole::Model && attribute.key.as_ref() == b"requiredextensions" {
            required_extensions = Some(value.into_owned());
        } else if role == XmlRole::Model
            && let Some(prefix) = attribute.key.as_ref().strip_prefix(b"xmlns:")
        {
            namespace_bindings.push((prefix.to_vec(), value.into_owned()));
        }
    }
    if role == XmlRole::Model && element.local_name().as_ref() == b"model" {
        model::validate_required_extensions(required_extensions.as_deref(), &namespace_bindings)?;
    }
    if let Some(ids) = backup_ids
        && let Some((id, backup_id)) = object_backup.and_then(model::ObjectBackup::finish)
    {
        ids.insert(id, backup_id);
    }
    Ok(())
}

struct DecodedText {
    total: usize,
    limit: usize,
}

impl DecodedText {
    fn new(limit: usize) -> Self {
        Self { total: 0, limit }
    }

    fn add(&mut self, role: XmlRole, len: usize) -> Result<(), SliceError> {
        self.total = self
            .total
            .checked_add(len)
            .ok_or_else(|| invalid_xml(role, "decoded text length overflows"))?;
        if self.total > self.limit {
            return Err(invalid_xml(
                role,
                format_args!("decoded text exceeds {} bytes", self.limit),
            ));
        }
        Ok(())
    }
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
