use serde::Deserialize;

use crate::project::raw_settings::{ProjectSettingsRaw, RawConfigValue};
use crate::{NozzleVolumeType, OrcaStrings, ProjectSettings, SavedProjectDiagnostic, SliceError};

use super::PreparationContext;
use crate::options::{json_deserialize, registry};

#[derive(Deserialize)]
struct LoadedPalette {
    filament_colour: OrcaStrings,
}

pub(super) struct PalettePlan {
    pub(super) filament_count: usize,
    pub(super) palette: OrcaStrings,
    pub(super) grown: bool,
    pub(super) project_palette: bool,
    pub(super) project_filament_count: usize,
    pub(super) new_nozzle_count: usize,
    pub(super) changed: bool,
    pub(super) matrix_present: bool,
}

impl PalettePlan {
    pub(super) fn rebuild(&self) -> bool {
        self.project_palette && (self.changed || !self.matrix_present)
    }
}

/// Shared palette and flush-matrix predicate (`OrcaSlicer.cpp:3850-4032`).
/// `prepare` applies it and the saved-project diagnostics query reports it.
pub(super) struct PaletteBase {
    pub(super) filament_count: usize,
    pub(super) palette: OrcaStrings,
    pub(super) grown: bool,
    pub(super) project_palette: bool,
    pub(super) project_filament_count: usize,
}

pub(super) fn palette_base(
    settings: &ProjectSettings,
    raw: &ProjectSettingsRaw,
    project_filament_count: Option<usize>,
) -> Result<PaletteBase, SliceError> {
    let filament_count = project_filament_count.unwrap_or_else(|| {
        if raw.contains_key("filament_settings_id") {
            settings.project.preset.filament_settings_id.0.len()
        } else {
            0
        }
    });
    let has_palette = raw.contains_key("filament_colour");
    let palette = load_palette(raw)?;
    let grown = raw.palette_grown()
        || (filament_count > 0 && (!has_palette || palette.0.len() < filament_count));
    let project_palette = has_palette || grown;
    let project_filament_count = if grown {
        filament_count
    } else if has_palette {
        palette.0.len()
    } else {
        0
    };
    Ok(PaletteBase {
        filament_count,
        palette,
        grown,
        project_palette,
        project_filament_count,
    })
}

pub(super) fn plan_palette(
    settings: &ProjectSettings,
    raw: &ProjectSettingsRaw,
    context: &PreparationContext,
    overrides: &crate::ConfigOverrides,
) -> Result<PalettePlan, SliceError> {
    let PaletteBase {
        filament_count,
        palette,
        grown,
        project_palette,
        project_filament_count,
    } = palette_base(settings, raw, context.filament_count)?;
    let new_nozzle_count = context.extruder_count(settings);
    let types = &settings.project.gcode.nozzle_volume_type.0;
    let configured_types = if types.is_empty() {
        &settings.printer.remaining.default_nozzle_volume_type.0
    } else {
        types
    };
    let new_types = if overrides.contains_key("nozzle_volume_type") {
        types.clone()
    } else {
        crate::options::nozzle_types::per_nozzle(
            configured_types,
            NozzleVolumeType::Standard,
            new_nozzle_count,
        )
    };
    let changed = grown
        || context.colour_override
        || context.current_nozzle_count != new_nozzle_count
        || context.current_volume_types != new_types;
    let matrix_present = raw.contains_key("flush_volumes_matrix");
    Ok(PalettePlan {
        filament_count,
        palette,
        grown,
        project_palette,
        project_filament_count,
        new_nozzle_count,
        changed,
        matrix_present,
    })
}

pub(super) fn load_palette(raw: &ProjectSettingsRaw) -> Result<OrcaStrings, SliceError> {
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
    let LoadedPalette { filament_colour } = json_deserialize::deserialize_preset_config(
        palette_raw.into_object(),
    )
    .map_err(|error| SliceError::InvalidInput(format!("invalid project settings JSON: {error}")))?;
    Ok(filament_colour)
}

/// Ordered palette and mapped-prime-tower load warnings
/// (`OrcaSlicer.cpp:3874-3891,4026-4031,4320-4325`).
pub(crate) fn saved_project_palette_events(
    settings: &ProjectSettings,
    raw: &ProjectSettingsRaw,
    context: &PreparationContext,
    overrides: &crate::ConfigOverrides,
    mapping: crate::project::MappingOutcome,
) -> Result<Vec<SavedProjectDiagnostic>, SliceError> {
    let plan = plan_palette(settings, raw, context, overrides)?;
    let mut events = Vec::new();
    if plan.rebuild()
        && let Some(count) = mapping.only_one_colour
    {
        events.push(SavedProjectDiagnostic::OnlyOneFilamentColour { count });
    }
    if !plan.rebuild() {
        events.push(SavedProjectDiagnostic::NoFilamentColors);
    } else if plan.project_filament_count == 0 {
        events.push(SavedProjectDiagnostic::FilamentColorsCountZero);
    }
    Ok(events)
}

pub(crate) fn saved_project_mapping_events(
    mapping: crate::project::MappingOutcome,
) -> Vec<SavedProjectDiagnostic> {
    let mut events = Vec::new();
    if mapping.smooth_timelapse {
        events.push(SavedProjectDiagnostic::DisableWipeTowerSmoothTimelapse);
    }
    if mapping.single_filament {
        events.push(SavedProjectDiagnostic::DisableWipeTowerSingleMappedFilament);
    }
    events
}
