//! `--inspect-paint` action: rejections and loading only; the summary
//! document itself is produced by `ares_core::paint_summary`
//! (`PaintCLI.cpp:137-208`).

use std::{io, io::Write, path::Path};

use ares_core::{Project, paint_summary_json};

use crate::{
    args::DirectSliceArgs,
    failure::{CliFailure, slice_error_to_failure},
};

pub(super) fn run(
    mut args: DirectSliceArgs,
    admission: &mut crate::first_3mf::Admission,
) -> Result<(), CliFailure> {
    #[cfg(target_os = "linux")]
    let pipe = crate::progress_pipe::ProgressPipe::start_project(&args);
    let output = args.outputdir.clone().unwrap_or_default();
    let output = output.as_path();
    #[cfg(target_os = "linux")]
    let report = output.join("result.json");
    #[cfg(target_os = "linux")]
    let upward = crate::compatible_machine::admitted_upward(admission)?;
    let orient = crate::orientation::diagnostic(args.orient == Some(1));
    let (project, sources) = crate::inspect_load::load(&mut args, output, admission, orient)?;
    #[cfg(target_os = "linux")]
    pipe.loading_finished();
    crate::direct_stl::repetitions::admit(&mut args, &output.join("result.json"))?;
    write_summary(&project, &sources, output)?;
    #[cfg(target_os = "linux")]
    crate::result_json::write_action_result(
        &report,
        (0, "Success."),
        (0, args.strict_enabled()),
        &upward,
        &[],
    );
    #[cfg(target_os = "linux")]
    pipe.finish_project();
    Ok(())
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
