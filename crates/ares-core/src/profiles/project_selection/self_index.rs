//! ARD 0146: Ares up to 0.1.119 saved one `filament_self_index` per slot of a project whose slots have one column per
//! nozzle variant.

use super::{loaded_catalog, strings};
use crate::{
    ConfigSubstitution, ProfileKind, SliceError,
    project::{ProjectPreset, raw_settings::ProjectSettingsRaw},
};

/// Numbers the columns of such a project, which `load_config_file_config` refuses (`PresetBundle.cpp:6549-6590`), if
/// they are the columns of the presets it names.
pub(crate) fn number_filament_columns(
    raw: &mut ProjectSettingsRaw,
    catalog_json: &str,
    project_presets: &[ProjectPreset],
) -> Result<Option<ConfigSubstitution>, SliceError> {
    let columns = strings(raw, "filament_extruder_variant");
    let stored = strings(raw, "filament_self_index");
    let names = strings(raw, "filament_settings_id");
    let per_slot = (1..=names.len()).map(|slot| slot.to_string());
    if !raw.contains_key("extruder_variant_list")
        || columns.len() == stored.len()
        || !per_slot.eq(stored.iter().cloned())
    {
        return Ok(None);
    }
    let mut filaments = loaded_catalog(catalog_json)?
        .collection(ProfileKind::Filament)?
        .clone();
    filaments.load_project_embedded_presets(project_presets)?;
    let mut named = Vec::with_capacity(columns.len());
    let mut index = Vec::with_capacity(columns.len());
    for (slot, name) in stored.iter().zip(&names) {
        let Some(position) = filaments.find(name) else {
            return Ok(None);
        };
        let preset = &filaments.records[position].config.0;
        let variants = strings(preset, "filament_extruder_variant");
        index.extend(std::iter::repeat_n(slot.clone(), variants.len()));
        named.extend(variants);
    }
    let mut numbered = raw.clone();
    numbered.insert_strings("filament_self_index", &index);
    numbered.normalize_filament_values_to_variants();
    let complete = crate::filament_options_with_variant().iter().all(|key| {
        !numbered.contains_key(key) || numbered.decoded_vector_len(key) == columns.len()
    });
    if named != columns || !complete {
        return Ok(None);
    }
    *raw = numbered;
    Ok(Some(ConfigSubstitution::new(
        "filament_self_index",
        &stored.join(","),
        &index.join(","),
    )))
}
