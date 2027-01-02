use super::super::super::catalog::Catalog;
use super::super::config::PresetConfig;
use super::load::load_config;
use super::record::PresetRecord;
use crate::project::raw_settings::RawConfigValue;
use crate::{ProfileKind, SliceError};

pub(super) fn copy_compatible(from: &PresetConfig, to: &mut PresetConfig) {
    for key in ["compatible_printers", "compatible_prints"] {
        if let Some(value) = from.0.get(key) {
            to.0.insert(key.to_owned(), value.clone());
        }
    }
}

pub(super) fn catalog_affected(catalog: &Catalog, kind: ProfileKind, name: &str) -> Vec<String> {
    catalog
        .selectable_positions(kind)
        .iter()
        .copied()
        .filter(|&position| {
            catalog.chain_positions(position).is_ok_and(|chain| {
                chain
                    .iter()
                    .any(|&member| catalog.document(member).name == name)
            })
        })
        .map(|position| catalog.document(position).name.clone())
        .collect()
}

pub(super) fn affected_names(records: &[PresetRecord], name: &str) -> Vec<String> {
    let mut affected = vec![name.to_owned()];
    loop {
        let before = affected.len();
        let added: Vec<String> = records
            .iter()
            .skip(1)
            .filter(|record| {
                !affected.contains(&record.name)
                    && affected.contains(&record.config.string("inherits"))
            })
            .map(|record| record.name.clone())
            .collect();
        affected.extend(added);
        if affected.len() == before {
            break;
        }
    }
    affected
}

pub(super) fn loaded_record(
    catalog: &Catalog,
    kind: ProfileKind,
    position: usize,
) -> Result<Option<PresetRecord>, SliceError> {
    if catalog.missing_parent(position).is_some() {
        return Ok(None);
    }
    let document = catalog.document(position);
    let system = !catalog.is_user_scope(position);
    let (config, filament_id) = load_config(catalog, kind, position)?;
    Ok(Some(PresetRecord {
        name: document.name.clone(),
        version: version(
            document
                .fields
                .get("version")
                .and_then(RawConfigValue::token)
                .as_deref()
                .unwrap_or("0.0.0.0"),
        )?,
        default: false,
        system,
        external: false,
        project_local: false,
        visible: kind != ProfileKind::Machine || !system,
        dirty: false,
        filament_id,
        config,
    }))
}

pub(super) fn version(value: &str) -> Result<String, SliceError> {
    crate::project::preset_version::parse(value)
        .ok_or_else(|| SliceError::InvalidInput(format!("invalid preset version: {value}")))
}
