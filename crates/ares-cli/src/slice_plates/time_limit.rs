use std::{cell::RefCell, path::Path};

use ares_core::SlicedPlate;

use crate::{diagnostics::DiagnosticLog, direct_stl::time_limit::SliceTimer, failure::CliFailure};

pub(super) struct PublishState<'a, 'diagnostics> {
    pub timer: &'a mut Option<SliceTimer>,
    pub limit: i32,
    pub output: &'a Path,
    pub diagnostics: &'a RefCell<Option<&'diagnostics mut DiagnosticLog>>,
    pub completed: &'a mut Vec<(u32, SlicedPlate)>,
    pub time_limit_failure: &'a mut bool,
    pub publish_failure: &'a mut Option<CliFailure>,
}

pub(super) fn publish(state: PublishState<'_, '_>) -> Result<(), ares_core::SliceError> {
    let PublishState {
        timer,
        limit,
        output,
        diagnostics,
        completed,
        time_limit_failure,
        publish_failure,
    } = state;
    if let Some(finished_timer) = timer.take() {
        let failure = diagnostics
            .borrow_mut()
            .as_deref_mut()
            .and_then(|diagnostics| finished_timer.check(output, diagnostics, completed).err());
        if let Some(failure) = failure {
            *time_limit_failure = true;
            *publish_failure = Some(failure);
            return Err(ares_core::SliceError::InvalidInput(
                "plate failed slicing time admission".to_owned(),
            ));
        }
        *timer = SliceTimer::start(limit);
    }
    Ok(())
}
