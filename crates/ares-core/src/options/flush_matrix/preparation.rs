use std::collections::BTreeMap;

use serde::Deserialize;

use crate::options::json_deserialize::with_overrides::deserialize_config_values_ref_with_overrides;
use crate::project::raw_settings::{ProjectSettingsRaw, RawConfigValue};
use crate::{NozzleVolumeType, OrcaBool, OrcaFloat, OrcaStrings, ProjectSettings, SliceError};

use super::PreparationContext;
use super::calculation::{dataset, initialize_nozzle, minimum_volumes};
use crate::options::{
    flush_volume::{calculate, rgba},
    format_number, json_deserialize, registry,
};

#[derive(Deserialize)]
struct LoadedPalette {
    filament_colour: OrcaStrings,
}

pub(crate) fn prepare_stl_settings_export(
    settings: &mut ProjectSettings,
    raw: &mut ProjectSettingsRaw,
    preparation: &PreparationContext,
    overrides: &crate::ConfigOverrides,
) -> Result<(), SliceError> {
    prepare(settings, raw, preparation, overrides)?;
    raw.insert_strings(
        "filament_colour",
        &settings.filament.gcode.filament_colour.0,
    );
    let print = &settings.project.print;
    for (key, values) in [
        ("flush_volumes_matrix", print.flush_volumes_matrix.0.clone()),
        (
            "flush_multiplier",
            print
                .flush_multiplier
                .0
                .iter()
                .map(|value| value.0)
                .collect(),
        ),
    ] {
        raw.insert_strings(
            key,
            &values.into_iter().map(format_number).collect::<Vec<_>>(),
        );
    }
    restore_cli_padded_overrides(settings, overrides)?;
    Ok(())
}

pub(crate) fn prepare(
    settings: &mut ProjectSettings,
    raw: &mut ProjectSettingsRaw,
    context: &PreparationContext,
    overrides: &crate::ConfigOverrides,
) -> Result<(), SliceError> {
    if let Some(grown) = prepare_palette(settings, &*raw, context.filament_count)? {
        rebuild_matrix(settings, raw, context, overrides, grown)?;
    }
    Ok(())
}

pub(crate) fn prepare_palette(
    settings: &mut ProjectSettings,
    raw: &ProjectSettingsRaw,
    project_filament_count: Option<usize>,
) -> Result<Option<bool>, SliceError> {
    // OrcaSlicer.cpp:1893,2528-2529: the project's filament count is the
    // number of names in `filament_settings_id`, or the loaded count when
    // the project embeds none (`three_mf` computes and hands it over).
    let filament_count = project_filament_count.unwrap_or_else(|| {
        if raw.contains_key("filament_settings_id") {
            settings.project.preset.filament_settings_id.0.len()
        } else {
            0
        }
    });
    let cli_palette_only = raw.cli_palette_only();
    let has_palette = raw.contains_key("filament_colour") && !cli_palette_only;
    let mut palette_raw = ProjectSettingsRaw::default();
    // Config.cpp:323–341,1721–1741: option(key, true) clones the registered
    // default before CLI:3862 grows it; a later typed palette is not that option.
    let value = match raw.get("filament_colour") {
        Some(value) => value.clone(),
        None => RawConfigValue::Text(
            registry::option_definition("filament_colour")
                .unwrap()
                .default_wire_value
                .to_owned(),
        ),
    };
    palette_raw.insert("filament_colour".to_owned(), value);
    let LoadedPalette {
        mut filament_colour,
    } = json_deserialize::deserialize_preset_config(palette_raw.into_object()).map_err(
        |error| SliceError::InvalidInput(format!("invalid project settings JSON: {error}")),
    )?;
    let grown = raw.palette_grown()
        || (filament_count > 0 && (!has_palette || filament_colour.0.len() < filament_count));
    if !has_palette && !grown {
        return Ok(None);
    }
    if grown {
        filament_colour
            .0
            .resize(filament_count, "#FFFFFF".to_owned());
    }
    settings.filament.gcode.filament_colour = filament_colour;
    Ok(Some(grown))
}

/// `OrcaSlicer.cpp:3905-3917`: whether `--filament-colour` changes a colour of the loaded project.
pub(crate) fn recoloured(
    project: &crate::Project,
    overrides: &crate::ConfigOverrides,
) -> Result<bool, SliceError> {
    let Some(selected) = overrides.tokens("filament_colour") else {
        return Ok(false);
    };
    let mut settings = project.settings().clone();
    prepare_palette(
        &mut settings,
        &project.documents().project_settings_raw,
        Some(project.cli_filament_count()),
    )?;
    let palette = &settings.filament.gcode.filament_colour.0;
    Ok(palette
        .iter()
        .zip(selected)
        .any(|(saved, selected)| !selected.is_empty() && rgba(saved) != rgba(selected)))
}

pub(crate) fn palette_warning(
    settings: &ProjectSettings,
    raw: &ProjectSettingsRaw,
    context: &PreparationContext,
) -> Result<Option<&'static str>, SliceError> {
    let mut settings = settings.clone();
    let Some(grown) = prepare_palette(&mut settings, raw, context.filament_count)? else {
        return Ok(Some("no filament colors found in projects"));
    };
    let new_nozzle_count = context.extruder_count(&settings);
    let colors = &settings.filament.gcode.filament_colour.0;
    let types = &settings.project.gcode.nozzle_volume_type.0;
    let configured_types = if types.is_empty() {
        &settings.printer.remaining.default_nozzle_volume_type.0
    } else {
        types
    };
    let new_types = crate::options::nozzle_types::per_nozzle(
        configured_types,
        NozzleVolumeType::Standard,
        new_nozzle_count,
    );
    let changed = grown
        || context.colour_override
        || context.current_nozzle_count != new_nozzle_count
        || context.current_volume_types != new_types;
    if changed || !raw.contains_key("flush_volumes_matrix") {
        return Ok(colors
            .is_empty()
            .then_some("filament colors count is 0 in projects"));
    }
    Ok(Some("no filament colors found in projects"))
}

pub(crate) fn rebuild_matrix(
    settings: &mut ProjectSettings,
    raw: &mut ProjectSettingsRaw,
    context: &PreparationContext,
    overrides: &crate::ConfigOverrides,
    grown: bool,
) -> Result<(), SliceError> {
    let new_nozzle_count = context.extruder_count(settings);
    let colors = settings.filament.gcode.filament_colour.0.clone();
    // CLI:3415–3441 sizes new types by the per-nozzle rule. A malformed supplied
    // matrix alone is NOT a rebuild trigger (3866).
    let types = settings.project.gcode.nozzle_volume_type.0.clone();
    let configured_types = if types.is_empty() {
        &settings.printer.remaining.default_nozzle_volume_type.0
    } else {
        &types
    };
    let new_types = crate::options::nozzle_types::per_nozzle(
        configured_types,
        NozzleVolumeType::Standard,
        new_nozzle_count,
    );
    let types_changed = context.current_volume_types != new_types;
    let changed = grown
        || context.colour_override
        || context.current_nozzle_count != new_nozzle_count
        || types_changed;
    if colors.is_empty() || (raw.contains_key("flush_volumes_matrix") && !changed) {
        return Ok(());
    }
    if context.plater_flow_calc
        && types_changed
        && !grown
        && !context.colour_override
        && context.current_nozzle_count == new_nozzle_count
        && !overrides.contains_key("flush_volumes_matrix")
    {
        let mixed = mixed_slots(raw, overrides);
        for nozzle in 0..new_nozzle_count {
            if context.current_volume_types.get(nozzle) != new_types.get(nozzle) {
                initialize_nozzle(settings, raw, nozzle, &mixed);
            }
        }
        return Ok(());
    }
    // OrcaSlicer.cpp:3975-3982: standalone filament presets may omit these.
    let count = colors.len();
    let diameter = &mut settings.filament.gcode.filament_diameter.0;
    if diameter.len() < count {
        let fill = diameter.first().copied().unwrap_or(OrcaFloat(1.75));
        diameter.resize(count, fill);
        let values: Vec<_> = diameter.iter().map(|v| format_number(v.0)).collect();
        raw.insert_strings("filament_diameter", &values);
    }
    let support_values = &mut settings.filament.gcode.filament_is_support.0;
    if support_values.len() < count {
        support_values.resize(count, OrcaBool(false));
        let values: Vec<_> = support_values
            .iter()
            .map(|v| if v.0 { "1".to_owned() } else { "0".to_owned() })
            .collect();
        raw.insert_strings("filament_is_support", &values);
    }
    let support = context
        .loaded_support
        .as_deref()
        .unwrap_or(&settings.filament.gcode.filament_is_support.0);
    // OrcaSlicer.cpp:3925–3934 checks before completing the FFF defaults.
    if context.sparse_filament_slots && support.len() != colors.len() {
        return Err(SliceError::FilamentSupportCount {
            support_count: support.len(),
            palette_count: colors.len(),
        });
    }
    let mixed = mixed_slots(raw, overrides);
    let is_mixed = |slot: usize| mixed.get(slot).copied().unwrap_or(false);
    let requires_dataset = support.first().is_some_and(|first| {
        (0..colors.len()).any(|from| {
            !is_mixed(from)
                && (0..colors.len())
                    .any(|to| from != to && !is_mixed(to) && !support.get(to).unwrap_or(first).0)
        })
    });
    // CLI `flush_multiplier` is already materialized into typed settings;
    // upstream applies `m_extra_config` after the rebuild
    // (`OrcaSlicer.cpp:4168`), so do not extend a present override with
    // per-nozzle defaults (`:3944-3949`).
    if !overrides.contains_key("flush_multiplier") {
        settings
            .project
            .print
            .flush_multiplier
            .0
            .resize(new_nozzle_count, OrcaFloat(1.0));
    }
    // Only a same-nozzle short stored type vector with a malformed supplied
    // matrix is the scalar UB shape (`o8-x2d-scalar-flush-context`) when a
    // head beyond the stored types has printer variants of its own: decline
    // reconstruction and let the downstream matrix-size authority reject the
    // preserved matrix. A nozzle-count change always rebuilds at
    // `OrcaSlicer.cpp:3866`, as do printers whose extra heads have no matching
    // variant (ARD-0129) and well-formed supplied matrices.
    let malformed_supplied = raw.contains_key("flush_volumes_matrix")
        && settings.project.print.flush_volumes_matrix.0.len()
            != new_nozzle_count * colors.len() * colors.len();
    let printer = &settings.printer.gcode;
    let ids = &printer.printer_extruder_id.0;
    let has_variant_without_type = types.len() < new_nozzle_count
        && (ids.len() < printer.printer_extruder_variant.0.len()
            || ids.iter().any(|id| id.0 > types.len() as i32));
    if requires_dataset
        && malformed_supplied
        && has_variant_without_type
        && context.current_nozzle_count == new_nozzle_count
    {
        restore_cli_padded_overrides(settings, overrides)?;
        return Ok(());
    }
    let datasets = requires_dataset.then(|| {
        (0..new_nozzle_count)
            .map(|nozzle| dataset(settings, raw, nozzle))
            .collect::<Vec<_>>()
    });
    if support.len() != colors.len() {
        return Err(SliceError::FilamentSupportPaletteMismatch {
            support_count: support.len(),
            palette_count: colors.len(),
        });
    }
    // OrcaSlicer.cpp:3987 reads m_print_config raw column 0.
    let minima = minimum_volumes(settings, raw, 0);
    if context.sparse_filament_slots && datasets.is_some() && minima.len() < colors.len() {
        return Err(SliceError::InvalidInput(
            "filament diameter count is shorter than the flush palette".to_owned(),
        ));
    }
    if overrides.contains_key("flush_volumes_matrix") {
        restore_cli_padded_overrides(settings, overrides)?;
        return Ok(());
    }
    let colors: Vec<_> = colors.iter().map(|color| rgba(color)).collect();
    let count = colors.len();
    let matrix = &mut settings.project.print.flush_volumes_matrix.0;
    // CLI:3944–3949 resizes the applied matrix before computing its cells.
    matrix.resize(count * count * new_nozzle_count, 0.0);
    for (nozzle, segment) in matrix.chunks_exact_mut(count * count).enumerate() {
        let dataset = datasets.as_ref().map_or(0, |datasets| datasets[nozzle]);
        for (index, value) in segment.iter_mut().enumerate() {
            let (from, to) = (index / count, index % count);
            // OrcaSlicer.cpp:3999-4017: mixed-slot rows and columns stay zero
            // before support-filament or calculator evaluation.
            *value = f64::from(
                match (
                    from == to || is_mixed(from) || is_mixed(to),
                    support[from].0,
                    support[to].0,
                ) {
                    (true, _, _) => 0,
                    (_, _, true) => 230,
                    (_, true, _) => {
                        calculate(minima[from], dataset, colors[from], colors[to]).max(700)
                    }
                    (_, false, false) => calculate(minima[from], dataset, colors[from], colors[to]),
                },
            );
        }
    }
    // OrcaSlicer.cpp:3982-4001: no nozzle ever purges a mixed slot.
    for slot in (0..count).filter(|&slot| crate::options::slot_is_mixed(raw, slot)) {
        for segment in matrix.chunks_exact_mut(count * count) {
            segment[slot * count..][..count].fill(0.0);
            segment
                .iter_mut()
                .skip(slot)
                .step_by(count)
                .for_each(|value| *value = 0.0);
        }
    }
    restore_cli_padded_overrides(settings, overrides)?;
    Ok(())
}

/// `OrcaSlicer.cpp:4218` reapplies `m_extra_config` after the flush rebuild
/// padded `filament_is_support`/`filament_diameter` at `:3984-3987`; the
/// padded values drive the matrix computation, while a CLI override remains
/// the final option value and is what the config block prints.
fn restore_cli_padded_overrides(
    settings: &mut crate::ProjectSettings,
    overrides: &crate::ConfigOverrides,
) -> Result<(), SliceError> {
    let values: BTreeMap<_, _> = overrides
        .raw_entries()
        .filter(|(key, _)| matches!(key.as_str(), "filament_is_support" | "filament_diameter"))
        .map(|(key, value)| (key.clone(), value))
        .collect();
    if values.is_empty() {
        return Ok(());
    }
    deserialize_config_values_ref_with_overrides(&values, overrides)
        .map_err(SliceError::InvalidInput)?
        .apply_present(settings);
    Ok(())
}

pub(super) fn loaded_support(raw: &ProjectSettingsRaw) -> Option<Vec<crate::OrcaBool>> {
    let flag = |token: &str| matches!(token.trim(), "1" | "true");
    match raw.get("filament_is_support")? {
        RawConfigValue::List(values) => Some(
            values
                .iter()
                .map(|value| crate::OrcaBool(value.token().is_some_and(|token| flag(&token))))
                .collect(),
        ),
        RawConfigValue::Text(text) => Some(
            text.split(',')
                .map(|token| crate::OrcaBool(flag(token)))
                .collect(),
        ),
        _ => None,
    }
}

/// `OrcaSlicer.cpp:3982-3989`: CLI `m_extra_config` wins over `m_print_config`
/// as a whole option; indices past the stored vector length are not mixed.
fn mixed_slots(raw: &ProjectSettingsRaw, overrides: &crate::ConfigOverrides) -> Vec<bool> {
    let flag = |token: &str| matches!(token.trim(), "1" | "true");
    if let Some(tokens) = overrides.tokens("filament_is_mixed") {
        return tokens.iter().map(|token| flag(token)).collect();
    }
    match raw.get("filament_is_mixed") {
        Some(RawConfigValue::List(values)) => values
            .iter()
            .map(|value| value.token().is_some_and(|token| flag(&token)))
            .collect(),
        Some(RawConfigValue::Text(text)) => text.split(',').map(flag).collect(),
        _ => Vec::new(),
    }
}
