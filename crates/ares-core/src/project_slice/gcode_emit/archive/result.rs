use super::{ArchivePlate, fill_limits, sliced_archive};
use crate::SliceError;

pub(in crate::project_slice::gcode_emit) fn attach_result_archive(
    result: &mut crate::StreamedGCode,
    archive_facts: Option<ArchivePlate>,
    traversal: &crate::project_slice::perimeters::classic::traversal::PreparedPostClassicTraversal,
    used_filaments: &[usize],
    export_statistics: bool,
) -> Result<(), SliceError> {
    let Some(mut facts) = archive_facts else {
        return Ok(());
    };
    fill_limits(
        &mut facts,
        traversal,
        used_filaments,
        &result.result.limit_filament_maps,
    );
    result.archive = Some(sliced_archive(
        facts,
        (&result.result, export_statistics),
        &traversal.resolved.views.full,
    )?);
    Ok(())
}
