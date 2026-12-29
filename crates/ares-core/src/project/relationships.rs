use quick_xml::{Reader, events::Event};
use serde::Deserialize;

use crate::SliceError;

use super::PackagePath;

pub(crate) const MODEL_RELATIONSHIP_TYPE: &str =
    "http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel";
pub(crate) const THUMBNAIL_RELATIONSHIP_TYPE: &str =
    "http://schemas.openxmlformats.org/package/2006/relationships/metadata/thumbnail";
pub(crate) const COVER_THUMBNAIL_MIDDLE_RELATIONSHIP_TYPE: &str =
    "http://schemas.bambulab.com/package/2021/cover-thumbnail-middle";
pub(crate) const COVER_THUMBNAIL_SMALL_RELATIONSHIP_TYPE: &str =
    "http://schemas.bambulab.com/package/2021/cover-thumbnail-small";

pub(crate) fn is_model_relationship_type(relationship_type: &str) -> bool {
    relationship_type.starts_with("http://schemas.microsoft.com/3dmanufacturing/")
        && relationship_type.ends_with("3dmodel")
}

#[derive(Debug, Deserialize, PartialEq)]
#[serde(rename = "Relationships")]
pub(crate) struct Relationships {
    #[serde(rename = "Relationship", default)]
    pub relationships: Vec<Relationship>,
}

#[derive(Debug, Deserialize, PartialEq)]
pub(crate) struct Relationship {
    #[serde(rename = "@Target")]
    pub target: String,
    #[serde(rename = "@Id")]
    pub id: String,
    #[serde(rename = "@Type")]
    pub relationship_type: String,
}

impl Relationships {
    /// bbs_3mf.cpp:5160-5165,1967-1970: root cover thumbnails fill absent
    /// `Thumbnail_*` model metadata items.
    pub(crate) fn fill_cover_metadata(
        &self,
        items: &mut std::collections::BTreeMap<String, String>,
    ) {
        for (name, kind) in [
            ("Thumbnail_Small", "cover-thumbnail-small"),
            ("Thumbnail_Middle", "cover-thumbnail-middle"),
        ] {
            if let Some(cover) = self.relationships.iter().rfind(|relationship| {
                relationship
                    .relationship_type
                    .starts_with("http://schemas.bambulab.com/")
                    && relationship.relationship_type.ends_with(kind)
            }) && !cover.target.is_empty()
            {
                items
                    .entry(name.to_owned())
                    .or_insert_with(|| cover.target.clone());
            }
        }
    }

    pub(crate) fn resolve_required(
        &self,
        owner: &PackagePath,
        relationship_type: &str,
    ) -> Result<PackagePath, SliceError> {
        let mut matching = self.relationships.iter().filter(|relationship| {
            if relationship_type == MODEL_RELATIONSHIP_TYPE {
                is_model_relationship_type(&relationship.relationship_type)
            } else {
                relationship.relationship_type == relationship_type
            }
        });
        // `_handle_start_relationship` (`bbs_3mf.cpp:5155-5162`): the
        // first matching relationship sets the start part; later ones
        // are sub-model paths, not root-selection errors. Targets are
        // literal package member names after stripping one leading `/`.
        let relationship = matching.next().ok_or_else(|| {
            SliceError::InvalidInput(format!(
                "project relationships for {:?} are missing required type {relationship_type:?}",
                owner.as_str()
            ))
        })?;
        PackagePath::entry(relationship.target.as_bytes())
    }
}

/// Sub-model `.rels` extraction (`bbs_3mf.cpp:1866-1878`): the result of
/// `_extract_xml_from_archive` is ignored, so every relationship read before a
/// syntax error stays in the list.
pub(crate) fn parse_tolerant(input: &[u8]) -> Relationships {
    let normalized = super::xml::normalize_xml_tolerant(input, super::xml::XmlRole::Relationships);
    let mut reader = Reader::from_reader(normalized.as_slice());
    reader.config_mut().check_comments = true;
    let mut relationships = Vec::new();
    while let Ok(event) = reader.read_event() {
        match event {
            Event::Start(element) | Event::Empty(element) => {
                if !push_relationship(&element, &mut relationships) {
                    break;
                }
            }
            Event::GeneralRef(reference) => {
                if !valid_reference(reference.as_ref()) {
                    break;
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    Relationships { relationships }
}

fn push_relationship(
    element: &quick_xml::events::BytesStart<'_>,
    relationships: &mut Vec<Relationship>,
) -> bool {
    if !attributes_valid(element) {
        return false;
    }
    if element.name().as_ref() != b"Relationship" {
        return true;
    }
    let Some(relationship) = relationship_from(element) else {
        return false;
    };
    relationships.push(relationship);
    true
}

fn attributes_valid(element: &quick_xml::events::BytesStart<'_>) -> bool {
    let mut seen = std::collections::BTreeSet::new();
    let mut attributes = element.attributes();
    attributes.with_checks(false);
    for attribute in attributes {
        let Ok(attribute) = attribute else {
            return false;
        };
        let name = attribute.key.as_ref();
        if !std::str::from_utf8(name).is_ok_and(super::xml::is_xml_name)
            || !seen.insert(name.to_vec())
            || attribute.value.contains(&b'<')
        {
            return false;
        }
    }
    true
}

fn relationship_from(element: &quick_xml::events::BytesStart<'_>) -> Option<Relationship> {
    let (mut target, mut id, mut relationship_type) = (String::new(), String::new(), String::new());
    let mut attributes = element.attributes();
    attributes.with_checks(false);
    for attribute in attributes.flatten() {
        let raw = attribute.value.as_ref();
        let value = quick_xml::escape::unescape(&String::from_utf8_lossy(raw))
            .map(|value| value.into_owned())
            .unwrap_or_default();
        match attribute.key.as_ref() {
            b"Target" => target = value,
            b"Id" => id = value,
            b"Type" => relationship_type = value,
            _ => {}
        }
    }
    Some(Relationship {
        target,
        id,
        relationship_type,
    })
}

fn valid_reference(reference: &[u8]) -> bool {
    if matches!(reference, b"amp" | b"lt" | b"gt" | b"quot" | b"apos") {
        return true;
    }
    let Some(rest) = reference.strip_prefix(b"#") else {
        return false;
    };
    let (digits, radix) = if rest.starts_with(b"x") {
        (&rest[1..], 16)
    } else {
        (rest, 10)
    };
    let Ok(text) = std::str::from_utf8(digits) else {
        return false;
    };
    let Ok(code) = u32::from_str_radix(text, radix) else {
        return false;
    };
    matches!(
        code,
        0x9 | 0xA | 0xD | 0x20..=0xD7FF | 0xE000..=0xFFFD | 0x10000..=0x10FFFF
    )
}
