use crate::{ObjectOptions, RegionOptions, SliceError};

use super::super::types::{PerimeterInputRecord, PostPerimeterInputPrintObject};

#[derive(Clone, Copy)]
pub(super) struct ValidatedClassicConfig {
    pub(super) wall_loops: i32,
    pub(super) precise_outer_wall: bool,
    pub(super) detect_overhang_wall: bool,
    pub(super) detect_thin_wall: bool,
    pub(super) only_one_wall_first_layer: bool,
    pub(super) only_one_wall_top: bool,
    pub(super) gap_infill_speed: f64,
    pub(super) surface_simplify_resolution: f64,
    pub(super) support_nozzle_diameter: f64,
    pub(super) printable_min_width: f64,
}

pub(super) struct ValidatedClassicObject {
    pub(super) records: Vec<Option<ValidatedClassicConfig>>,
}

pub(super) struct ClassicValidationContext<'a> {
    pub(super) settings: &'a crate::ProjectSettings,
    pub(super) resolved_objects:
        &'a [crate::project::effective_config::types::ResolvedProjectObject],
    pub(super) enable_arc_fitting: bool,
    pub(super) resolution: f64,
    pub(super) spiral_mode: bool,
    pub(super) nozzle_diameters: &'a crate::OrcaFloats,
    pub(super) scale: crate::geometry::CoordinateScale,
    pub(super) cancel: &'a crate::CancelToken,
}

struct RecordValidationContext<'a> {
    settings: &'a crate::ProjectSettings,
    object_options: &'a ObjectOptions,
    region: &'a RegionOptions,
    enable_arc_fitting: bool,
    scaled_resolution: f64,
    spiral_mode: bool,
    has_fuzzy_skin: bool,
    nozzle_diameters: &'a crate::OrcaFloats,
}

pub(super) fn validate_project(
    objects: &[PostPerimeterInputPrintObject],
    context: ClassicValidationContext<'_>,
) -> Result<Vec<ValidatedClassicObject>, SliceError> {
    if !context.resolution.is_finite() {
        return Err(invalid("invalid Orca option resolution"));
    }
    let effective_resolution = if context.resolution > 1e-4 {
        context.resolution
    } else {
        1e-4
    };
    let scaled_resolution = effective_resolution / context.scale.factor();

    objects
        .iter()
        .map(|object| {
            context.cancel.check()?;
            let (source_object_index, _) = object.identity();
            let resolved = context
                .resolved_objects
                .iter()
                .find(|resolved| resolved.source_object_index == source_object_index)
                .expect("Task 22N object must retain its resolved source object");
            let records =
                object
                    .as_parts()
                    .1
                    .iter()
                    .map(|record| {
                        context.cancel.check()?;
                        let Some(record) = record else {
                            return Ok(None);
                        };
                        let has_fuzzy_skin =
                            object.compatible_fuzzy_regions(record).any(|(options, _)| {
                                crate::perimeters::FuzzySkinConfig::from_region(options)
                                    .should_fuzzify(record.layer_id, 0, true)
                            });
                        validate_record(
                            record,
                            RecordValidationContext {
                                settings: context.settings,
                                object_options: &resolved.object,
                                region: object.region_options(record),
                                enable_arc_fitting: context.enable_arc_fitting,
                                scaled_resolution,
                                spiral_mode: context.spiral_mode,
                                has_fuzzy_skin,
                                nozzle_diameters: context.nozzle_diameters,
                            },
                        )
                        .map(Some)
                    })
                    .collect::<Result<Vec<_>, _>>()?;
            Ok(ValidatedClassicObject { records })
        })
        .collect()
}

fn validate_record(
    record: &PerimeterInputRecord,
    context: RecordValidationContext<'_>,
) -> Result<ValidatedClassicConfig, SliceError> {
    let RecordValidationContext {
        settings,
        object_options,
        region,
        enable_arc_fitting,
        scaled_resolution,
        spiral_mode,
        has_fuzzy_skin,
        nozzle_diameters,
    } = context;
    // `detect_thin_wall` is supported: `i == 0` medial-axis extraction in
    // `first_outer::thin_wall_offsets` (PerimeterGenerator.cpp:1251-1266),
    // materialized as `variable_width` external-perimeter `ExtrusionPath`s in
    // `traverse_loops` (:231-232).
    let nozzle_index = region
        .outer_wall_filament_id
        .0
        .checked_sub(1)
        .and_then(|index| usize::try_from(index).ok())
        .filter(|index| *index < nozzle_diameters.0.len())
        .unwrap_or(0);
    let support_nozzle_diameter = nozzle_diameters
        .0
        .get(nozzle_index)
        .map(|value| value.0)
        .ok_or_else(|| invalid("invalid Orca option nozzle_diameter"))?;

    let simplify_resolution = if enable_arc_fitting && !has_fuzzy_skin {
        0.2 * scaled_resolution
    } else {
        scaled_resolution
    };
    let first_object_layer =
        i32::try_from(record.layer_id).ok() == Some(object_options.raft_layers.0);
    let mut wall_loops = region.wall_loops.0;
    if region.alternate_extra_wall.0
        && record.layer_id % 2 == 1
        && !spiral_mode
        && (region.sparse_infill_density.0 as i32) > 0
    {
        wall_loops += 1;
    }
    Ok(ValidatedClassicConfig {
        wall_loops,
        precise_outer_wall: region.precise_outer_wall.0
            && region.wall_sequence == crate::ProcessWallSequence::InnerOuter,
        detect_overhang_wall: region.detect_overhang_wall.0,
        detect_thin_wall: region.detect_thin_wall.0,
        // v2.5.0-beta PerimeterGenerator.cpp:628-631,1541,1549-1550.
        only_one_wall_first_layer: region.only_one_wall_first_layer.0
            && region.bottom_shell_layers.0 > 0
            && first_object_layer,
        // v2.5.0-beta PerimeterGenerator.cpp:619-622,1540.
        only_one_wall_top: region.only_one_wall_top.0 && region.top_shell_layers.0 > 0,
        // PerimeterGenerator.cpp:829,1505 uses the mapped outer-wall extruder.
        gap_infill_speed: region
            .gap_infill_speed
            .get_at(crate::options::mapped_extruder_id(
                settings,
                (region.outer_wall_filament_id.0 - 1) as usize,
            )),
        surface_simplify_resolution: simplify_resolution,
        support_nozzle_diameter,
        printable_min_width: super::super::printable_slices::minimum_width(
            object_options,
            nozzle_diameters,
            spiral_mode,
        ),
    })
}

fn invalid(message: &str) -> SliceError {
    SliceError::InvalidInput(message.to_owned())
}
