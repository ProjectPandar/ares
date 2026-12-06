use super::{ArrangeOrigin, ArrangeScope, ArrangeSettings, PlaterSession};
use crate::{Project, SliceError};

/// Returns the project and whether the completed arrange ran without rotations.
pub(crate) fn arrange_cli_stl(
    project: Project,
    allow_rotations: bool,
) -> Result<(Project, bool), SliceError> {
    let mut session = PlaterSession::with_project(Vec::new(), project);
    let settings = ArrangeSettings {
        enable_rotation: allow_rotations,
        avoid_extrusion_cali_region: false,
        ..session.default_arrange_settings()
    };
    session.arrange_job(ArrangeScope::All, settings, ArrangeOrigin::Cli)?;
    let mut edits = session.edits();
    // The CLI rebuilds plate membership without assigning GUI defaults to new
    // tower positions. Its actual tower fit happens at slice time.
    // OrcaSlicer.cpp:6037–6048,6089–6093,6483–6507.
    edits.wipe_tower = None;
    session.project.apply_plater_edits(&edits);
    Ok((session.project, !settings.enable_rotation))
}
