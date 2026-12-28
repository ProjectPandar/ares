use crate::SliceError;
use crate::project_slice::perimeters::classic::traversal::PreparedPostClassicTraversal;
use crate::project_slice::{ArchivePlate, ArchiveSource};

pub(super) fn build(
    traversal: &PreparedPostClassicTraversal,
    (archive, archive_facts): (Option<ArchiveSource>, Option<&ArchivePlate>),
    compat_temperatures: (i32, i32),
) -> Result<Option<Vec<u8>>, SliceError> {
    let is_bbl = traversal.resolved.is_bbl;
    Ok(
        if traversal
            .resolved
            .views
            .full
            .printer
            .remaining
            .gcode_skip_config_block
            .0
        {
            None
        } else if !matches!(
            (archive, archive_facts),
            (Some(ArchiveSource::Saved { .. }), Some(_))
        ) && let Some(base) = traversal.config_block.as_deref()
            && crate::options::validate_flush_matrix(
                &traversal.resolved.views,
                traversal.project.first_plate_id(),
            )
            .is_ok()
            && let Some(patched) = crate::options::config_block_with_compat_temperatures(
                base,
                compat_temperatures,
                is_bbl,
            )
        {
            Some(patched)
        } else {
            let mut export_config = Vec::new();
            crate::options::write_config_block(
                &traversal.resolved.views,
                (
                    match (archive, archive_facts) {
                        (Some(ArchiveSource::Saved { .. }), Some(facts)) => &facts.project_settings,
                        _ => &traversal.project.documents().project_settings_raw,
                    },
                    traversal.project.documents().config_composer,
                ),
                traversal.project.current_plate_index(),
                (Some(compat_temperatures), is_bbl),
                &mut export_config,
            )?;
            Some(export_config)
        },
    )
}
