use std::path::Path;

use ares_core::SlicedPlate;

use crate::{failure::CliFailure, positional_warnings::PositionalWarnings};

pub(super) fn finish(
    (conflict_after_slice, strict, _selection): (bool, bool, i32),
    _result_path: &Path,
    warnings: &mut PositionalWarnings,
    (upward, downward, completed): (&[String], &[String], Vec<(u32, SlicedPlate)>),
    #[cfg(target_os = "linux")] pipe: &crate::progress_pipe::ProgressPipe,
) -> Result<(), CliFailure> {
    if conflict_after_slice
        && let Some((plate, report)) = completed
            .last()
            .map(|(plate, report)| (*plate, report.clone()))
    {
        return Err(CliFailure::slicedata_conflict_after_slice(
            #[cfg(target_os = "linux")]
            _result_path,
            plate,
            &report,
            completed,
        ));
    }
    #[cfg(target_os = "linux")]
    pipe.finish_project();
    #[cfg(target_os = "linux")]
    crate::result_json::write_plate_batch(
        _result_path,
        (_selection as u32, strict),
        warnings.take(),
        (upward, downward),
        &completed,
    );
    #[cfg(not(target_os = "linux"))]
    let _ = (strict, warnings, upward, downward, completed);
    Ok(())
}
