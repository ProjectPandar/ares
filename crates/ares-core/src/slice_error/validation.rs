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
            Self::WithValidation { validation, .. } => &validation.warnings,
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
            Self::WithValidation { error, validation } => {
                validation.link.as_ref().or_else(|| error.warning_link())
            }
            _ => None,
        }
    }

    /// Borrows the wrapped error after removing any validation wrapper.
    pub fn inner(&self) -> &Self {
        match self {
            Self::WithValidation { error, .. } => error.inner(),
            other => other,
        }
    }

    /// Returns the wrapped error after removing any validation wrapper.
    pub fn into_inner(self) -> Self {
        match self {
            Self::WithValidation { error, .. } => error.into_inner(),
            other => other,
        }
    }

    /// Attaches warnings accumulated before this validation error.
    pub fn with_validation_warnings(mut self, warnings: Vec<ValidationWarning>) -> Self {
        if warnings.is_empty() {
            return self;
        }
        if matches!(
            self,
            Self::Validate { .. }
                | Self::SequentialPrintCollision { .. }
                | Self::FilamentsDifferentTemperature { .. }
                | Self::LayeredPrintCollision { .. }
        ) {
            match &mut self {
                Self::Validate { validation, .. }
                | Self::SequentialPrintCollision { validation, .. }
                | Self::FilamentsDifferentTemperature { validation, .. }
                | Self::LayeredPrintCollision { validation, .. } => validation.warnings = warnings,
                _ => {}
            }
            return self;
        }
        Self::WithValidation {
            error: Box::new(self),
            validation: Box::new(ValidationData {
                link: None,
                warnings,
            }),
        }
    }
}
