use crate::print::warnings::{ValidationWarning, WarningLink};

use super::SliceError;

/// Validation link target and warnings collected before the error; boxed so
/// `SliceError` keeps its existing size for `Result<_, SliceError>` callers.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ValidationData {
    pub link: Option<WarningLink>,
    pub warnings: Vec<ValidationWarning>,
}

impl ValidationData {
    pub fn new(link: Option<WarningLink>) -> Self {
        Self {
            link,
            warnings: Vec::new(),
        }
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
