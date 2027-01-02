use super::{
    PresetCollectionState, PresetRecord,
    project_selection::{
        FullFffGroups, Selected, dirty_options, filament_diff, filament_parent, selected_parent,
    },
};
use crate::{
    SliceError,
    project::raw_settings::{ProjectSettingsRaw, RawConfigValue},
};

/// The selected process, printer and filament presets applied onto `result`.
pub(super) fn full_fff_config(
    result: &mut ProjectSettingsRaw,
    process: &PresetCollectionState,
    printer: &PresetCollectionState,
    filaments: &[PresetCollectionState],
) -> Result<(), SliceError> {
    let presets = filament_presets(filaments);
    apply_preset_values(result, &process.edited, &printer.edited, &presets.to_vec())?;
    for key in [
        "inherits",
        "compatible_prints",
        "compatible_prints_condition",
        "compatible_printers",
        "compatible_printers_condition",
    ] {
        result.remove(key);
    }
    groups(process, printer, filaments)?.apply(result);
    // PresetBundle.cpp:6121-6123: selected preset names are written once at the end.
    result.insert(
        "print_settings_id".to_owned(),
        RawConfigValue::Text(process.selected.name.clone()),
    );
    result.insert(
        "printer_settings_id".to_owned(),
        RawConfigValue::Text(printer.selected.name.clone()),
    );
    result.insert_strings(
        "filament_settings_id",
        &filaments
            .iter()
            .map(|state| state.selected.name.clone())
            .collect::<Vec<_>>(),
    );
    // PresetBundle.cpp:5799-5818: clamp GUI selector values to the slot count.
    crate::options::clamp_raw_filament_selectors(result, presets.len());
    // PresetBundle.cpp:6145: the sidebar's two AMS count tables, empty without a connected AMS
    // (Plater.cpp:1526-1535).
    let ams_counts = super::window_ams_counts();
    result.insert_strings("extruder_ams_count", &ams_counts);
    Ok(())
}

/// full_fff_config's preset values: process/printer options and the joined filament vectors
/// (`PresetBundle.cpp:5536-5774`). The groups and names are written by the callers.
pub(super) fn apply_preset_values(
    result: &mut ProjectSettingsRaw,
    process: &PresetRecord,
    printer: &PresetRecord,
    filaments: &[&PresetRecord],
) -> Result<(), SliceError> {
    for preset in [process, printer] {
        for (key, value) in preset.config.0.entries() {
            if matches!(
                key.as_str(),
                "inherits"
                    | "compatible_printers"
                    | "compatible_prints"
                    | "compatible_printers_condition"
                    | "compatible_prints_condition"
                    | "filament_self_index"
                    | "filament_extruder_variant"
                    | "filament_map"
            ) {
                continue;
            }
            result.insert(key.clone(), value.clone());
        }
    }
    compose_filaments(result, filaments)
}

/// The groups of the selected states (PresetBundle.cpp:5571-5595, 5628-5712, 5778-5788).
fn groups(
    process: &PresetCollectionState,
    printer: &PresetCollectionState,
    filaments: &[PresetCollectionState],
) -> Result<FullFffGroups, SliceError> {
    let selected = |state: &PresetCollectionState| {
        let parent = selected_parent(&state.selected, &state.edited, &state.records, |name| {
            state.records.iter().find(|record| record.name == name)
        });
        dirty_options(parent.map(|parent| &parent.config), &state.edited.config)
    };
    let filament_groups = if let [only] = filaments {
        vec![Selected {
            preset: &only.edited,
            different: selected(only)?,
        }]
    } else {
        filaments
            .iter()
            .map(|state| {
                let preset = &state.edited;
                let parent = filament_parent(preset, &state.selected, |name| {
                    state.records.iter().find(|record| record.name == name)
                });
                Ok(Selected {
                    preset,
                    different: filament_diff(parent.map(|parent| &parent.config), &preset.config)?,
                })
            })
            .collect::<Result<Vec<_>, SliceError>>()?
    };
    Ok(FullFffGroups::collect(
        &Selected {
            preset: &process.edited,
            different: selected(process)?,
        },
        &filament_groups,
        &Selected {
            preset: &printer.edited,
            different: selected(printer)?,
        },
    ))
}

/// Each filament as find_preset(name, true) returns it: the edited copy for the selected preset.
fn filament_presets(states: &[PresetCollectionState]) -> Vec<&PresetRecord> {
    states.iter().map(|state| &state.edited).collect()
}

// PresetBundle::full_fff_config(false) (PresetBundle.cpp:5621-5774), the project config the
// plater saves (full_config_secure, Plater.cpp:19779): each filament is find_preset(name, true),
// the edited copy for the selected preset; scalars come from the first filament, vectors are
// appended in filament order, filament_self_index numbers each filament's variants, and
// filament_ids are the presets' filament_id (5636, 5679, 5821).
fn compose_filaments(
    result: &mut ProjectSettingsRaw,
    presets: &[&PresetRecord],
) -> Result<(), SliceError> {
    let list = |preset: &PresetRecord, key: &str| match preset.config.0.get(key) {
        Some(RawConfigValue::List(values)) => values.clone(),
        _ => Vec::new(),
    };
    for (key, value) in presets[0].config.0.entries() {
        if matches!(
            key.as_str(),
            "inherits"
                | "compatible_printers"
                | "compatible_prints"
                | "compatible_printers_condition"
                | "compatible_prints_condition"
                | "different_settings_to_system"
                | "filament_settings_id"
                | "filament_self_index"
                | "filament_map"
        ) || key == super::project_refresh::filament_dev::COUNT_KEY
        {
            continue;
        }
        let value = match value {
            RawConfigValue::List(_)
                if presets.len() > 1 && super::project_refresh::filament_dev::dev_key(key) =>
            {
                let mut joined = Vec::new();
                for preset in presets {
                    joined.extend(super::project_refresh::filament_dev::filled_list(
                        key,
                        preset.config.0.get(key),
                    )?);
                }
                RawConfigValue::List(joined)
            }
            RawConfigValue::List(_) => RawConfigValue::List(
                presets
                    .iter()
                    .flat_map(|preset| list(preset, key))
                    .collect(),
            ),
            value => value.clone(),
        };
        result.insert(key.clone(), value);
    }
    result.insert_strings(
        "filament_self_index",
        &presets
            .iter()
            .enumerate()
            .flat_map(|(index, preset)| {
                vec![(index + 1).to_string(); list(preset, "filament_extruder_variant").len()]
            })
            .collect::<Vec<_>>(),
    );
    result.insert_strings(
        "filament_ids",
        &presets
            .iter()
            .map(|preset| preset.filament_id.clone())
            .collect::<Vec<_>>(),
    );
    // PresetBundle.cpp:5973-6000, 6076: a single filament is applied as it is, without counts.
    if presets.len() > 1 {
        let raw_presets: Vec<&ProjectSettingsRaw> =
            presets.iter().map(|preset| &preset.config.0).collect();
        super::project_refresh::filament_dev::store_counts(result, &raw_presets)?;
    }
    Ok(())
}
