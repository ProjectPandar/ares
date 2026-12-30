use ares_core::SlicedPlate;

use super::CliFailure;

/// What a successful slice action produced, kept in memory for later
/// `--load-slicedata`/`--export-slicedata` conflict failures instead of
/// parsing result.json back from disk.
#[derive(Default)]
pub(crate) struct SliceOutcome {
    pub(crate) completed: Vec<(u32, SlicedPlate)>,
    #[cfg(target_os = "linux")]
    pub(crate) warnings: Vec<crate::result_json::CliWarning>,
    pub(crate) layer_height: f64,
    pub(crate) wall_loops: i32,
    pub(crate) sparse_infill_density: f64,
    pub(crate) upward_machines: Vec<String>,
    pub(crate) downward_machines: Vec<String>,
    pub(crate) report_written: bool,
}

impl SliceOutcome {
    pub(crate) fn empty() -> Self {
        Self::new(
            Vec::new(),
            #[cfg(target_os = "linux")]
            Vec::new(),
            Vec::new(),
            Vec::new(),
        )
    }

    pub(crate) fn unreported(
        warnings: &mut crate::PositionalWarnings,
        upward_machines: Vec<String>,
    ) -> Self {
        #[cfg(not(target_os = "linux"))]
        let _ = warnings;
        let mut outcome = Self::new(
            Vec::new(),
            #[cfg(target_os = "linux")]
            warnings.take(),
            upward_machines,
            Vec::new(),
        );
        outcome.report_written = false;
        outcome
    }

    #[cfg(target_os = "linux")]
    pub(crate) fn new(
        completed: Vec<(u32, SlicedPlate)>,
        warnings: Vec<crate::result_json::CliWarning>,
        upward_machines: Vec<String>,
        downward_machines: Vec<String>,
    ) -> Self {
        let (layer_height, wall_loops, sparse_infill_density) =
            completed.last().map_or((0.0, 0, 0.0), |(_, plate)| {
                (
                    plate.layer_height,
                    plate.wall_loops,
                    plate.sparse_infill_density,
                )
            });
        Self {
            completed,
            warnings,
            layer_height,
            wall_loops,
            sparse_infill_density,
            upward_machines,
            downward_machines,
            report_written: true,
        }
    }

    #[cfg(not(target_os = "linux"))]
    pub(crate) fn new(
        completed: Vec<(u32, SlicedPlate)>,
        upward_machines: Vec<String>,
        downward_machines: Vec<String>,
    ) -> Self {
        let (layer_height, wall_loops, sparse_infill_density) =
            completed.last().map_or((0.0, 0, 0.0), |(_, plate)| {
                (
                    plate.layer_height,
                    plate.wall_loops,
                    plate.sparse_infill_density,
                )
            });
        Self {
            completed,
            layer_height,
            wall_loops,
            sparse_infill_density,
            upward_machines,
            downward_machines,
            report_written: true,
        }
    }
}

impl CliFailure {
    pub(crate) fn slicedata_conflict_after_slice(
        #[cfg(target_os = "linux")] output: &std::path::Path,
        outcome: &SliceOutcome,
    ) -> Self {
        let failure = Self::invalid_parameters(
            #[cfg(target_os = "linux")]
            output,
            String::new(),
        );
        failure.with_slice_outcome(outcome)
    }

    pub(crate) fn with_slice_outcome(self, outcome: &SliceOutcome) -> Self {
        #[cfg(target_os = "linux")]
        let result = {
            let mut failure = self;
            let Self::Family(family) = &mut failure else {
                return failure;
            };
            family.layer_height = outcome.layer_height;
            family.wall_loops = outcome.wall_loops;
            family.sparse_infill_density = outcome.sparse_infill_density;
            family.upward_machines = outcome.upward_machines.clone();
            family.downward_machines = outcome.downward_machines.clone();
            family.completed.extend(
                outcome.completed.iter().map(|(id, plate)| {
                    crate::result_json::SlicedPlateEntry::from_plate(*id, plate)
                }),
            );
            family.warnings.extend(outcome.warnings.clone());
            for (id, plate) in &outcome.completed {
                family.warnings.extend(crate::result_json::slicing_warnings(
                    *id,
                    plate.warnings.clone(),
                ));
            }
            failure
        };
        #[cfg(not(target_os = "linux"))]
        let result = {
            let _ = (
                &outcome.completed,
                outcome.layer_height,
                outcome.wall_loops,
                outcome.sparse_infill_density,
                &outcome.upward_machines,
                &outcome.downward_machines,
            );
            self
        };
        result
    }
}
