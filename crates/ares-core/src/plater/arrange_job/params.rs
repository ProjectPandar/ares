//! The arrange parameters and print config the job reads: `init_arrange_params`
//! (`ArrangeJob.cpp:989-1043` at v2.5.0-beta `345efec64`), `get_bed_shape(cfg, true)`
//! (`PrintConfig.cpp:13861-13917`, v2.5.5) and `get_real_skirt_dist` (`:14452-14485`, v2.5.5).

use super::ArrangeSettings;
use crate::SliceError;
use crate::arrangement::{ArrangeConfig, ArrangeParams, SCALING_FACTOR};
use crate::geometry::{Point, Polygon, intersection_polygons_paths};
use crate::options::{
    BeltRotationAxis, FloatOrPercent, ProcessDraftShield, ProcessPrintSequence, ProjectSettings,
};

/// `BED_SHRINK_SEQ_PRINT` (`Arrange.hpp:17`).
const BED_SHRINK_SEQ_PRINT: f32 = 5.0;

/// `coord_t(scale_(value))`.
fn scaled(value: f64) -> i64 {
    (value / SCALING_FACTOR) as i64
}

/// Whether the global print sequence is by object.
pub(super) fn is_seq_print(settings: &ProjectSettings) -> bool {
    settings.process.print.print_sequence == ProcessPrintSequence::ByObject
}

/// `init_arrange_params` belt fields (`ArrangeJob.cpp:1011-1019`).
pub(super) fn init_belt_params(settings: &ProjectSettings, params: &mut ArrangeParams) {
    let printer = &settings.printer.remaining;
    if !printer.belt_printer.0 {
        return;
    }
    let axis = printer.belt_slice_rotation;
    let angle = printer.belt_slice_rotation_angle.0;
    let tilted = matches!(axis, BeltRotationAxis::X | BeltRotationAxis::Y) && angle.abs() > 1e-4;
    params.is_belt = true;
    params.belt_axis = if axis == BeltRotationAxis::Y { 0 } else { 1 };
    params.belt_reversed = tilted && ((axis == BeltRotationAxis::Y) != (angle < 0.0));
    params.belt_tilt_slope = if tilted {
        let clamped = angle.abs().clamp(5.0, 90.0);
        (1.0 / clamped.to_radians().tan()) as f32
    } else {
        0.0
    };
}

/// `init_arrange_params` with the object skirt offset of the current plate's print. For the
/// current plate (`PREPARE_STATE_MENU`, `ArrangeJob.cpp:1026-1034`) `plate_sequence` is the
/// plate's real print sequence: it decides the sequential print, and the distance turns
/// automatic when it differs from the global one.
pub(in crate::plater) fn arrange_params(
    settings: &ProjectSettings,
    arrange: ArrangeSettings,
    object_skirt_offset: f32,
    plate_sequence: Option<ProcessPrintSequence>,
) -> ArrangeParams {
    let printer = &settings.printer.remaining;
    let mut params = ArrangeParams {
        clearance_height_to_rod: printer.extruder_clearance_height_to_rod.0 as f32,
        clearance_height_to_lid: printer.extruder_clearance_height_to_lid.0 as f32,
        clearance_radius: printer.extruder_clearance_radius.0 as f32 + object_skirt_offset * 2.0,
        object_skirt_offset,
        printable_height: printer.printable_height.0 as f32,
        allow_rotations: arrange.enable_rotation,
        nozzle_height: printer.nozzle_height.0 as f32,
        align_center: [printer.best_object_pos.x, printer.best_object_pos.y],
        allow_multi_materials_on_same_plate: arrange.allow_multi_materials_on_same_plate,
        avoid_extrusion_cali_region: arrange.avoid_extrusion_cali_region,
        is_seq_print: is_seq_print(settings),
        // `scaled(float)`: the division runs in float.
        min_obj_distance: (arrange.distance / SCALING_FACTOR as f32) as i64,
        align_to_y_axis: arrange.align_to_y_axis,
        ..ArrangeParams::default()
    };
    if let Some(sequence) = plate_sequence {
        params.is_seq_print = sequence == ProcessPrintSequence::ByObject;
        if sequence != settings.process.print.print_sequence {
            params.min_obj_distance = 0;
        }
    }
    if params.is_seq_print {
        params.bed_shrink_x = BED_SHRINK_SEQ_PRINT;
        params.bed_shrink_y = BED_SHRINK_SEQ_PRINT;
    }
    params
}

/// `to_points` (`PrintConfig.cpp:13853-13859`, v2.5.5): each point scaled and truncated.
fn to_points(points: &[crate::options::Point2d]) -> Vec<Point> {
    points
        .iter()
        .map(|p| Point::new(scaled(p.x), scaled(p.y)))
        .collect()
}

/// `get_bed_shape(cfg, true)` (`PrintConfig.cpp:13894-13909`, v2.5.5): the nozzle areas' shared polygon,
/// otherwise the whole printable area turned counter-clockwise.
fn bed_shape(settings: &ProjectSettings) -> Vec<Point> {
    let printer = &settings.printer.remaining;
    let shared = shared_poly(
        &printer.extruder_printable_area.0,
        &printer.printable_area.0,
    );
    if shared.is_empty() {
        return counter_clockwise_points(&printer.printable_area.0);
    }
    shared
}

fn counter_clockwise_points(area: &[crate::options::Point2d]) -> Vec<Point> {
    let mut points = to_points(area);
    if !Polygon::new(points.clone()).is_counter_clockwise() {
        points.reverse();
    }
    points
}

/// `get_shared_poly` (`PrintConfig.cpp:13861-13879`, v2.5.5): the area every extruder reaches. An area
/// with fewer than three points leaves its extruder the whole bed; no limited area returns the
/// bed; disjoint areas return empty.
pub(in crate::plater) fn shared_poly(
    extruder_polys: &[Vec<crate::options::Point2d>],
    bed: &[crate::options::Point2d],
) -> Vec<Point> {
    let mut result: Option<Polygon> = None;
    for area in extruder_polys {
        if area.len() < 3 {
            continue;
        }
        let polygon = Polygon::new(to_points(area));
        let Some(current) = result.take() else {
            result = Some(polygon);
            continue;
        };
        let shared =
            intersection_polygons_paths(&[polygon], &[current]).expect("nozzle area intersection");
        let Some(first) = shared.into_iter().next() else {
            return Vec::new();
        };
        result = Some(first);
    }
    result.map_or_else(
        || counter_clockwise_points(bed),
        |polygon| polygon.points().to_vec(),
    )
}

/// `get_real_skirt_dist`: the skirt distance and loops' width when the print has a skirt or a
/// draft shield.
fn real_skirt_distance(settings: &ProjectSettings) -> f64 {
    let print = &settings.process.print;
    let draft_shield = print.draft_shield != ProcessDraftShield::Disabled;
    if !((print.skirt_height.0 > 0 && print.skirt_loops.0 > 0) || draft_shield) {
        return 0.0;
    }
    let distance = print.skirt_distance.0 as f32;
    let mut loops = print.skirt_loops.0;
    if draft_shield && loops == 0 {
        loops = 1;
    }
    let nozzle = settings
        .project
        .print
        .nozzle_diameter
        .0
        .iter()
        .map(|n| n.0)
        .fold(f64::MIN, f64::max);
    let nozzle = if settings.project.print.nozzle_diameter.0.is_empty() {
        0.4f32
    } else {
        nozzle as f32
    };
    let line_width = |value: FloatOrPercent| -> f32 {
        match value {
            FloatOrPercent::Float(value) => value as f32,
            FloatOrPercent::Percent(value) => (f64::from(nozzle) * value.0 / 100.0) as f32,
        }
    };
    let mut width = line_width(print.initial_layer_line_width);
    if width <= 0.0 {
        width = line_width(settings.process.object.line_width);
    }
    if width <= 0.0 {
        width = nozzle;
    }
    f64::from(distance + loops as f32 * width)
}

/// The config `update_arrange_params` and `get_shrink_bedpts` read.
pub(in crate::plater) fn arrange_config(
    settings: &ProjectSettings,
) -> Result<ArrangeConfig, SliceError> {
    Ok(ArrangeConfig {
        bed_shape: bed_shape(settings),
        real_skirt_distance: real_skirt_distance(settings),
    })
}
