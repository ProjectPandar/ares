use super::SlicerContext;

/// Errors encountered while generating and processing saved project G-code.
pub enum GCodeDiagnostic<'a> {
    InvalidTool(&'a str),
    HybridNozzle,
}

/// Reports tree-support warnings emitted by the shipping profile path.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TreeSupportDiagnostic {
    NotPrecalculatedPlaceableAreas { radius: i64, layer: usize },
    NotPrecalculatedCollision,
    NotPrecalculatedHolefreeCollision,
    NotPrecalculatedAvoidance { to_model: bool },
    NotPrecalculatedWallRestriction { minimum_xy: bool },
    PotentiallyLostBranch,
}

/// Warning-level saved project load and arrange records rendered by the CLI.
#[derive(Clone, Debug, PartialEq)]
pub enum SavedProjectDiagnostic {
    FilamentSelfIndexRegenerated {
        min: i64,
        max: i64,
        count: usize,
        size: usize,
    },
    LoadSlicedataShrink,
    LoadGroupDone,
    SpiralDuplicateSkipped,
    WipeTowerPositionReuse {
        plate: usize,
        x: usize,
        y: usize,
    },
    WipeTowerMoved {
        plate: usize,
        x: f64,
        y: f64,
        overlaps_objects: bool,
    },
    PrinterVariantOptionMissing {
        key: &'static str,
    },
    PrinterVariantOptionOutOfRange {
        key: &'static str,
        slot: usize,
    },
    NoFilamentColors,
    FilamentColorsCountZero,
    OnlyOneFilamentColour {
        count: usize,
    },
    DisableWipeTowerSmoothTimelapse,
    DisableWipeTowerSingleMappedFilament,
    BedReduction {
        old: [i32; 3],
        new: [i32; 3],
    },
    SkipModifiedGCode {
        plate: i32,
        extra: String,
    },
    NozzleInfoFallback,
    ArrangeDropWipeTower,
    ArrangeCannotFit,
    NozzleGroupBuildFailed,
    MissingNozzleGroup {
        filament: usize,
        layer: i32,
        line: i32,
    },
}

impl<'a> SlicerContext<'a> {
    /// Receives saved-project diagnostics produced while loading and arranging.
    #[must_use]
    pub fn with_saved_project_diagnostic(
        mut self,
        callback: &'a dyn Fn(SavedProjectDiagnostic),
    ) -> Self {
        self.saved_project_diagnostic = Some(callback);
        self
    }

    pub(crate) fn saved_project_diagnostic_callback(
        &self,
    ) -> Option<&'a dyn Fn(SavedProjectDiagnostic)> {
        self.saved_project_diagnostic
    }
}
