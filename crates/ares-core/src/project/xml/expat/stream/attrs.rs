//! Reusable normalized attribute storage for the streaming XML reader.

use std::collections::BTreeMap;

use super::super::super::{
    XmlRole,
    expat::{
        entities::{Entities, expand_attribute, record_expansion},
        validate::validate_attribute_name,
    },
    model::ObjectBackup,
};

#[derive(Clone, Copy)]
struct AttrRange {
    raw_start: usize,
    raw_end: usize,
    out_start: usize,
    out_end: usize,
    value_start: usize,
    value_end: usize,
    keep: bool,
}

#[derive(Default)]
pub(crate) struct XmlAttrs {
    bytes: Vec<u8>,
    ranges: Vec<AttrRange>,
}

impl XmlAttrs {
    pub(super) fn clear(&mut self) {
        self.bytes.clear();
        self.ranges.clear();
    }

    pub(super) fn contains_raw(&self, name: &[u8]) -> bool {
        self.ranges
            .iter()
            .any(|range| &self.bytes[range.raw_start..range.raw_end] == name)
    }

    pub(crate) fn get(&self, name: &[u8]) -> Option<&[u8]> {
        self.ranges
            .iter()
            .find(|range| range.keep && &self.bytes[range.out_start..range.out_end] == name)
            .map(|range| &self.bytes[range.value_start..range.value_end])
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = (&[u8], &[u8])> {
        self.ranges.iter().filter(|range| range.keep).map(|range| {
            (
                &self.bytes[range.out_start..range.out_end],
                &self.bytes[range.value_start..range.value_end],
            )
        })
    }
}

fn attribute_name<'n>(role: XmlRole, element_name: &[u8], name: &'n [u8]) -> Option<&'n [u8]> {
    if role == XmlRole::Model && matches!(element_name, b"component" | b"item") && name == b"p:path"
    {
        return Some(b"xml:path");
    }
    if name == b"xmlns" || name.starts_with(b"xmlns:") || !name.contains(&b':') {
        Some(name)
    } else {
        None
    }
}

pub(super) struct AttributeState<'a, 'b> {
    pub(super) role: XmlRole,
    pub(super) backup_ids: Option<&'b mut BTreeMap<u32, i32>>,
    pub(super) capture: bool,
    pub(super) entities: &'a Entities,
    pub(super) expanded_bytes: &'a mut usize,
    pub(super) direct_bytes: usize,
}

pub(super) fn collect_attributes(
    attrs: &mut XmlAttrs,
    element: &quick_xml::events::BytesStart<'_>,
    element_name: &[u8],
    state: &mut AttributeState<'_, '_>,
) -> Result<(), String> {
    let mut object_backup = state.capture.then(ObjectBackup::default);
    attrs.clear();
    let mut attributes = element.attributes();
    attributes.with_checks(false);
    for attribute in attributes {
        let attribute = attribute.map_err(|error| error.to_string())?;
        let name = attribute.key.as_ref();
        validate_attribute_name(name)?;
        if attrs.contains_raw(name) {
            return Err("duplicate attribute".to_owned());
        }
        let value = attribute.value.as_ref();
        if value.contains(&b'<') {
            return Err("less-than in attribute value".to_owned());
        }
        let raw_start = attrs.bytes.len();
        attrs.bytes.extend_from_slice(name);
        let raw_end = attrs.bytes.len();
        let value_start = attrs.bytes.len();
        if value
            .iter()
            .any(|byte| matches!(byte, b'&' | b'\t' | b'\n' | b'\r'))
        {
            let expanded = expand_attribute(
                value,
                state.entities,
                state.expanded_bytes,
                state.direct_bytes,
            )?;
            attrs.bytes.extend_from_slice(&expanded);
        } else {
            record_expansion(value.len(), state.expanded_bytes, state.direct_bytes)?;
            attrs.bytes.extend_from_slice(value);
        }
        let value_end = attrs.bytes.len();
        let (out_start, out_end, keep) =
            if let Some(output_name) = attribute_name(state.role, element_name, name) {
                if output_name == name {
                    (raw_start, raw_end, true)
                } else {
                    let start = attrs.bytes.len();
                    attrs.bytes.extend_from_slice(output_name);
                    (start, attrs.bytes.len(), true)
                }
            } else {
                (raw_start, raw_end, false)
            };
        if let Some(backup) = &mut object_backup {
            backup.attribute(
                name,
                &String::from_utf8_lossy(&attrs.bytes[value_start..value_end]),
            );
        }
        attrs.ranges.push(AttrRange {
            raw_start,
            raw_end,
            out_start,
            out_end,
            value_start,
            value_end,
            keep,
        });
    }
    if let (Some(backup), Some(ids)) = (object_backup, state.backup_ids.as_deref_mut())
        && let Some((id, backup_id)) = backup.finish()
    {
        ids.insert(id, backup_id);
    }
    Ok(())
}
