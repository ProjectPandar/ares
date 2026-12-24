use std::fmt;

#[derive(Clone, Debug, PartialEq)]
pub enum PresetAdmissionReason {
    NotFound,
    Ambiguous,
    TypeAmbiguous,
    TypeUnresolved,
    SourceNotInstantiated,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PresetAdmissionError {
    pub kind: String,
    pub source: String,
    pub reason: PresetAdmissionReason,
}

impl fmt::Display for PresetAdmissionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.reason {
            PresetAdmissionReason::NotFound => {
                f.write_str("Preset was not found in the loaded bundle")
            }
            PresetAdmissionReason::Ambiguous => f.write_str("Preset identity is ambiguous"),
            PresetAdmissionReason::TypeAmbiguous => f.write_str("Preset type is ambiguous"),
            PresetAdmissionReason::TypeUnresolved => {
                f.write_str("Preset type could not be resolved")
            }
            PresetAdmissionReason::SourceNotInstantiated => {
                f.write_str("Source file is not an instantiated preset in its vendor manifest")
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrintValidationKind {
    Generic,
    FilamentNotMatchBedType,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlowSpacingError {
    NegativeSpacing,
    InvalidSpacing,
}

impl fmt::Display for FlowSpacingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NegativeSpacing => f.write_str(
                "Flow::spacing() produced negative spacing. Did you set some extrusion width too small?",
            ),
            Self::InvalidSpacing => f.write_str(
                "Invalid spacing supplied to Flow::with_spacing(), check your layer height and extrusion width.",
            ),
        }
    }
}
