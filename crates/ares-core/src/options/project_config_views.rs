mod retract;

use super::{GCodeOptions, OrcaInts, ProjectSettings, default_tolerance::GivenValue};
use crate::{SliceError, project::raw_settings::ProjectSettingsRaw};
pub(crate) use retract::effective_retraction;

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ProjectConfigViews {
    pub(crate) full: ProjectSettings,
    pub(crate) runtime: ProjectSettings,
    pub(crate) runtime_gcode: GCodeOptions,
    /// The dynamic-support write-back updates `filament_map` directly and
    /// leaves `filament_map_2` at its apply-time derivation (`Print.cpp:4834`).
    pub(crate) applied_filament_map: Option<OrcaInts>,
    /// Exported in place of the default that `Print::apply` kept.
    pub(crate) given: Vec<GivenValue>,
    pub(crate) saved_diagnostics: Vec<crate::SavedProjectDiagnostic>,
}

pub(crate) fn resolve_project_config_views(
    full: ProjectSettings,
    raw: &ProjectSettingsRaw,
) -> Result<ProjectConfigViews, SliceError> {
    build_views(full, raw, None)
}

pub(crate) fn resolve_project_config_views_with_slots(
    full: ProjectSettings,
    raw: &ProjectSettingsRaw,
    slot_machine_indices: &[usize],
) -> Result<ProjectConfigViews, SliceError> {
    build_views(full, raw, Some(slot_machine_indices))
}

fn build_views(
    full: ProjectSettings,
    raw: &ProjectSettingsRaw,
    slot_machine_indices: Option<&[usize]>,
) -> Result<ProjectConfigViews, SliceError> {
    let mut runtime = full.clone();
    match slot_machine_indices {
        Some(slots) => retract::apply_with_slots(&mut runtime, &full, raw, slots)?,
        None => retract::apply(&mut runtime, &full, raw)?,
    }
    let runtime_gcode = GCodeOptions::from_sources(
        &runtime.printer.gcode,
        &runtime.process.gcode,
        &runtime.filament.gcode,
        &runtime.project.gcode,
    );
    Ok(ProjectConfigViews {
        full,
        runtime,
        runtime_gcode,
        applied_filament_map: None,
        given: Vec::new(),
        saved_diagnostics: Vec::new(),
    })
}
