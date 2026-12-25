mod retract;

use super::{GCodeOptions, OrcaInts, ProjectSettings, default_tolerance::GivenValue};
use crate::SliceError;
pub(crate) use retract::effective_retraction;

#[derive(Debug, PartialEq)]
pub(crate) struct ProjectConfigViews {
    pub(crate) full: ProjectSettings,
    pub(crate) runtime: ProjectSettings,
    pub(crate) runtime_gcode: GCodeOptions,
    /// The dynamic-support write-back updates `filament_map` directly and
    /// leaves `filament_map_2` at its apply-time derivation (`Print.cpp:4834`).
    pub(crate) applied_filament_map: Option<OrcaInts>,
    /// Exported in place of the default that `Print::apply` kept.
    pub(crate) given: Vec<GivenValue>,
}

pub(crate) fn resolve_project_config_views(
    full: ProjectSettings,
) -> Result<ProjectConfigViews, SliceError> {
    let mut runtime = full.clone();
    retract::apply(&mut runtime, &full)?;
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
    })
}
