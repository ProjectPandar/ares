//! Complete printer preset dump (`Preset::save(nullptr)`, `Preset.cpp:765-838`;
//! `ConfigBase::save_to_json`, `Config.cpp:1557-1605`).

use crate::SliceError;
use crate::profiles::ProfileKind;
use crate::profiles::catalog::{Catalog, resolved_fields};
use crate::project::raw_settings::RawConfigValue;

const HOST_FIELDS: [&str; 7] = [
    "print_host",
    "print_host_webui",
    "printhost_apikey",
    "printhost_cafile",
    "printhost_user",
    "printhost_password",
    "printhost_port",
];

/// The printer member of `.orca_printer` / `Printer presets.zip`: every
/// resolved printer option except the seven host fields, serialized in the
/// native `save_to_json` shape with headers `from = User`, bare `name` and
/// normalized `version`.
pub(super) fn complete_document(catalog: &Catalog, position: usize) -> Result<Vec<u8>, SliceError> {
    let mut raw = resolved_fields(catalog, position, ProfileKind::Machine)?;
    let chain = catalog.chain_positions(position)?;
    let parent = chain
        .len()
        .checked_sub(2)
        .and_then(|index| chain.get(index))
        .map(|parent| catalog.document(*parent).name.clone())
        .unwrap_or_default();
    raw.insert("inherits".to_owned(), RawConfigValue::Text(parent));
    if !raw.contains_key("printer_settings_id") {
        raw.insert(
            "printer_settings_id".to_owned(),
            RawConfigValue::Text(printer_settings_id(catalog, &chain)),
        );
    }
    for key in HOST_FIELDS {
        raw.remove(key);
    }
    let document = catalog.document(position);
    let name = document.name.rsplit('/').next().unwrap_or(&document.name);
    let version = document
        .fields
        .get("version")
        .and_then(RawConfigValue::token)
        .and_then(|version| crate::project::preset_version::parse(&version))
        .unwrap_or_else(|| "0.0.0.0".to_owned());
    crate::project::write_preset_document(&raw, name, "User", &version)
}

fn printer_settings_id(catalog: &Catalog, chain: &[usize]) -> String {
    chain
        .iter()
        .rev()
        .find_map(|position| {
            catalog
                .document(*position)
                .fields
                .get("printer_settings_id")
                .and_then(RawConfigValue::token)
        })
        .unwrap_or_default()
}
