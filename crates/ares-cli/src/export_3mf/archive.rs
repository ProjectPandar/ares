use std::{fs, io::Write, path::Path};

use ares_core::{SliceError, SlicedPlate};

use crate::{CliFailure, diagnostics::DiagnosticLog};

pub(super) fn destination(output: &Path, outputdir: Option<&Path>) -> std::path::PathBuf {
    outputdir.map_or_else(
        || output.to_owned(),
        |dir| {
            // Native concatenates the string rather than treating an absolute
            // export filename as overriding --outputdir.
            let mut path = dir.as_os_str().to_owned();
            path.push("/");
            path.push(output);
            path.into()
        },
    )
}

/// `OrcaSlicer.cpp:7141–7193`: log the plate's warnings, then leave its G-code beside the project.
pub(super) fn publish_plate(
    (directory, filename, log): (
        Option<&Path>,
        Option<&Result<String, String>>,
        &mut DiagnosticLog,
    ),
    (id, gcode, report): (u32, &[u8], &SlicedPlate),
    (no_check, strict): (bool, bool),
) -> Result<(), SliceError> {
    crate::failure::slicing::log_warnings((log, no_check, strict), (id, report));
    let Some(directory) = directory else {
        return Ok(());
    };
    let path = directory.join(format!("plate_{id}.gcode"));
    let filename = filename.filter(|_| path.is_dir());
    crate::gcode_file_sink::write_gcode(filename, &path, gcode, log)
        .map_err(|error| crate::gcode_file_sink::export_error(error, id, report))
}

// bbs_3mf.cpp:6343–6355,6449–6466 stages the package beside its destination.
pub(super) fn publish(output: &Path, bytes: &[u8], log: &mut DiagnosticLog) -> bool {
    let mut name = output.as_os_str().to_owned();
    name.push(".tmp");
    let staged = Path::new(&name);
    if staged.symlink_metadata().is_ok_and(|entry| entry.is_dir()) {
        let _ = fs::remove_dir(staged);
    } else {
        let _ = fs::remove_file(staged);
    }
    let Ok(mut file) = fs::File::create_new(staged) else {
        log.error(format_args!(
            "_save_model_to_file:6460, Unable to open the file"
        ));
        log.error(format_args!("Unable to open the file{}", staged.display()));
        return false;
    };
    let write = file.write_all(bytes);
    drop(file);
    if write.is_err() {
        log.error(format_args!(
            "_save_model_to_file:6904, Unable to finalize the archive"
        ));
        log.error(format_args!("Unable to finalize the archive"));
    } else if let Err(error) = fs::rename(staged, output) {
        // Boost's error_code::message() omits the numeric OS suffix.
        let message = error.to_string();
        let reason = message
            .split_once(" (os error ")
            .map_or(message.as_str(), |(text, _)| text);
        log.error(format_args!("Failed to rename file: {reason}"));
    } else {
        return true;
    }
    let _ = fs::remove_file(staged);
    false
}

pub(super) fn report_staging_open_failure(output: &Path, log: &mut DiagnosticLog) -> bool {
    let mut name = output.as_os_str().to_owned();
    name.push(".tmp");
    let staged = Path::new(&name);
    if fs::File::create_new(staged).is_err() {
        log.error(format_args!(
            "_save_model_to_file:6460, Unable to open the file"
        ));
        log.error(format_args!("Unable to open the file{}", staged.display()));
        return true;
    }
    let _ = fs::remove_file(staged);
    false
}

// OrcaSlicer.cpp:8081–8086,8410 reports index zero even after a plate completed.
pub(super) fn failure(
    output: &Path,
    _report: &Path,
    plates: Vec<(u32, ares_core::SlicedPlate)>,
) -> CliFailure {
    let settings = plates.last().map(|(_, plate)| {
        (
            plate.layer_height,
            plate.wall_loops,
            plate.sparse_infill_density,
        )
    });
    CliFailure::export_failure(
        #[cfg(target_os = "linux")]
        _report,
        (-13, "Failed exporting 3mf files."),
        format!("Project export to {} failed\n", output.display()),
    )
    .with_stl_reports((0, settings), plates)
}
