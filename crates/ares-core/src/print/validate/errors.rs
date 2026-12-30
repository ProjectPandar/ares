//! Validation error constructors and `StringObjectException` message mapping.

use crate::{BedFilamentMismatch, PrintValidationKind, ProjectSettings, SliceError, WarningLink};

pub(super) const SPIRAL_MATERIAL_ERROR: &str =
    "Spiral (vase) mode does not work when an object contains more than one material.";

pub(crate) fn spiral_material_error(settings: &ProjectSettings, plate_number: u32) -> SliceError {
    validation_error_link(
        settings,
        PrintValidationKind::Generic,
        SPIRAL_MATERIAL_ERROR.to_owned(),
        plate_number,
        Some(WarningLink::option("spiral_mode")),
    )
}

pub(crate) fn into_validate_message(
    error: SliceError,
    settings: &ProjectSettings,
    plate_index: u32,
) -> SliceError {
    match error {
        SliceError::InvalidInput(message) => {
            validation_error(settings, PrintValidationKind::Generic, message, plate_index)
        }
        other => other,
    }
}

pub(crate) fn validation_error(
    settings: &ProjectSettings,
    kind: PrintValidationKind,
    message: String,
    plate_index: u32,
) -> SliceError {
    validation_error_link(settings, kind, message, plate_index, None)
}

pub(crate) fn validation_error_bed(
    settings: &ProjectSettings,
    kind: PrintValidationKind,
    message: String,
    plate_index: u32,
    bed_filament: Option<BedFilamentMismatch>,
) -> SliceError {
    let error = validation_error(settings, kind, message, plate_index);
    match bed_filament {
        Some(bed_filament) => error.with_validation_bed_filament(bed_filament),
        None => error,
    }
}

pub(crate) fn validation_error_link(
    settings: &ProjectSettings,
    kind: PrintValidationKind,
    message: String,
    plate_index: u32,
    link: Option<WarningLink>,
) -> SliceError {
    SliceError::Validate {
        kind,
        message,
        plate_index,
        layer_height: f64::from(settings.process.object.layer_height.0 as f32),
        wall_loops: settings.process.region.wall_loops.0,
        sparse_infill_density: f64::from(settings.process.region.sparse_infill_density.0 as f32),
        validation: Box::new(crate::ValidationData::new(link)),
    }
}
