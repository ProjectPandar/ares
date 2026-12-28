use crate::{
    args::DirectSliceArgs,
    failure::{CliFailure, slicedata::SliceOutcome},
};

pub(super) fn with_last_slice(outcome: &Option<SliceOutcome>, failure: CliFailure) -> CliFailure {
    match outcome {
        Some(outcome) => failure.with_slice_outcome(outcome),
        None => failure,
    }
}

pub(super) fn precheck_inputs_supported(args: &DirectSliceArgs) -> bool {
    args.inputs.iter().all(|input| {
        matches!(
            crate::input_extension(input).as_deref(),
            Some("stl" | "oltp" | "3mf" | "step" | "stp" | "drc")
        )
    })
}
