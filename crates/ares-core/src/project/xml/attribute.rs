use quick_xml::{
    events::{BytesStart, attributes::Attribute},
    name::QName,
};

use super::XmlRole;

pub(super) fn literal_view<'a>(role: XmlRole, element: &'a BytesStart<'_>) -> BytesStart<'a> {
    if role != XmlRole::LayerConfigRanges && !element.contains(&b':') {
        return element.borrow();
    }
    let mut selected = element.to_owned();
    selected.clear_attributes();
    for attribute in element.attributes() {
        let attribute = attribute.expect("attributes were validated before field selection");
        let name = attribute.key.as_ref();
        // Strict layer-range wires reject unknown elements, not unconsumed attributes.
        if role == XmlRole::LayerConfigRanges
            && !matches!(
                (element.name().as_ref(), name),
                (b"object", b"id") | (b"range", b"min_z" | b"max_z") | (b"option", b"opt_key")
            )
        {
            continue;
        }
        if role == XmlRole::Model
            && matches!(element.name().as_ref(), b"component" | b"item")
            && name == b"p:path"
        {
            // Serde preserves xml:* names but strips other prefixes. Input xml:path is ignored.
            selected.push_attribute(Attribute {
                key: QName(b"xml:path"),
                value: attribute.value,
            });
        } else if name == b"xmlns" || name.starts_with(b"xmlns:") || !name.contains(&b':') {
            selected.push_attribute(attribute);
        }
    }
    selected
}

// XML 1.0 [4]/[4a]/[5]: non-namespace-aware Expat validates the complete Name.
pub(super) fn is_xml_name(name: &str) -> bool {
    let mut characters = name.chars();
    characters.next().is_some_and(is_name_start)
        && characters.all(|character| {
            is_name_start(character)
                || character.is_ascii_digit()
                || matches!(
                    character,
                    '-' | '.' | '\u{B7}' | '\u{300}'..='\u{36F}' | '\u{203F}'..='\u{2040}'
                )
        })
}

fn is_name_start(character: char) -> bool {
    character.is_ascii_alphabetic()
        || matches!(
            character,
            ':' | '_'
                | '\u{C0}'..='\u{D6}'
                | '\u{D8}'..='\u{F6}'
                | '\u{F8}'..='\u{2FF}'
                | '\u{370}'..='\u{37D}'
                | '\u{37F}'..='\u{1FFF}'
                | '\u{200C}'..='\u{200D}'
                | '\u{2070}'..='\u{218F}'
                | '\u{2C00}'..='\u{2FEF}'
                | '\u{3001}'..='\u{D7FF}'
                | '\u{F900}'..='\u{FDCF}'
                | '\u{FDF0}'..='\u{FFFD}'
                | '\u{10000}'..='\u{EFFFF}'
        )
}
