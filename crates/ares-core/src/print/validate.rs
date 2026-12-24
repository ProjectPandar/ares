//! `Print.cpp:1524-1556,1627-1781::Print::validate` (OrcaSlicer v2.4.2):
//! applied height/width bounds, extruder addressing, then bed compatibility.
mod adaptive_pa;
mod bed_filament;
mod belt_brim;
pub(crate) mod compacted_tower;
mod estimated_tower;
mod extrusion_width;
mod extrusions;
mod identity;
mod imex;
mod layered_clearance;
mod layered_exclusion;
mod layered_wrapping;
mod mixed_temperature;
mod mixed_tower_filament;
mod sequential_clearance;
mod tower;

pub(crate) use identity::project_is_bbl;

use std::sync::OnceLock;

use regex::Regex;

use crate::{
    ConfigOverrides, GCodeFlavor, ObjectRef, PrintValidationKind, ProcessPrintSequence, Project,
    ProjectSettings, SliceError, SliceOptions, ValidationWarning, WarningLink,
    geometry::CoordinateScale,
    project::effective_config::{
        resolve_bounded_project_config, types::BoundedResolvedProjectConfig,
    },
};

/// Applied nozzle, extruder-addressing and bed slices of `Print.hpp:935::Print::validate`.
/// Returns the upstream diagnostic and kind in the `Validate` family. The
/// result.json carries the `sliced_info` values populated at the validate
/// point (`OrcaSlicer.cpp:5981-5987`) — the f32-stored layer height and
/// density widen to f64 like upstream's ConfigOptionFloat/Percent reads.
pub fn validate_print(settings: &ProjectSettings, bbl_printer: bool) -> Result<(), SliceError> {
    let into_validate = |error: SliceError| into_validate_message(error, settings, 1);
    let usage = extrusion_width::flat_usage(settings);
    extrusions::validate(settings, &usage.supported_used_filaments, 1)?;
    extrusion_width::flat_validate(settings, &usage, bbl_printer).map_err(into_validate)?;
    validate_layer_templates(settings, bbl_printer, 1).map_err(into_validate)?;
    bed_filament::validate(settings, bbl_printer, &usage.supported_used_filaments, 1)
        .map_err(|(kind, message)| validation_error(settings, kind, message, 1))
}

fn validate_layer_templates(
    settings: &ProjectSettings,
    bbl_printer: bool,
    plate: u32,
) -> Result<(), SliceError> {
    let gcode = &settings.printer.gcode;
    layer_gcode(
        gcode.use_relative_e_distances.0,
        gcode.gcode_flavor,
        bbl_printer,
        &gcode.before_layer_change_gcode.0,
        &gcode.layer_change_gcode.0,
    )
    .map_err(|(option_key, message)| {
        validation_error_link(
            settings,
            PrintValidationKind::Generic,
            message,
            plate,
            Some(WarningLink::option(option_key)),
        )
    })
}

/// Validate an option-only STL using its completed print configuration.
pub fn validate_stl(input: impl AsRef<[u8]>, options: &SliceOptions) -> Result<(), SliceError> {
    use crate::project_slice::option_stl::{self, byte_api_error};

    let (project, _) =
        option_stl::load(input.as_ref(), "input.stl", options).map_err(byte_api_error)?;
    project
        .settings()
        .validate_loaded_config(&project.documents().project_settings_raw, true)?;
    validate_loaded_project(project, None, None).map_err(byte_api_error)
}

/// Apply project configuration and validate before an independent processing call.
pub fn validate_project_plate(
    input: impl AsRef<[u8]>,
    plate: Option<u32>,
    overrides: &ConfigOverrides,
) -> Result<(), SliceError> {
    overrides.validate_cli_config()?;
    let mut project = crate::project::load_project_with(input, overrides)?;
    project
        .settings()
        .validate_loaded_config(&project.documents().project_settings_raw, true)?;
    let filament_count = project.cli_filament_count();
    project.initialize_cli_loaded_project_config(filament_count, true);
    validate_loaded_project(project, plate, None)
}

pub(crate) fn validate_loaded_project(
    project: Project,
    plate: Option<u32>,
    selected_printer: Option<&str>,
) -> Result<(), SliceError> {
    let project = project.select_plate(plate)?;
    let plate = project.first_plate_id();
    let resolved = resolve_bounded_project_config(&project)?;
    validate_applied_project(&project, &resolved, plate, selected_printer, false).map(|_| ())
}

pub(crate) fn validate_applied_project(
    project: &Project,
    resolved: &BoundedResolvedProjectConfig,
    plate_number: u32,
    selected_printer: Option<&str>,
    allow_mix_temp: bool,
) -> Result<Vec<ValidationWarning>, SliceError> {
    let mut warnings = Vec::new();
    let result: Result<(), SliceError> = (|| {
        let settings = &resolved.views.full;
        let into_validate =
            |error: SliceError| into_validate_message(error, settings, plate_number);
        // Print.cpp:1993-2011: used extruders and filament flow ratios.
        extrusions::validate(
            settings,
            &resolved.usage.supported_used_filaments,
            plate_number as usize,
        )?;
        let bbl = project_is_bbl(
            settings,
            &project.documents().project_settings_raw,
            selected_printer,
        )?;
        // Print.cpp:2021-2142: IMEX before belt and filament temperatures.
        if let Some(reason) =
            imex::block_reason(project, resolved, &project.documents().project_settings_raw)
        {
            return Err(validation_error_link(
                settings,
                PrintValidationKind::Generic,
                reason.message,
                plate_number,
                reason.link,
            ));
        }
        // Print.cpp:2145-2200: belt admission and brim warnings.
        crate::project_slice::validate_belt_printer(project, resolved)?;
        warnings.extend(belt_brim::warnings(project, resolved));
        // Print.cpp:2226-2236: multi-filament nozzle temperatures.
        mixed_temperature::validate(project, resolved, plate_number, allow_mix_temp)?;
        // Print.cpp:2238-2276: by-object clearance, or layered clearance + compacted tower.
        sequential_clearance::validate(project, resolved, plate_number, bbl)?;
        let scale =
            CoordinateScale::from_printable_area(&settings.printer.remaining.printable_area);
        let layered = layered_clearance::Context {
            project,
            resolved,
            plate_number,
            is_bbl: bbl,
            scale,
        };
        let mut layered_warning = String::new();
        let mut layered_link: Option<ObjectRef> = None;
        let layered_hulls = if layered_clearance::applies(resolved) {
            layered.validate(&mut layered_warning, &mut layered_link)?
        } else {
            Vec::new()
        };
        let compacted_estimate = if layered_clearance::applies(resolved) {
            estimated_tower::validate(&layered, &layered_hulls, &mut layered_warning)?
        } else {
            None
        };
        if !layered_warning.is_empty() {
            warnings.push(ValidationWarning::from_check(
                layered_warning,
                None,
                layered_link,
            ));
        }
        if let Some(estimate) = compacted_estimate {
            compacted_tower::validate(project, resolved, plate_number, scale, estimate)?;
        }
        // Print.cpp:2324-2348: spiral-vase admission.
        validate_spiral_copies(project, resolved, plate_number)?;
        // Print.cpp:2365-2439: print height and Organic variable layers.
        crate::project_slice::validate_layer_heights(project, resolved, plate_number)?;
        // Print.cpp:2441-2451: mixed wipe-tower filament.
        mixed_tower_filament::validate(project, resolved, plate_number)?;
        // Print.cpp:2453-2561: tower/belt-purge checks and warnings.
        tower::validate(project, resolved, plate_number, &mut warnings)?;
        // Print.cpp:2583-2720: nozzle-dependent widths.
        extrusion_width::applied(project, resolved, bbl, plate_number).map_err(into_validate)?;
        // Print.cpp:2723-2777: layer-change G92 E0 templates.
        validate_layer_templates(settings, bbl, plate_number).map_err(into_validate)?;
        // Print.cpp:2779-2806: current-bed compatibility.
        bed_filament::validate(
            settings,
            bbl,
            &resolved.usage.supported_used_filaments,
            plate_number,
        )
        .map_err(|(kind, message)| validation_error(settings, kind, message, plate_number))?;
        if let Some(warning) = adaptive_pa::warnings(resolved) {
            warnings.push(warning);
        }
        Ok(())
    })();
    match result {
        Ok(()) => Ok(warnings),
        Err(error) => Err(error.with_validation_warnings(warnings)),
    }
}

// Print.cpp:2323–2347: copy count applies only outside ByObject; mixed
// filaments and first-object region compatibility always apply.
pub(crate) fn validate_spiral_copies(
    project: &Project,
    resolved: &BoundedResolvedProjectConfig,
    plate_number: u32,
) -> Result<(), SliceError> {
    let settings = &resolved.views.full;
    let print = &settings.process.print;
    if !print.spiral_mode.0 {
        return Ok(());
    }
    let total_copies_count: usize = resolved
        .objects
        .iter()
        .flat_map(|object| &object.print_objects)
        .map(|object| object.instance_indices.len())
        .sum();
    if print.print_sequence != ProcessPrintSequence::ByObject && total_copies_count > 1 {
        return Err(validation_error_link(
            settings,
            PrintValidationKind::Generic,
            "Please select \"By object\" print sequence to print multiple objects in spiral vase mode."
                .to_owned(),
            plate_number,
            Some(WarningLink::option("spiral_mode")),
        ));
    }
    let extruders = crate::project_slice::extruders::collect_project_object_extruders(
        project.objects(),
        &resolved.objects,
        resolved.logical_filament_count,
    );
    // `collect_project_object_extruders` yields zero-based logical slot
    // indices; upstream indexes `filament_is_mixed[ext]` directly.
    let raw = &project.documents().project_settings_raw;
    let uses_mixed_filament = extruders
        .iter()
        .flatten()
        .any(|&slot| crate::options::slot_is_mixed(raw, slot));
    if uses_mixed_filament {
        return Err(spiral_material_error(settings, plate_number));
    }
    if let Some(first) = resolved.objects.first()
        && first.all_regions.len() > 1
        && first.all_regions[1..].iter().any(|other| {
            !crate::project_slice::is_perimeter_compatible(
                &first.all_regions[0],
                other,
                &resolved.applied_filament_map.0,
            )
        })
    {
        return Err(spiral_material_error(settings, plate_number));
    }
    Ok(())
}

const SPIRAL_MATERIAL_ERROR: &str =
    "Spiral (vase) mode does not work when an object contains more than one material.";

fn spiral_material_error(settings: &ProjectSettings, plate_number: u32) -> SliceError {
    validation_error_link(
        settings,
        PrintValidationKind::Generic,
        SPIRAL_MATERIAL_ERROR.to_owned(),
        plate_number,
        Some(WarningLink::option("spiral_mode")),
    )
}

fn into_validate_message(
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

pub(super) fn validation_error(
    settings: &ProjectSettings,
    kind: PrintValidationKind,
    message: String,
    plate_index: u32,
) -> SliceError {
    validation_error_link(settings, kind, message, plate_index, None)
}

pub(super) fn validation_error_link(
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

const MISSING_RESET: &str = "Relative extruder addressing requires resetting the extruder position at each layer to prevent loss of floating point accuracy. Add \"G92 E0\" to layer_gcode.";

pub(crate) fn layer_gcode(
    relative: bool,
    flavor: GCodeFlavor,
    bbl_printer: bool,
    before: &str,
    layer: &str,
) -> Result<(), (&'static str, String)> {
    static ANY: OnceLock<Regex> = OnceLock::new();
    static EXACT: OnceLock<Regex> = OnceLock::new();
    let any = ANY.get_or_init(|| {
        Regex::new(r"(?ms)^[ \t]*[gG]92[ \t]*[eE](0(\.0*)?|\.0+)[ \t]*(;.*)?$")
            .expect("upstream G92 E0 regex")
    });
    let before_any = any.is_match(before);
    let layer_any = any.is_match(layer);
    if relative {
        let exact = EXACT.get_or_init(|| {
            Regex::new(r"(?ms)^[ \t]*G92[ \t]*E(0(\.0*)?|\.0+)[ \t]*(;.*)?$")
                .expect("upstream uppercase G92 E0 regex")
        });
        let before_exact = exact.is_match(before);
        let layer_exact = exact.is_match(layer);
        if before_any && !before_exact {
            return Err((
                "before_layer_change_gcode",
                "\"G92 E0\" was found in before_layer_change_gcode, but the G or E are not uppercase. Please change them to the exact uppercase \"G92 E0\".".to_owned(),
            ));
        }
        if layer_any && !layer_exact {
            return Err((
                "layer_change_gcode",
                "\"G92 E0\" was found in layer_change_gcode, but the G or E are not uppercase. Please change them to the exact uppercase \"G92 E0\".".to_owned(),
            ));
        }
        if matches!(
            flavor,
            GCodeFlavor::MarlinLegacy | GCodeFlavor::MarlinFirmware
        ) && !bbl_printer
            && !before_exact
            && !layer_exact
        {
            return Err(("before_layer_change_gcode", MISSING_RESET.to_owned()));
        }
    } else if before_any {
        return Err((
            "before_layer_change_gcode",
            "\"G92 E0\" was found in before_layer_change_gcode, which is incompatible with absolute extruder addressing.".to_owned(),
        ));
    } else if layer_any {
        return Err((
            "layer_change_gcode",
            "\"G92 E0\" was found in layer_change_gcode, which is incompatible with absolute extruder addressing.".to_owned(),
        ));
    }
    Ok(())
}

/// `OrcaSlicer.cpp:6043-6059`: configured model, selected printer, system printer.
pub(crate) fn is_bbl_printer(model: &str, selected: &str, system: &str) -> bool {
    let name = if !model.is_empty() {
        model
    } else if !selected.is_empty() {
        selected
    } else {
        system
    };
    name.starts_with("Bambu Lab")
}
