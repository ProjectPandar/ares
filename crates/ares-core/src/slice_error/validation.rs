use crate::print::warnings::{BedFilamentMismatch, ValidationWarning, WarningLink};

use super::SliceError;

/// Validation link target and warnings collected before the error; boxed so
/// `SliceError` keeps its existing size for `Result<_, SliceError>` callers.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ValidationData {
    pub link: Option<WarningLink>,
    pub warnings: Vec<ValidationWarning>,
    pub bed_filament: Option<BedFilamentMismatch>,
}

impl ValidationData {
    pub fn new(link: Option<WarningLink>) -> Self {
        Self {
            link,
            warnings: Vec::new(),
            bed_filament: None,
        }
    }

    pub fn bed_filament(&self) -> Option<&BedFilamentMismatch> {
        self.bed_filament.as_ref()
    }
}

impl SliceError {
    /// Warnings collected before this validation error stopped validation
    /// (`Plater.cpp:11519-11521,22931-22932`). Non-validation errors have none.
    pub fn validation_warnings(&self) -> &[ValidationWarning] {
        match self {
            Self::Validate { validation, .. }
            | Self::SequentialPrintCollision { validation, .. }
            | Self::FilamentsDifferentTemperature { validation, .. }
            | Self::LayeredPrintCollision { validation, .. } => &validation.warnings,
            _ => &[],
        }
    }

    /// Native `StringObjectException.object`/`opt_key` link for a validation error.
    pub fn warning_link(&self) -> Option<&WarningLink> {
        match self {
            Self::Validate { validation, .. }
            | Self::SequentialPrintCollision { validation, .. }
            | Self::FilamentsDifferentTemperature { validation, .. }
            | Self::LayeredPrintCollision { validation, .. } => validation.link.as_ref(),
            _ => None,
        }
    }

    /// Bed/filament `StringObjectException` parameters of this validation error.
    pub fn validation_bed_filament(&self) -> Option<&BedFilamentMismatch> {
        match self {
            Self::Validate { validation, .. }
            | Self::SequentialPrintCollision { validation, .. }
            | Self::FilamentsDifferentTemperature { validation, .. }
            | Self::LayeredPrintCollision { validation, .. } => validation.bed_filament.as_ref(),
            _ => None,
        }
    }

    pub fn is_validation_error(&self) -> bool {
        matches!(
            self,
            Self::Validate { .. }
                | Self::SequentialPrintCollision { .. }
                | Self::FilamentsDifferentTemperature { .. }
                | Self::LayeredPrintCollision { .. }
        )
    }

    pub fn with_validation_bed_filament(mut self, bed_filament: BedFilamentMismatch) -> Self {
        match &mut self {
            Self::Validate { validation, .. }
            | Self::SequentialPrintCollision { validation, .. }
            | Self::FilamentsDifferentTemperature { validation, .. }
            | Self::LayeredPrintCollision { validation, .. } => {
                validation.bed_filament = Some(bed_filament);
            }
            _ => {}
        }
        self
    }

    /// Attaches warnings accumulated before this validation error.
    pub fn with_validation_warnings(mut self, warnings: Vec<ValidationWarning>) -> Self {
        match &mut self {
            Self::Validate { validation, .. }
            | Self::SequentialPrintCollision { validation, .. }
            | Self::FilamentsDifferentTemperature { validation, .. }
            | Self::LayeredPrintCollision { validation, .. } => validation.warnings = warnings,
            _ => {}
        }
        self
    }
}
