//! `Print.cpp:1524-1556,1627-1781::Print::validate` (OrcaSlicer v2.4.2):
//! applied height/width bounds, extruder addressing, then bed compatibility.
mod adaptive_pa;
mod bed_filament;
mod belt_warnings;
pub(crate) mod compacted_tower;
mod errors;
mod estimated_tower;
mod extrusion_width;
mod extrusions;
mod identity;
pub(crate) mod imex;
mod layered_clearance;
mod layered_exclusion;
mod layered_wrapping;
mod misc_warnings;
mod mixed_temperature;
mod mixed_tower_filament;
mod motion_warning;
mod sequential_clearance;
mod support_warnings;
mod tower;

pub(super) use errors::{
    into_validate_message, spiral_material_error, validation_error, validation_error_bed,
    validation_error_link,
};
pub(crate) use identity::project_is_bbl;

use std::sync::OnceLock;

use regex::Regex;

use crate::{
    GCodeFlavor, ObjectRef, PrintValidationKind, ProcessPrintSequence, Project, ProjectSettings,
    SliceError, ValidationWarning, WarningLink,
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
        .map(|_| ())
        .map_err(|failure| {
            validation_error_bed(
                settings,
                failure.kind,
                failure.message,
                1,
                failure.bed_filament,
            )
        })
}

pub(crate) fn placement_validation_error(
    settings: &ProjectSettings,
    plate: u32,
    message: String,
) -> SliceError {
    validation_error(settings, PrintValidationKind::Generic, message, plate)
}

mod api;
pub use api::{validate_project_plate, validate_stl};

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

pub(crate) fn validate_tower_layering_deferred(
    project: &Project,
    resolved: &BoundedResolvedProjectConfig,
) -> Result<(), SliceError> {
    if tower::wipe_tower_certain_before_slicing(project, resolved) {
        return Ok(());
    }
    match tower::validate_layering(project, resolved) {
        Ok(()) => Ok(()),
        Err(tower::LayeringError::Other(error)) => Err(error),
        Err(tower::LayeringError::Invalid { message, .. }) => Err(SliceError::slicing(
            &resolved.views.full,
            project.first_plate_id(),
            message,
            false,
        )),
    }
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
    // Print.cpp:1990-1991: no print objects means validate returns before the checks.
    if resolved
        .objects
        .iter()
        .all(|object| object.print_objects.is_empty())
    {
        return Ok(Vec::new());
    }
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
        // Print.cpp:2145-2210: belt admission and belt brim warnings.
        crate::project_slice::validate_belt_printer(project, resolved)?;
        warnings.extend(belt_warnings::warnings(project, resolved));
        // Print.cpp:2217-2224: gradient mixed filament without mixed color sublayer.
        if let Some(warning) = misc_warnings::gradient_warning(project, resolved) {
            warnings.push(warning);
        }
        // Print.cpp:2226-2236: multi-filament nozzle temperatures.
        if let Some(warning) =
            mixed_temperature::validate(project, resolved, plate_number, allow_mix_temp)?
        {
            warnings.push(warning);
        }
        // Print.cpp:2238-2276: by-object clearance, or layered clearance + compacted tower.
        sequential_clearance::validate(project, resolved, plate_number, bbl)?;
        let scale = CoordinateScale::Normal;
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
        // Print.cpp:2278-2322: belt purge tower and precise Z / clumping warnings.
        warnings.extend(misc_warnings::belt_purge_warnings(project, resolved));
        warnings.extend(misc_warnings::precise_z_clump_warnings(resolved));
        // Print.cpp:2324-2348: spiral-vase admission.
        validate_spiral_copies(project, resolved, plate_number)?;
        // Print.cpp:2365-2439: print height and Organic variable layers.
        crate::project_slice::validate_layer_heights(project, resolved, plate_number)?;
        // Print.cpp:2441-2451: mixed wipe-tower filament.
        mixed_tower_filament::validate(project, resolved, plate_number)?;
        // Print.cpp:2453-2561: tower/belt-purge checks and warnings.
        tower::validate(project, resolved, plate_number, &mut warnings)?;
        // Print.cpp:2629-2665: support base-pattern and enforcer warnings.
        warnings.extend(support_warnings::warnings(project, resolved)?);
        // Print.cpp:2583-2720: nozzle-dependent widths.
        extrusion_width::applied(project, resolved, bbl, plate_number).map_err(into_validate)?;
        // Print.cpp:2723-2777: layer-change G92 E0 templates.
        validate_layer_templates(settings, bbl, plate_number).map_err(into_validate)?;
        // Print.cpp:2779-2806: current-bed compatibility.
        warnings.extend(
            bed_filament::validate(
                settings,
                bbl,
                &resolved.usage.supported_used_filaments,
                plate_number,
            )
            .map_err(|failure| {
                validation_error_bed(
                    settings,
                    failure.kind,
                    failure.message,
                    plate_number,
                    failure.bed_filament,
                )
            })?,
        );
        if let Some(warning) = misc_warnings::precise_wall_warning(settings) {
            warnings.push(warning);
        }
        if let Some(warning) = adaptive_pa::warnings(resolved) {
            warnings.push(warning);
        }
        if let Some(warning) = motion_warning::warning(resolved) {
            warnings.push(warning);
        }
        if let Some(warning) = misc_warnings::shrinkage_warning(resolved) {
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
    let extruders = crate::project_slice::extruders::collect_object_filaments(
        project.objects(),
        &resolved.objects,
        resolved.logical_filament_count,
    );
    // `collect_object_filaments` yields zero-based logical slot
    // indices; upstream indexes `filament_is_mixed[ext]` directly.
    let raw = &project.documents().project_settings_raw;
    for (resolved_object, object_extruders) in resolved.objects.iter().zip(&extruders) {
        let source = &project.objects()[resolved_object.source_object_index];
        let used_filaments = crate::project_slice::extruders::painted_everywhere_filaments(
            source,
            &resolved_object.object,
        )
        .unwrap_or_else(|| object_extruders.clone());
        if used_filaments.len() > 1
            || used_filaments
                .iter()
                .any(|&slot| crate::options::slot_is_mixed(raw, slot))
        {
            return Err(spiral_material_error(settings, plate_number));
        }
    }
    Ok(())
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
