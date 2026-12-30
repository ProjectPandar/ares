use crate::PlacementNotices;
use crate::print::warnings::{BedFilamentMismatch, ValidationWarning, WarningLink};

use super::SliceError;

/// Validation link target and warnings collected before the error; boxed so
/// `SliceError` keeps its existing size for `Result<_, SliceError>` callers.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ValidationData {
    pub link: Option<WarningLink>,
    pub warnings: Vec<ValidationWarning>,
    pub bed_filament: Option<BedFilamentMismatch>,
    pub placement: Option<PlacementNotices>,
}

impl ValidationData {
    pub fn new(link: Option<WarningLink>) -> Self {
        Self {
            link,
            warnings: Vec::new(),
            bed_filament: None,
            placement: None,
        }
    }

    pub fn bed_filament(&self) -> Option<&BedFilamentMismatch> {
        self.bed_filament.as_ref()
    }
}

impl SliceError {
    fn validation(&self) -> Option<&ValidationData> {
        match self {
            Self::Validate { validation, .. }
            | Self::SequentialPrintCollision { validation, .. }
            | Self::FilamentsDifferentTemperature { validation, .. }
            | Self::LayeredPrintCollision { validation, .. } => Some(validation),
            _ => None,
        }
    }

    fn validation_mut(&mut self) -> Option<&mut ValidationData> {
        match self {
            Self::Validate { validation, .. }
            | Self::SequentialPrintCollision { validation, .. }
            | Self::FilamentsDifferentTemperature { validation, .. }
            | Self::LayeredPrintCollision { validation, .. } => Some(validation),
            _ => None,
        }
    }

    /// Warnings collected before this validation error stopped validation
    /// (`Plater.cpp:11519-11521,22931-22932`). Non-validation errors have none.
    pub fn validation_warnings(&self) -> &[ValidationWarning] {
        self.validation()
            .map_or(&[], |validation| validation.warnings.as_slice())
    }

    /// Native `StringObjectException.object`/`opt_key` link for a validation error.
    pub fn warning_link(&self) -> Option<&WarningLink> {
        self.validation()
            .and_then(|validation| validation.link.as_ref())
    }

    /// Bed/filament `StringObjectException` parameters of this validation error.
    pub fn validation_bed_filament(&self) -> Option<&BedFilamentMismatch> {
        self.validation().and_then(ValidationData::bed_filament)
    }

    pub fn is_validation_error(&self) -> bool {
        self.validation().is_some()
    }

    pub fn validation_placement(&self) -> Option<&PlacementNotices> {
        self.validation()
            .and_then(|validation| validation.placement.as_ref())
    }

    pub fn with_validation_placement(mut self, placement: PlacementNotices) -> Self {
        if let Some(validation) = self.validation_mut() {
            validation.placement = Some(placement);
        }
        self
    }

    pub fn with_validation_bed_filament(mut self, bed_filament: BedFilamentMismatch) -> Self {
        if let Some(validation) = self.validation_mut() {
            validation.bed_filament = Some(bed_filament);
        }
        self
    }

    /// Attaches warnings accumulated before this validation error.
    pub fn with_validation_warnings(mut self, warnings: Vec<ValidationWarning>) -> Self {
        if let Some(validation) = self.validation_mut() {
            validation.warnings = warnings;
        }
        self
    }
}
