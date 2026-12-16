use crate::SliceError;

use super::super::SavedPlate;

pub(super) fn refusal(option: &str) -> SliceError {
    SliceError::InvalidInput(format!("unsupported 3MF export option {option}"))
}

fn one_filament(project: &crate::Project) -> bool {
    let filaments = project
        .documents()
        .project_settings_raw
        .get("filament_settings_id")
        .map(|value| value.len());
    filaments == Some(1)
}

/// Orient admits every object at the upstream loop
/// (`OrcaSlicer.cpp:5270-5283`) without inspecting volume count or type:
/// nonempty objects, each with at least one instance, and one filament.
/// The saved writer refuses empty volumes after orientation.
pub(super) fn orient_supported(project: &crate::Project) -> bool {
    !project.objects().is_empty()
        && project
            .objects()
            .iter()
            .all(|object| !object.instances().is_empty())
        && one_filament(project)
}

/// Arrange admits nonempty objects with at least one instance and volume.
/// Upstream arranges every loaded plate and instance
/// (`OrcaSlicer.cpp:5619-6094`), builds arrange polygons without a volume-type
/// filter (`:5692-5719`, `:6009-6014`), while hulls merge model parts
/// (`Model.cpp:1803-1813`) and the saved writer emits the stored volume subtype
/// (`bbs_3mf.cpp:4529`, `:8343-8344`). The saved writer emits component and
/// source matrices verbatim and admits every finite invertible affine build
/// transform, so volume transforms need no identity check
/// (`saved/transform.rs`). Multi-filament projects are sized by the CLI prime
/// tower loop (`:5729-5812`).
pub(super) fn arrange_supported(project: &crate::Project) -> bool {
    if project.objects().is_empty() {
        return false;
    }
    project
        .objects()
        .iter()
        .all(|object| !object.instances().is_empty() && !object.volumes().is_empty())
}

pub(super) fn apply(
    mut project: crate::Project,
    orient: bool,
    arrange: (bool, bool, bool, Option<bool>),
) -> Result<(crate::Project, Option<Vec<SavedPlate>>), SliceError> {
    if orient && !orient_supported(&project) {
        return Err(refusal("--orient"));
    }
    if arrange.0 && !arrange_supported(&project) {
        return Err(refusal("--arrange"));
    }
    let saved_plates = if orient && !arrange.0 {
        super::plates::saved_plates(&project)
    } else {
        None
    };
    if orient {
        crate::plater::apply_cli_orientation(&mut project, None)?;
    }
    if arrange.0 {
        project = crate::plater::arrange_cli_saved_project(project, arrange.2, arrange.3)?;
    }
    Ok((project, saved_plates))
}
