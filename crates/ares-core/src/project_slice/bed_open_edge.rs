//! `BedOpenEdge` and `BeltTransformPipeline::infinite_axis_edge` (`BuildVolume.hpp:35-45`,
//! `BeltTransform.cpp:183-195`).

use crate::{BeltRotationAxis, RemapAxis, options::PrinterRemainingOptions};

/// A bed edge the containment tests ignore, because a belt with an infinite axis carries
/// the part past it. `axis` is 0 for X and 1 for Y; `at_max` selects the maximum edge.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct BedOpenEdge {
    pub(crate) axis: usize,
    pub(crate) at_max: bool,
}

const EPSILON: f64 = 1e-4;

/// `BeltTransformPipeline::infinite_axis_edge` (`BeltTransform.cpp:183-195`).
pub(crate) fn infinite_axis_edge(printer: &PrinterRemainingOptions) -> Option<BedOpenEdge> {
    if !printer.belt_printer.0 || !printer.belt_printer_infinite_y.0 {
        return None;
    }
    let axis = printer.belt_slice_rotation;
    let angle = printer.belt_slice_rotation_angle.0;
    let tilt_y = axis == BeltRotationAxis::Y;
    let tilted = matches!(axis, BeltRotationAxis::X | BeltRotationAxis::Y) && angle.abs() > EPSILON;
    let reversed = tilted && (tilt_y != (angle < 0.0));
    Some(BedOpenEdge {
        axis: if tilt_y { 0 } else { 1 },
        at_max: !reversed,
    })
}

/// The open edge in G-code X/Y axes after the `gcode_remap_x`/`gcode_remap_y` remap
/// (`GCodeProcessor.cpp:3308-3318`).
pub(crate) fn gcode_open_edge(printer: &PrinterRemainingOptions) -> Option<BedOpenEdge> {
    let edge = infinite_axis_edge(printer)?;
    let mut result = None;
    for gcode_axis in 0..2 {
        let remap = if gcode_axis == 0 {
            printer.gcode_remap_x
        } else {
            printer.gcode_remap_y
        };
        let (source_axis, flipped) = match remap {
            RemapAxis::PosX => (0, false),
            RemapAxis::NegX | RemapAxis::RevX => (0, true),
            RemapAxis::PosY => (1, false),
            RemapAxis::NegY | RemapAxis::RevY => (1, true),
            RemapAxis::PosZ | RemapAxis::NegZ | RemapAxis::RevZ => (2, false),
        };
        if source_axis == edge.axis {
            // GCodeProcessor.cpp:3308-3318: both axes are checked and the last wins.
            result = Some(BedOpenEdge {
                axis: gcode_axis,
                at_max: edge.at_max != flipped,
            });
        }
    }
    result
}

/// `BuildVolume::open_edge` (`BuildVolume.hpp:89-98`): removes one edge from a
/// containment box. Shared by the G-code processor, the plate checks and `PrintVolume`.
pub(crate) fn open_edge(min: &mut [f64; 2], max: &mut [f64; 2], edge: Option<BedOpenEdge>) {
    if let Some(edge) = edge {
        if edge.at_max {
            max[edge.axis] = f64::INFINITY;
        } else {
            min[edge.axis] = f64::NEG_INFINITY;
        }
    }
}
