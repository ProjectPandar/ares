//! Metadata XML helpers for the published writer comparison.

pub(super) fn metadata_name(element: &quick_xml::events::BytesStart<'_>) -> String {
    element
        .attributes()
        .flatten()
        .find_map(|attribute| {
            (attribute.key.as_ref() == b"name")
                .then(|| String::from_utf8(attribute.value.into_owned()).unwrap())
        })
        .unwrap_or_default()
}

pub(super) fn push_reference(value: &mut String, reference: &quick_xml::events::BytesRef<'_>) {
    let name = reference.decode().unwrap();
    if let Some(resolved) = quick_xml::escape::resolve_xml_entity(&name) {
        value.push_str(resolved);
        return;
    }
    let code = name.strip_prefix('#').and_then(|number| {
        number.strip_prefix('x').map_or_else(
            || number.parse().ok(),
            |hex| u32::from_str_radix(hex, 16).ok(),
        )
    });
    if let Some(character) = code.and_then(char::from_u32) {
        value.push(character);
    }
}
