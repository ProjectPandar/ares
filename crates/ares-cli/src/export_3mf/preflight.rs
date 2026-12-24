use std::path::{Path, PathBuf};

use crate::{CliFailure, args::DirectSliceArgs};

/// Detect all-STL and single-OBJ positional inputs once for the export route.
pub(super) fn input_extensions(inputs: &[PathBuf]) -> (bool, bool) {
    let all_stl = inputs.iter().all(|path| {
        path.extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("stl"))
    });
    let obj = inputs.len() == 1
        && inputs[0]
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("obj"));
    (all_stl, obj)
}

/// Read positional inputs in Native order: for multiple inputs, admit the
/// leading one before reading the next, then reject a later BBL project.
pub(super) fn read_models_ordered<'a>(
    inputs: &'a [PathBuf],
    (allow_newer_file, stl, sliced, plain_input, first_admitted): (bool, bool, bool, bool, bool),
    (output, report): (&Path, &Path),
) -> Result<Vec<(Vec<u8>, &'a str)>, CliFailure> {
    let mut models = Vec::with_capacity(inputs.len());
    for (index, path) in inputs.iter().enumerate() {
        let (bytes, filename) = super::model::read_model(path, output, report)?;
        let is_3mf = Path::new(filename)
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("3mf"));
        if inputs.len() > 1 && index == 0 && !stl && !(is_3mf && first_admitted) {
            crate::project_checks::admit_leading_input(
                &bytes,
                filename,
                path,
                (allow_newer_file, sliced && !plain_input),
                (output, report, inputs),
            )?;
        } else if inputs.len() > 1
            && index > 0
            && is_3mf
            && ares_core::is_bbl_family_3mf_input(&bytes)
        {
            return Err(CliFailure::invalid_file_list_order(report));
        } else if index + 1 < inputs.len() && !(index == 0 && is_3mf && first_admitted) {
            crate::project_checks::admit_leading_input(
                &bytes,
                filename,
                path,
                (allow_newer_file, sliced && !plain_input),
                (output, report, inputs),
            )?;
        }
        models.push((bytes, filename));
    }
    Ok(models)
}

/// Write the success result document for the export route.
#[cfg(target_os = "linux")]
pub(super) fn write_success_report(
    args: &DirectSliceArgs,
    version_report: &Path,
    warnings: &mut crate::PositionalWarnings,
    (stl, _stl_unsliced, arranged_stl, plain_input, unsliced_export): (
        bool,
        bool,
        bool,
        bool,
        bool,
    ),
    (upward_report, sliced_plate, completed): (
        &[String],
        ares_core::SlicedPlate,
        &[(u32, ares_core::SlicedPlate)],
    ),
) {
    if (stl && !arranged_stl) || plain_input {
        if let Some(selection) = args.selection {
            crate::result_json::Success {
                strict_mode: args.strict_enabled(),
                output: version_report,
                plate: 1,
                plate_index: selection as u32,
                sliced_plate,
                upward_machines: upward_report,
                downward_machines: &[],
            }
            .write_with_plate(!unsliced_export, warnings.take());
        } else {
            crate::result_json::write_action_result(
                version_report,
                (0, "Success."),
                (0, args.strict_enabled()),
                upward_report,
                &warnings.take(),
            );
        }
    } else if let Some(selection) = args.selection {
        crate::result_json::write_plate_batch(
            version_report,
            (selection as u32, args.strict_enabled()),
            warnings.take(),
            (upward_report, &[]),
            completed,
        );
    } else {
        crate::result_json::write_action_result(
            version_report,
            (0, "Success."),
            (0, args.strict_enabled()),
            upward_report,
            &warnings.take(),
        );
    }
}

pub(super) fn auto_arrange_saved(
    args: &DirectSliceArgs,
    stl: bool,
    sliced: bool,
    models: &[(Vec<u8>, &str)],
) -> bool {
    if stl || sliced || args.inputs.len() != 1 {
        return false;
    }
    let Some((input, filename)) = models.first() else {
        return args.arrange.forced();
    };
    if !ares_core::is_saved_project_input(input, filename) {
        return args.arrange.forced();
    }
    let marked = ares_core::saved_project_is_bbl_family(input);
    args.arrange.forced() || (!args.arrange.disabled() && !marked)
}
