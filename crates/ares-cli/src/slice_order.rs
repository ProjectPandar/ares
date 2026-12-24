use ares_core::SlicedPlate;

use crate::{
    args::{ConflictTiming, DirectSliceArgs},
    failure::CliFailure,
};

pub(crate) fn before_slice(
    args: &DirectSliceArgs,
    _output: &std::path::Path,
) -> Result<(), CliFailure> {
    if args.slicedata_conflict() == Some(ConflictTiming::BeforeSlice) {
        return Err(CliFailure::invalid_parameters(
            #[cfg(target_os = "linux")]
            _output,
            String::new(),
        ));
    }
    Ok(())
}

pub(crate) fn after_slice(
    args: &DirectSliceArgs,
    _output: &std::path::Path,
    plate: u32,
    report: &SlicedPlate,
    completed: &mut Vec<(u32, SlicedPlate)>,
) -> Result<(), CliFailure> {
    if args.slicedata_conflict() == Some(ConflictTiming::AfterSlice) {
        return Err(CliFailure::slicedata_conflict_after_slice(
            #[cfg(target_os = "linux")]
            _output,
            plate,
            report,
            std::mem::take(completed),
        ));
    }
    Ok(())
}
