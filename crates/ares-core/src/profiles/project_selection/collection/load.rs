use super::super::super::catalog::Catalog;
use super::super::config::PresetConfig;
use crate::{
    ProfileKind, SliceError,
    profiles::catalog::{ProfileDocument, VendorChainHooks, resolve_vendor_chain},
    project::raw_settings::ProjectSettingsRaw,
};

pub(in crate::profiles) fn filament_id(
    catalog: &Catalog,
    position: usize,
) -> Result<String, SliceError> {
    let mut id = String::new();
    for layer in catalog.resolved_layers(position)? {
        if let Some(value) = layer.fields.get("filament_id") {
            id = value.token().unwrap_or_default();
        }
    }
    Ok(id)
}

pub(in crate::profiles) fn load_config(
    catalog: &Catalog,
    kind: ProfileKind,
    position: usize,
) -> Result<(PresetConfig, String), SliceError> {
    let system = !catalog.is_user_scope(position);
    let mut config = PresetConfig::defaults(kind)?;
    let mut filament_id = String::new();
    let layers = catalog.resolved_layers_with_scope(position)?;
    for (_, layer) in &layers {
        if let Some(value) = layer.fields.get("filament_id") {
            filament_id = value.token().unwrap_or_default();
        }
    }
    if !system {
        let resolved = crate::profiles::catalog::resolved_fields(catalog, position, kind)?;
        for (key, value) in resolved.entries() {
            if config.0.contains_key(key) {
                config.0.insert(key.clone(), value.clone());
            }
        }
        config.set_string(
            "inherits",
            catalog.leaf_inherits(position).unwrap_or_default(),
        );
        super::super::super::preset_normalization::extend_default_config_length(&mut config.0)?;
        super::super::super::preset_normalization::normalize(&mut config.0, kind)?;
        return Ok((config, filament_id));
    }
    let allowed: std::collections::BTreeSet<String> =
        config.0.entries().map(|(key, _)| key.clone()).collect();
    let mut hooks = VendorChainHooks {
        before: |_: &ProfileDocument, _: &mut ProjectSettingsRaw| Ok(()),
        after: |_: &ProfileDocument, authored: &mut ProjectSettingsRaw, _: &ProjectSettingsRaw| {
            if kind == ProfileKind::Machine {
                authored.normalize_loaded_composites();
            }
            let drop: Vec<String> = authored
                .entries()
                .map(|(key, _)| key.clone())
                .filter(|key| !allowed.contains(key))
                .collect();
            for key in drop {
                authored.remove(&key);
            }
            Ok(())
        },
        complete_levels: true,
    };
    resolve_vendor_chain(&layers, kind, &mut config.0, &mut hooks)?;
    config.set_string("inherits", String::new());
    config
        .0
        .normalize_wire_vector_shapes()
        .map_err(SliceError::InvalidInput)?;
    Ok((config, filament_id))
}

pub(in crate::profiles::project_selection) fn identity(kind: ProfileKind) -> &'static str {
    match kind {
        ProfileKind::Process => "print_settings_id",
        ProfileKind::Machine => "printer_settings_id",
        ProfileKind::Filament => "filament_settings_id",
    }
}
