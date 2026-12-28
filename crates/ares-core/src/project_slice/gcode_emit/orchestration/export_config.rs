use crate::SliceError;
use crate::project_slice::perimeters::classic::traversal::PreparedPostClassicTraversal;
use crate::project_slice::{ArchivePlate, ArchiveSource};

pub(super) fn build(
    traversal: &PreparedPostClassicTraversal,
    (archive, archive_facts): (Option<ArchiveSource>, Option<&ArchivePlate>),
    compat_temperatures: (i32, i32),
) -> Result<Option<Vec<u8>>, SliceError> {
    let is_bbl = traversal.resolved.is_bbl;
    let skip = traversal
        .resolved
        .views
        .full
        .printer
        .remaining
        .gcode_skip_config_block
        .0;
    Ok(if skip {
        None
    } else if !matches!(
        (archive, archive_facts),
        (Some(ArchiveSource::Saved { .. }), Some(_))
    ) && let Some(base) = traversal.config_block.as_deref()
        && crate::options::validate_flush_matrix(
            &traversal.resolved.views,
            traversal.project.current_plate_index(),
        )
        .is_ok()
        && let Some(patched) =
            crate::options::config_block_with_compat_temperatures(base, compat_temperatures, is_bbl)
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
    })
}

pub(super) fn validate_refusal_before_start(
    traversal: &PreparedPostClassicTraversal,
    has_config: bool,
) -> Result<(), SliceError> {
    if traversal.resolved.is_bbl && has_config {
        validate(traversal)?;
    }
    Ok(())
}

pub(super) fn validate_refusal_after_layers(
    traversal: &PreparedPostClassicTraversal,
    has_config: bool,
    failed_templates_empty: bool,
) -> Result<(), SliceError> {
    if !traversal.resolved.is_bbl && has_config && failed_templates_empty {
        validate(traversal)?;
    }
    Ok(())
}

fn validate(traversal: &PreparedPostClassicTraversal) -> Result<(), SliceError> {
    crate::options::validate_flush_matrix(
        &traversal.resolved.views,
        traversal.project.current_plate_index(),
    )
}
