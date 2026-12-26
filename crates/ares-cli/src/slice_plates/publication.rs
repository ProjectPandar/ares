use std::path::Path;

use ares_core::SlicedPlate;

use crate::{failure::slicedata::SliceOutcome, positional_warnings::PositionalWarnings};

pub(super) fn finish(
    (strict, selection): (bool, i32),
    result_path: &Path,
    warnings: &mut PositionalWarnings,
    (upward, downward, completed): (&[String], &[String], Vec<(u32, SlicedPlate)>),
) -> SliceOutcome {
    #[cfg(target_os = "linux")]
    let positional = warnings.take();
    #[cfg(target_os = "linux")]
    crate::result_json::write_plate_batch(
        result_path,
        (selection as u32, strict),
        positional.clone(),
        (upward, downward),
        &completed,
    );
    #[cfg(not(target_os = "linux"))]
    let _ = (strict, warnings, result_path, selection);
    SliceOutcome::new(
        completed,
        #[cfg(target_os = "linux")]
        positional,
        upward.to_vec(),
        downward.to_vec(),
    )
}
