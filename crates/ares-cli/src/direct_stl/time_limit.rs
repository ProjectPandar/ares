use std::{
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

use ares_core::SlicedPlate;
use clap::ArgMatches;

use crate::{args::DirectSliceArgs, diagnostics::DiagnosticLog, failure::CliFailure};

pub(crate) fn resolve_actions(args: &mut DirectSliceArgs, matches: &ArgMatches) {
    if !args.mstpp.is_empty()
        && !super::inputs::selects_single_stl(args)
        && !crate::args::saved_transform::supports_saved_slice(args)
    {
        clap::Error::raw(
            clap::error::ErrorKind::ArgumentConflict,
            "--mstpp requires single direct STL or saved project slicing",
        )
        .exit();
    }
    // Config.cpp:1865–1869, OrcaSlicer.cpp:6297,6394–6397: the first
    // occurrence positions the action; the final scalar value is used.
    let after_slice = |id| {
        matches
            .index_of(id)
            .zip(matches.index_of("selection"))
            .is_some_and(|(limit, slice)| limit > slice)
    };
    if after_slice("mtcpp") {
        args.mtcpp = None;
    }
    if after_slice("mstpp") {
        args.mstpp.clear();
    }
}

#[derive(Clone, Copy)]
pub(crate) struct SliceTimer {
    limit: i32,
    started: i64,
}

impl SliceTimer {
    pub(crate) fn start(limit: i32) -> Option<Self> {
        (limit != 0).then(|| Self {
            limit,
            started: wall_clock_seconds(),
        })
    }

    pub(crate) fn check(
        self,
        output: &Path,
        diagnostics: &mut DiagnosticLog,
        completed: &mut Vec<(u32, SlicedPlate)>,
    ) -> Result<(), CliFailure> {
        let seconds = wall_clock_seconds() - self.started;
        if seconds <= i64::from(self.limit) {
            return Ok(());
        }
        let (id, plate) = completed.last().expect("the timed plate was published");
        let limit = self.limit;
        let warning =
            format!("plate {id}'s slice time {seconds} exceeds the limit {limit}, return error.");
        diagnostics.error(format_args!("{warning}"));
        Err(CliFailure::slicing_time_exceeds_limit(
            output,
            (
                *id,
                (
                    plate.layer_height,
                    plate.wall_loops,
                    plate.sparse_infill_density,
                ),
            ),
            (seconds, warning),
            std::mem::take(completed),
        ))
    }
}

fn wall_clock_seconds() -> i64 {
    // libslic3r/Time.cpp:get_current_time_utc takes a whole-second wall-clock sample.
    match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(duration) => duration.as_secs() as i64,
        Err(error) => -(error.duration().as_secs() as i64),
    }
}
