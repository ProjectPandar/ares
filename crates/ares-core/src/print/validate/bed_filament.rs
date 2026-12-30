//! Print.cpp:2779–2806: current-bed compatibility of used logical filaments.
use crate::{
    BedFilamentMismatch, PrintValidationKind, ProjectSettings, ValidationWarning,
    options::ProjectBedType,
};

pub(super) struct BedFilamentError {
    pub(super) kind: PrintValidationKind,
    pub(super) message: String,
    pub(super) bed_filament: BedFilamentMismatch,
}

pub(super) fn validate(
    settings: &ProjectSettings,
    bbl: bool,
    used: &[usize],
    plate_number: u32,
) -> Result<Vec<ValidationWarning>, BedFilamentError> {
    if !bbl && !settings.printer.gcode.support_multi_bed_types.0 {
        return Ok(Vec::new());
    }
    let temperatures = &settings.filament.print;
    let (bed, values) = match settings.project.print.curr_bed_type {
        ProjectBedType::SupertackPlate => ("Supertack Plate", &temperatures.supertack_plate_temp),
        ProjectBedType::CoolPlate => ("Cool Plate", &temperatures.cool_plate_temp),
        ProjectBedType::TexturedCoolPlate => (
            "Textured Cool Plate",
            &temperatures.textured_cool_plate_temp,
        ),
        ProjectBedType::EngineeringPlate => ("Engineering Plate", &temperatures.eng_plate_temp),
        ProjectBedType::HighTempPlate => ("High Temp Plate", &temperatures.hot_plate_temp),
        ProjectBedType::TexturedPeiPlate => {
            ("Textured PEI Plate", &temperatures.textured_plate_temp)
        }
        // Accepted deviation: preserve the existing public diagnostic, not native UB.
        ProjectBedType::DefaultPlate => {
            return Err(BedFilamentError {
                kind: PrintValidationKind::Generic,
                message: "curr_bed_type Default Plate has no first-layer temperature".to_owned(),
                bed_filament: BedFilamentMismatch {
                    plate: plate_number,
                    bed: "Default Plate".to_owned(),
                    filament: used.first().map_or(1, |filament| *filament as u32 + 1),
                    warning: false,
                },
            });
        }
    };
    // Print::extruders() supplies sorted/deduplicated logical indices. No map.
    let mut warnings = Vec::new();
    for &filament in used {
        if values.0.get(filament).unwrap_or(&values.0[0]).0 == 0 {
            let message = format!(
                "Plate {plate_number}: {bed} does not support filament {}\n",
                filament + 1
            );
            let bed_filament = BedFilamentMismatch {
                plate: plate_number,
                bed: bed.to_owned(),
                filament: filament as u32 + 1,
                warning: !bbl,
            };
            if bbl {
                return Err(BedFilamentError {
                    kind: PrintValidationKind::FilamentNotMatchBedType,
                    message,
                    bed_filament,
                });
            }
            // v2.5.5 43c34c8c: non-BBL with support_multi_bed_types warns
            // instead of refusing, as zero can mean an unheated bed.
            let mut warning = ValidationWarning::from_check(message, None, None);
            warning.bed_filament = Some(bed_filament);
            warnings.push(warning);
        }
    }
    Ok(warnings)
}
