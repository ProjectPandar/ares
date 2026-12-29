use super::palette::{PalettePlan, palette_base, plan_palette};
use crate::project::raw_settings::{ProjectSettingsRaw, RawConfigValue};
use crate::{NozzleVolumeType, OrcaBool, OrcaFloat, OrcaStrings, ProjectSettings, SliceError};

use super::PreparationContext;
use super::calculation::{dataset, minimum_volumes};
use crate::options::{
    flush_volume::{calculate, rgba},
    format_number,
};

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
    Ok(())
}

pub(crate) fn prepare(
    settings: &mut ProjectSettings,
    raw: &ProjectSettingsRaw,
    context: &PreparationContext,
    overrides: &crate::ConfigOverrides,
) -> Result<(), SliceError> {
    let nozzle_count = settings.project.print.nozzle_diameter.0.len();
    if let Some(tokens) = overrides.tokens("nozzle_volume_type")
        && overrides.cli_filament_maps.is_some()
        && tokens.len() < nozzle_count
    {
        return Err(SliceError::InvalidInput(format!(
            "nozzle_volume_type: expected at least {nozzle_count} entries, got {}",
            tokens.len()
        )));
    }
    let plan = plan_palette(settings, raw, context, overrides)?;
    if plan.project_palette {
        let mut palette = plan.palette.clone();
        if plan.grown {
            palette.0.resize(plan.filament_count, "#FFFFFF".to_owned());
        }
        settings.filament.gcode.filament_colour = palette;
    }
    if plan.rebuild() && !settings.filament.gcode.filament_colour.0.is_empty() {
        rebuild_matrix_with_plan(settings, raw, context, overrides, &plan)?;
    }
    Ok(())
}

pub(crate) fn prepare_palette(
    settings: &mut ProjectSettings,
    raw: &ProjectSettingsRaw,
    project_filament_count: Option<usize>,
) -> Result<Option<bool>, SliceError> {
    let base = palette_base(settings, raw, project_filament_count)?;
    if !base.project_palette {
        return Ok(None);
    }
    let mut filament_colour = base.palette;
    if base.grown {
        filament_colour
            .0
            .resize(base.filament_count, "#FFFFFF".to_owned());
    }
    settings.filament.gcode.filament_colour = filament_colour;
    Ok(Some(base.grown))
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

pub(crate) fn rebuild_matrix(
    settings: &mut ProjectSettings,
    raw: &ProjectSettingsRaw,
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
    let changed = grown
        || context.colour_override
        || context.current_nozzle_count != new_nozzle_count
        || context.current_volume_types != new_types;
    if colors.is_empty() || (raw.contains_key("flush_volumes_matrix") && !changed) {
        return Ok(());
    }
    let plan = PalettePlan {
        filament_count: 0,
        palette: OrcaStrings(Vec::new()),
        grown,
        project_palette: true,
        project_filament_count: colors.len(),
        new_nozzle_count,
        changed,
        matrix_present: raw.contains_key("flush_volumes_matrix"),
    };
    rebuild_matrix_with_plan(settings, raw, context, overrides, &plan)
}

fn rebuild_matrix_with_plan(
    settings: &mut ProjectSettings,
    raw: &ProjectSettingsRaw,
    context: &PreparationContext,
    overrides: &crate::ConfigOverrides,
    plan: &PalettePlan,
) -> Result<(), SliceError> {
    let new_nozzle_count = plan.new_nozzle_count;
    let colors = settings.filament.gcode.filament_colour.0.clone();
    let types = settings.project.gcode.nozzle_volume_type.0.clone();
    if colors.is_empty() {
        return Ok(());
    }
    // OrcaSlicer.cpp:3975-3982: standalone filament presets may omit these.
    let count = colors.len();
    let diameter = &mut settings.filament.gcode.filament_diameter.0;
    if diameter.len() < count {
        let fill = diameter.first().copied().unwrap_or(OrcaFloat(1.75));
        diameter.resize(count, fill);
    }
    let support_values = &mut settings.filament.gcode.filament_is_support.0;
    if support_values.len() < count {
        support_values.resize(count, OrcaBool(false));
    }
    let support = &settings.filament.gcode.filament_is_support.0;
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
    let minima = minimum_volumes(settings, raw, 0);
    if context.sparse_filament_slots && datasets.is_some() && minima.len() < colors.len() {
        return Err(SliceError::InvalidInput(
            "filament diameter count is shorter than the flush palette".to_owned(),
        ));
    }
    if overrides.contains_key("flush_volumes_matrix") {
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
    Ok(())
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
