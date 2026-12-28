use crate::{OrcaInt, ProjectSettings, SliceError};

use super::{Project, ValidatedMaterializedProject, invalid_option};

pub(super) fn validate(
    settings: &ProjectSettings,
    project: &Project,
    validated: ValidatedMaterializedProject,
) -> Result<(), SliceError> {
    validate_wipe_tower(settings, validated)?;
    validate_support_selector("support_filament", settings.process.object.support_filament)?;
    validate_support_selector(
        "support_interface_filament",
        settings.process.object.support_interface_filament,
    )?;

    for object in project.objects() {
        if let Some(selector) = object.object_overrides().support_filament {
            validate_support_selector("support_filament", selector)?;
        }
        if let Some(selector) = object.object_overrides().support_interface_filament {
            validate_support_selector("support_interface_filament", selector)?;
        }

        // Raw `extruder` selectors (negative or above the filament count) are
        // ignored/clamped when the print is applied (`PrintObject.cpp:4276-4287,
        // 4323-4440`, `Model.cpp:2690-2740`), never rejected.
    }
    Ok(())
}

fn validate_wipe_tower(
    settings: &ProjectSettings,
    validated: ValidatedMaterializedProject,
) -> Result<(), SliceError> {
    let selector = settings.process.print.wipe_tower_filament.0;
    if selector == 0 {
        return Ok(());
    }
    if selector < 0 {
        return Err(invalid_option("wipe_tower_filament"));
    }

    // Print.cpp:798-800 consumes this 1-based logical filament selector only
    // when a wipe tower is emitted and multiple filaments are in play;
    // a single-filament no-tower print ignores an out-of-range selector.
    if !super::usage::has_wipe_tower(settings, validated.logical_filament_count)
        || validated.logical_filament_count <= 1
    {
        return Ok(());
    }

    let selector = selector as usize;
    if selector > validated.logical_filament_count {
        return Err(invalid_option("wipe_tower_filament"));
    }
    Ok(())
}

fn validate_support_selector(key: &str, selector: OrcaInt) -> Result<(), SliceError> {
    if selector.0 < 0 {
        return Err(invalid_option(key));
    }
    Ok(())
}
