//! `PresetCollection::load_project_embedded_presets` (`Preset.cpp:2328-2425`): the plater loads a project's own
//! presets before the project's config selects from the collections (`Plater.cpp:9460, 9642`).

use std::sync::Arc;

use super::{Collection, PresetConfig, PresetRecord, version};
use crate::{
    ProfileKind, SliceError,
    options::json_deserialize::EmbeddedLoadError,
    profiles::{
        catalog::generic_library_name, preset_merge::merge_inherited_preset, preset_normalization,
    },
    project::{ProjectPreset, ProjectPresetKind, raw_settings::ProjectSettingsRaw},
};

impl Collection {
    pub(in crate::profiles::project_selection) fn load_project_embedded_presets(
        &mut self,
        presets: &[ProjectPreset],
    ) -> Result<(), SliceError> {
        let mut loaded = Vec::new();
        for preset in presets {
            let kind = match preset.kind {
                ProjectPresetKind::Print => ProfileKind::Process,
                ProjectPresetKind::Filament => ProfileKind::Filament,
                ProjectPresetKind::Printer => ProfileKind::Machine,
            };
            if kind == self.kind && self.find(&preset.name).is_none() {
                loaded.extend(self.embedded_record(preset)?);
            }
        }
        if !loaded.is_empty() {
            let records = Arc::make_mut(&mut self.records);
            records.extend(loaded);
            records[1..].sort_by(|left, right| left.name.cmp(&right.name));
            records[0].visible = false;
        }
        Ok(())
    }

    fn embedded_record(&self, preset: &ProjectPreset) -> Result<Option<PresetRecord>, SliceError> {
        let mut raw = ProjectSettingsRaw::from_embedded_preset_json(&preset.bytes)
            .map_err(EmbeddedLoadError::into_slice_error)?;
        let text = |raw: &ProjectSettingsRaw, key| {
            raw.get(key)
                .and_then(|value| value.token())
                .unwrap_or_default()
        };
        let inherits = text(&raw, "inherits");
        // find_preset2 (Preset.cpp:3962-3982).
        let parent = self
            .find(&inherits)
            .or_else(|| self.find(&generic_library_name(&inherits)?))
            .map(|index| &self.records[index]);
        let mut config = match parent {
            Some(parent) => embedded_config(&parent.config, &parent.name, &raw, self.kind)?,
            // Only a published filament with its own variant layout may lack a parent.
            None if inherits.is_empty()
                && self.kind == ProfileKind::Filament
                && raw.contains_key("filament_extruder_variant") =>
            {
                let mut config = PresetConfig::defaults(self.kind)?;
                preset_normalization::replace_nil_from_defaults(&mut raw, &config.0)?;
                config.apply_project(&raw)?;
                preset_normalization::extend_default_config_length(&mut config.0)?;
                config
            }
            None => return Ok(None),
        };
        config
            .0
            .normalize_wire_vector_shapes()
            .map_err(SliceError::InvalidInput)?;
        preset_normalization::normalize(&mut config.0, self.kind)?;
        Ok(Some(PresetRecord {
            name: preset.name.clone(),
            version: version(&text(&raw, "version"))?,
            default: false,
            system: false,
            external: false,
            project_local: true,
            visible: true,
            dirty: false,
            filament_id: parent.map_or_else(String::new, |parent| parent.filament_id.clone()),
            config,
        }))
    }
}

/// `Preset.cpp:2369-2375, 2395`: an embedded preset over its parent.
pub(in crate::profiles) fn embedded_config(
    parent: &PresetConfig,
    parent_name: &str,
    raw: &ProjectSettingsRaw,
    kind: ProfileKind,
) -> Result<PresetConfig, SliceError> {
    let mut config = parent.clone();
    merge_inherited_preset(&mut config.0, raw, kind)?;
    config.set_string("inherits", parent_name.to_owned());
    config
        .0
        .normalize_wire_vector_shapes()
        .map_err(SliceError::InvalidInput)?;
    preset_normalization::normalize(&mut config.0, kind)?;
    Ok(config)
}
