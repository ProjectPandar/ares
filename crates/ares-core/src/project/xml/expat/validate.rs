use super::super::attribute;

pub(super) struct Frame {
    pub(super) keep: bool,
    pub(super) name: Vec<u8>,
    pub(super) object_id: Option<u32>,
}

#[derive(Default)]
pub(super) struct ElementOrder {
    pub(super) object_id: Option<u32>,
    pub(super) item_object_id: Option<u32>,
    pub(super) item_has_path: bool,
}

pub(super) fn validate_name(name: &[u8]) -> Result<(), String> {
    let name = std::str::from_utf8(name).map_err(|error| error.to_string())?;
    if !attribute::is_xml_name(name) {
        return Err("invalid XML name".to_owned());
    }
    Ok(())
}

pub(super) fn validate_attribute_name(name: &[u8]) -> Result<(), String> {
    let name = std::str::from_utf8(name).map_err(|error| error.to_string())?;
    if !attribute::is_xml_name(name) {
        return Err("invalid attribute name".to_owned());
    }
    Ok(())
}

pub(super) fn record_order(
    element_name: &[u8],
    name: &[u8],
    value: &[u8],
    order: &mut ElementOrder,
) {
    let parsed = || {
        std::str::from_utf8(value)
            .ok()
            .and_then(|text| text.trim().parse::<u32>().ok())
    };
    match (element_name, name) {
        (b"object", b"id") => order.object_id = parsed(),
        (b"item", b"objectid") => order.item_object_id = Some(parsed().unwrap_or(0)),
        (b"item", b"xml:path" | b"p:path") => order.item_has_path = true,
        _ => {}
    }
}
