use super::super::super::catalog::Catalog;
use super::super::config::PresetConfig;
use crate::{ProfileKind, SliceError, project::raw_settings::ProjectSettingsRaw};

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
    let filament_id = filament_id(catalog, position)?;
    let layers = catalog.resolved_layers(position)?;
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
    for layer in layers {
        let mut raw = ProjectSettingsRaw::default();
        raw.extend(layer.fields.clone());
        raw.handle_legacy();
        if kind == ProfileKind::Machine {
            // Config.cpp:1153 converts each preset file at load, before
            // instantiation overlays it (PresetBundle.cpp:7828-7839): a bare
            // authored `thumbnails` entry takes the layer's own
            // `thumbnails_format`, or the PNG default when the layer carries
            // none (PrintConfig.cpp:10046-10074).
            raw.normalize_loaded_composites();
        }
        for (key, value) in raw.entries() {
            if config.0.contains_key(key) {
                config.0.insert(key.clone(), value.clone());
            }
        }
    }
    config.set_string("inherits", String::new());
    config
        .0
        .normalize_wire_vector_shapes()
        .map_err(SliceError::InvalidInput)?;
    // PresetCollection::load_presets pads each loaded preset's variant vectors
    // (Preset.cpp:1930, 1944; extend_default_config_length, :313-370).
    super::super::super::preset_normalization::extend_default_config_length(&mut config.0)?;
    super::super::super::preset_normalization::normalize(&mut config.0, kind)?;
    Ok((config, filament_id))
}

pub(in crate::profiles::project_selection) fn identity(kind: ProfileKind) -> &'static str {
    match kind {
        ProfileKind::Process => "print_settings_id",
        ProfileKind::Machine => "printer_settings_id",
        ProfileKind::Filament => "filament_settings_id",
    }
}
