use ares_core::{CliModel, SliceError};

use crate::args::DirectSliceArgs;

/// The info texts of one file's objects after the transforms given for a 3MF.
pub(super) fn object_infos(
    model: &CliModel,
    filename: &str,
    args: &DirectSliceArgs,
    orient_diagnostic: ares_core::OrientationDiagnostic<'_>,
) -> Result<Vec<String>, SliceError> {
    let transforms = args.saved_transform.ordered();
    let orient = args.effective_orient();
    let ensure_on_bed = args.ensure_on_bed == Some(true);
    let (CliModel::Saved(project) | CliModel::Plain(project, _)) = model else {
        return model.object_infos(filename);
    };
    if transforms.is_empty() && !orient && !ensure_on_bed {
        return model.object_infos(filename);
    }
    let mut project = project.clone();
    if !transforms.is_empty() {
        let plate = matches!(model, CliModel::Saved(_))
            .then(|| u32::try_from(args.selection.unwrap_or(0)).ok())
            .flatten()
            .filter(|&plate| plate > 0);
        project.apply_cli_saved_transforms_checked(plate, transforms)?;
    }
    if orient {
        project.apply_cli_orientation(Some(orient_diagnostic))?;
    }
    if ensure_on_bed {
        project.ensure_import_objects_on_bed();
    }
    CliModel::Saved(project).object_infos(filename)
}
