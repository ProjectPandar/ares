use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use crate::CliFailure;
use crate::args::DirectSliceArgs;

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

pub(super) fn single_amf_or_drc(inputs: &[PathBuf]) -> bool {
    inputs.len() == 1
        && inputs[0]
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("amf") || ext.eq_ignore_ascii_case("drc"))
}

type NamedInput<'a> = (Arc<Vec<u8>>, &'a str);

/// `--clone-objects` needs one count for each input and no 3MF as the first one
/// (`OrcaSlicer.cpp:1677-1690,1743-1749`).
pub(super) fn admit_clones(args: &mut DirectSliceArgs, report: &Path) -> Result<(), CliFailure> {
    crate::direct_stl::clone_objects::admit(args, report)?;
    let first_3mf = args.inputs.first().is_some_and(|path| {
        crate::input_extension(path).as_deref() == Some("3mf") && path.exists()
    });
    if first_3mf {
        crate::direct_stl::clone_objects::reject_first_3mf(args, report)?;
    }
    Ok(())
}

/// The bytes and names of the admitted positional inputs.
pub(super) fn admitted_models<'a>(
    inputs: &'a [PathBuf],
    report: &Path,
    output: &Path,
    admission: &mut crate::first_3mf::Admission,
) -> Result<Vec<NamedInput<'a>>, CliFailure> {
    inputs
        .iter()
        .zip(admission.take_inputs())
        .map(|(path, input)| {
            let filename = path
                .file_name()
                .and_then(|name| name.to_str())
                .ok_or_else(|| {
                    CliFailure::project_export_with_destination(
                        report,
                        output,
                        false,
                        "invalid source filename".to_owned(),
                    )
                })?;
            Ok((input.bytes, filename))
        })
        .collect()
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
    reports: super::options::ExportSuccessReports<'_>,
) {
    let super::options::ExportSuccessReports {
        upward: upward_report,
        downward: downward_report,
        sliced_plate,
        completed,
    } = reports;
    if (stl && !arranged_stl) || plain_input {
        if let Some(selection) = args.selection {
            if !completed.is_empty() {
                crate::result_json::write_plate_batch(
                    version_report,
                    (selection as u32, args.strict_enabled()),
                    warnings.take(),
                    (upward_report, downward_report),
                    completed,
                );
            } else {
                crate::result_json::Success {
                    strict_mode: args.strict_enabled(),
                    output: version_report,
                    plate: 1,
                    plate_index: selection as u32,
                    sliced_plate,
                    upward_machines: upward_report,
                    downward_machines: downward_report,
                }
                .write_with_plate(!unsliced_export, warnings.take());
            }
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
            (upward_report, downward_report),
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
