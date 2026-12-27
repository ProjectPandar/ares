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
