//! `--inspect-paint` action: rejections and loading only; the summary
//! document itself is produced by `ares_core::paint_summary`
//! (`PaintCLI.cpp:137-208`).

use std::{ffi::OsStr, fs, io, io::Write, path::Path};

use ares_core::{CliPresetProject, Project, paint_summary_json};

use crate::{
    args::DirectSliceArgs,
    failure::{CliFailure, slice_error_to_failure},
};

pub(super) fn run(args: DirectSliceArgs) -> Result<(), CliFailure> {
    let output = args.outputdir.as_deref().unwrap_or_else(|| Path::new(""));
    #[cfg(target_os = "linux")]
    let report = output.join("result.json");
    if let Some(action) = incompatible_action(&args) {
        return Err(CliFailure::invalid_parameters(
            #[cfg(target_os = "linux")]
            &report,
            format!("--inspect-paint cannot be combined with --{action}\n"),
        ));
    }
    if args.inputs.is_empty() {
        return Err(CliFailure::invalid_parameters(
            #[cfg(target_os = "linux")]
            &report,
            "--inspect-paint needs an input file or --load-assemble-list\n".to_owned(),
        ));
    }
    if args.inputs.len() != 1 {
        return Err(CliFailure::invalid_parameters(
            #[cfg(target_os = "linux")]
            &report,
            "--inspect-paint accepts one input file\n".to_owned(),
        ));
    }

    let input_path = &args.inputs[0];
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
    let filename_owned;
    let filename = match input_path.file_name() {
        Some(name) => {
            filename_owned = source_string(name);
            filename_owned.as_str()
        }
        None => "input.stl",
    };
    let extension = crate::input_extension(input_path);
    let resolved = crate::positional_warnings::resolve_input(input_path);
    let sources = [source_string(resolved.as_os_str())];
    if extension.as_deref() == Some("3mf") {
        let admitted = CliPresetProject::open(&input, args.allow_newer_file).map_err(|error| {
            slice_error_to_failure(
                error,
                &output.join("plate_1.gcode"),
                #[cfg(target_os = "linux")]
                0,
            )
        })?;
        let project = admitted.project().ok_or_else(|| {
            CliFailure::from(io::Error::new(
                io::ErrorKind::InvalidInput,
                "expected a saved 3MF project",
            ))
        })?;
        write_summary(project, &sources, output)?;
    } else if extension.as_deref() == Some("stl") {
        let project = ares_core::load_cli_inspect_project(&[(&input, filename)], None, &[], &[])
            .map_err(|error| {
                slice_error_to_failure(
                    error,
                    &output.join("plate_1.gcode"),
                    #[cfg(target_os = "linux")]
                    0,
                )
            })?;
        write_summary(&project, &sources, output)?;
    } else {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "--inspect-paint requires .stl or .3mf input",
        )
        .into());
    }
    #[cfg(target_os = "linux")]
    crate::result_json::write_action_result(&report, (0, "Success."), (0, args.strict), &[], &[]);
    Ok(())
}

fn source_string(path: &OsStr) -> String {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;

        ares_core::replace_invalid_utf8(path.as_bytes())
    }
    #[cfg(not(unix))]
    {
        path.to_string_lossy().into_owned()
    }
}

fn write_summary(project: &Project, sources: &[String], output: &Path) -> Result<(), CliFailure> {
    let summary = paint_summary_json(project, sources).map_err(|error| {
        slice_error_to_failure(
            error,
            &output.join("plate_1.gcode"),
            #[cfg(target_os = "linux")]
            0,
        )
    })?;
    let mut stdout = io::BufWriter::new(io::stdout().lock());
    stdout.write_all(summary.as_bytes())?;
    stdout.flush()?;
    Ok(())
}

fn incompatible_action(args: &DirectSliceArgs) -> Option<&'static str> {
    [
        (args.selection.is_some(), "slice"),
        (args.inspect_mesh, "inspect-mesh"),
        (args.export_settings.is_some(), "export-settings"),
        (args.export_3mf.is_some(), "export-3mf"),
        (args.export_statistics, "export-statistics"),
        (args.convert_unit, "convert-unit"),
        (args.arrange.requested(), "arrange"),
    ]
    .into_iter()
    .find_map(|(present, action)| present.then_some(action))
}
