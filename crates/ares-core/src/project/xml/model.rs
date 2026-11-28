use quick_xml::name::ResolveResult;

use crate::SliceError;

use super::super::model_xml::{MATERIAL_NAMESPACE, PRODUCTION_NAMESPACE};

const XML_NAMESPACE: &[u8] = b"http://www.w3.org/XML/1998/namespace";

#[derive(Default)]
pub(super) struct ObjectBackup {
    id: Option<u32>,
    uppercase_seen: bool,
    backup_id: Option<i32>,
}

impl ObjectBackup {
    pub(super) fn attribute(&mut self, name: &[u8], value: &str) {
        // bbs_3mf.cpp:3811–3815 reads the literal production attribute names.
        match name {
            b"id" => self.id = value.parse().ok(),
            b"p:UUID" if !value.is_empty() => {
                self.uppercase_seen = true;
                self.backup_id = parse_backup_id(value);
            }
            b"p:uuid" if !self.uppercase_seen => self.backup_id = parse_backup_id(value),
            _ => {}
        }
    }

    pub(super) fn finish(self) -> Option<(u32, i32)> {
        self.id.zip(self.backup_id)
    }
}

fn parse_backup_id(uuid: &str) -> Option<i32> {
    if !uuid.ends_with("-61cb-4c03-9d28-80fed5dfa1dc") {
        return None;
    }
    // bbs_3mf.cpp:4401–4406 extracts std::hex from the entire UUID: skip
    // whitespace, accept a sign and 0x, then consume the initial hex digits.
    let text = uuid.trim_start_matches([' ', '\t', '\n', '\x0b', '\x0c', '\r']);
    let (sign, digits) = match text.as_bytes().first() {
        Some(b'-') => (-1, &text[1..]),
        Some(b'+') => (1, &text[1..]),
        _ => (1, text),
    };
    let digits = digits
        .strip_prefix("0x")
        .or_else(|| digits.strip_prefix("0X"))
        .unwrap_or(digits);
    let end = digits
        .bytes()
        .position(|byte| !byte.is_ascii_hexdigit())
        .unwrap_or(digits.len());
    let magnitude = i64::from_str_radix(&digits[..end], 16).ok()?;
    i32::try_from(sign * magnitude).ok()
}

pub(super) fn validate_attribute_namespace(
    element_name: &[u8],
    local_name: &[u8],
    namespace: &ResolveResult<'_>,
) -> Result<(), SliceError> {
    let production_attribute = matches!(local_name, b"path" | b"UUID" | b"uuid");
    let language_attribute = local_name == b"lang";
    let core_attribute = matches!(
        local_name,
        b"unit"
            | b"requiredextensions"
            | b"name"
            | b"id"
            | b"type"
            | b"objectid"
            | b"transform"
            | b"x"
            | b"y"
            | b"z"
            | b"v1"
            | b"v2"
            | b"v3"
            | b"paint_supports"
            | b"paint_color"
            | b"paint_fuzzy_skin"
            | b"printable"
            | b"auto_drop"
            | b"pid"
            | b"pindex"
            | b"color"
    ) || (element_name == b"triangle"
        && matches!(local_name, b"face_property" | b"paint_seam"));
    let valid = if production_attribute {
        matches!(namespace, ResolveResult::Bound(value) if value.as_ref() == PRODUCTION_NAMESPACE.as_bytes())
    } else if language_attribute {
        matches!(namespace, ResolveResult::Bound(value) if value.as_ref() == XML_NAMESPACE)
    } else if core_attribute {
        matches!(namespace, ResolveResult::Unbound)
    } else {
        false
    };
    if valid {
        Ok(())
    } else {
        Err(invalid(
            "attribute namespace does not match its 3MF meaning",
        ))
    }
}

pub(super) fn validate_required_extensions(
    required_extensions: Option<&str>,
    namespace_bindings: &[(Vec<u8>, String)],
) -> Result<(), SliceError> {
    let mut resolved_namespaces = Vec::new();
    for extension in required_extensions
        .unwrap_or_default()
        .split_ascii_whitespace()
    {
        let binding = namespace_bindings
            .iter()
            .find(|(prefix, _)| prefix.as_slice() == extension.as_bytes())
            .map(|(_, namespace)| namespace.as_str());
        let Some(namespace) = binding else {
            return Err(invalid("unsupported required extension"));
        };
        if !matches!(namespace, PRODUCTION_NAMESPACE | MATERIAL_NAMESPACE)
            || resolved_namespaces.contains(&namespace)
        {
            return Err(invalid("unsupported required extension"));
        }
        resolved_namespaces.push(namespace);
    }
    Ok(())
}

fn invalid(reason: impl std::fmt::Display) -> SliceError {
    SliceError::InvalidInput(format!("invalid project model XML: {reason}"))
}
