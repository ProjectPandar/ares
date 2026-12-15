//! `--info` action for direct STL inputs without a slice/export action:
//! prints each loaded object's `ModelObject::print_info` text
//! (`OrcaSlicer.cpp:6335-6340`, `Model.cpp:2564-2603`) and records success.

use std::{fs, io, io::Write, path::Path};

use crate::{
    args::DirectSliceArgs,
    failure::{CliFailure, slice_error_to_failure},
};

pub(super) fn info_failure(
    error: ares_core::SliceError,
    #[cfg(target_os = "linux")] output: &Path,
) -> CliFailure {
    CliFailure::invalid_parameters(
        #[cfg(target_os = "linux")]
        output,
        format!("{error}\n"),
    )
}

pub(super) fn print_text(text: &str) -> Result<(), CliFailure> {
    let mut stdout = io::BufWriter::new(io::stdout().lock());
    stdout.write_all(text.as_bytes())?;
    stdout.flush()?;
    Ok(())
}

pub(super) fn deferred_combination(args: &DirectSliceArgs) -> Option<CliFailure> {
    let flag = if args.export_3mf.is_some() {
        "--export-3mf"
    } else if args.export_stl {
        "--export-stl"
    } else if args.export_settings.is_some() {
        "--export-settings"
    } else {
        return None;
    };
    Some(CliFailure::invalid_parameters(
        #[cfg(target_os = "linux")]
        args.outputdir.as_deref().unwrap_or_else(|| Path::new("")),
        format!("--info cannot be combined with {flag}\n"),
    ))
}

pub(super) async fn dispatch_none(
    mut direct: DirectSliceArgs,
    order: (bool, bool),
    warnings: &mut crate::PositionalWarnings,
) -> Result<(), CliFailure> {
    if direct.info
        && let Some(failure) = deferred_combination(&direct)
    {
        return Err(failure);
    }
    if direct.export_stl {
        return crate::export_stl::run_direct(&mut direct);
    }
    if direct.inspect_mesh {
        return crate::mesh_inspect::run(direct);
    }
    if direct.info && direct.selection.is_none() {
        return run(direct);
    }
    match direct.export_3mf.clone().as_deref() {
        Some(output) => crate::export_3mf::run_direct(&mut direct, output, warnings).await,
        None => crate::direct_stl::run(direct, order.0, order.1, warnings).await,
    }
}

pub(super) fn run(args: DirectSliceArgs) -> Result<(), CliFailure> {
    let output = args.outputdir.as_deref().unwrap_or_else(|| Path::new(""));
    for input_path in args.inputs.iter().rev() {
        let input = fs::read(input_path).map_err(|error| {
            if error.kind() == io::ErrorKind::NotFound {
                CliFailure::missing_input(
                    input_path,
                    #[cfg(target_os = "linux")]
                    &output.join("plate_1.gcode"),
                )
            } else {
                error.into()
            }
        })?;
        let filename = input_path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("input.stl");
        if crate::input_extension(input_path).as_deref() != Some("stl") {
            return Err(CliFailure::invalid_parameters(
                #[cfg(target_os = "linux")]
                output,
                "--info requires STL input\n".to_owned(),
            ));
        }
        let mut project =
            ares_core::load_cli_inspect_project(&[(&input, filename)], None, &[], &[]).map_err(
                |error| {
                    slice_error_to_failure(
                        error,
                        &output.join("plate_1.gcode"),
                        #[cfg(target_os = "linux")]
                        0,
                    )
                },
            )?;
        project.add_default_instances();
        let text = project.print_info_text().map_err(|error| {
            info_failure(
                error,
                #[cfg(target_os = "linux")]
                output,
            )
        })?;
        print_text(&text)?;
    }
    #[cfg(target_os = "linux")]
    crate::result_json::write_action_result(output, (0, "Success."), (0, args.strict), &[], &[]);
    Ok(())
}
