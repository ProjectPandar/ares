//! Skirt generation and emission — rewrite slice of `Print.cpp:_make_skirt`
//! (2646-2990, single combined group) and `GCode.cpp::generate_skirt`
//! (4388-4451): convex hull of the first `skirt_height` layers, round-join
//! offsets at `skirt_distance` stepping by the flow spacing, loops reversed
//! to outermost-first (`Print.cpp:2985`), emitted per layer with the
//! `skirt_speed` override (`GCode.cpp:6599-6604`) and seam-gap clipped
//! loops split at the angle-derived start point
//! (`GCode.cpp:4334-4359`, `extrude_loop` seam gap).

use crate::SliceError;
use crate::geometry::{
    CoordinateScale, JoinType, Point, Polygon, offset_paths, simplify_closed_points,
};
use crate::project_slice::gcode_emit::motion::{self, EmitState, LayerGeometry};
use crate::project_slice::perimeters::classic::traversal::PreparedPostClassicTraversal;
use crate::project_slice::perimeters::flow::build_nonbridging_flow;

mod generate;
mod geometry;
mod groups;
mod loop_generation;
mod member_groups;
mod occupied;
mod plugin;
pub(super) use plugin::observe;
pub use plugin::{ObservedBrim, ObservedSkirtBrim, SkirtBrimGroup};

use crate::geometry::convex_hull;
use geometry::{closed_length, find_start_point};
pub(in crate::project_slice::gcode_emit) use geometry::{orient_for_spiral, split_at_nearest};

struct SkirtGroup {
    members: Vec<(usize, usize)>,
    loops: std::ops::Range<usize>,
    brims: Vec<super::brim::GroupBrim>,
}

pub(super) struct SkirtPlan {
    member_groups: Vec<SkirtGroup>,
    /// `skirt_type == stPerObject`: per-chunk group emission
    /// (`generate_object_skirt_group`, GCode.cpp:5976); stCombined emits
    /// once at the plate level regardless of group membership.
    per_object: bool,
    /// Plate-frame closed loops, outermost first (`Print.cpp:2985`).
    loops: Vec<Vec<Point>>,
    /// `_make_skirt` retains this outline even when skirt_loops is zero.
    occupied_hull: Vec<Polygon>,
    /// First-layer flow values; later layers rescale `mm3_per_mm` by the
    /// actual layer height (`GCode.cpp:4413`).
    width: f32,
    /// Number of layers the skirt is printed on (`skirt_height`, or every
    /// layer when the draft shield makes it infinite).
    pub(super) layer_count: usize,
    single_loop_draft_shield: bool,
}

impl SkirtPlan {
    pub(super) fn group_count(&self) -> usize {
        self.member_groups.len()
    }

    /// `skirt_type == stPerObject` (the group emission mode,
    /// GCode.cpp:5976).
    pub(super) fn per_object(&self) -> bool {
        self.per_object
    }

    /// `find_skirt_brim_group_idx` (GCode.cpp:5956-5967): the group whose
    /// instance list contains this `ObjectInstanceID`.
    pub(super) fn instance_group(&self, instance: (usize, usize)) -> Option<usize> {
        self.member_groups
            .iter()
            .position(|group| group.members.contains(&instance))
    }

    pub(super) fn group_brims(
        &self,
        instance: (usize, usize),
    ) -> Option<&[super::brim::GroupBrim]> {
        self.instance_group(instance)
            .map(|index| self.member_groups[index].brims.as_slice())
    }

    pub(super) fn emit_group(
        &self,
        output: &mut Vec<u8>,
        (group, layer): (usize, SkirtLayer),
        geometry: LayerGeometry<'_>,
        state: &mut EmitState,
    ) -> Result<(), SliceError> {
        let mut range = self.member_groups[group].loops.clone();
        // GCode.cpp:4417-4424 selects the innermost loop of this group's range.
        if !layer.first_layer && self.single_loop_draft_shield {
            range.start = range.end - 1;
        }
        // `GCode::generate_skirt` (`GCode.cpp:5941,5976-5979`): skirt travels
        // route against the external boundary, and the first-layer skirt arms
        // the straight travel to the first object point.
        state.use_external_mp = true;
        let result = self.emit_loops(output, (layer, &self.loops[range.clone()]), geometry, state);
        state.use_external_mp = false;
        if layer.first_layer && range.start == 0 {
            state.avoid_crossing_disabled_once = true;
        }
        result
    }

    pub(super) fn extrusion_paths(&self) -> impl Iterator<Item = (&[Point], f32)> {
        self.loops
            .iter()
            .map(|points| (points.as_slice(), self.width))
    }

    pub(super) fn covered_points(&self) -> impl Iterator<Item = Point> + '_ {
        self.occupied_hull.iter().flat_map(Polygon::points).copied()
    }

    /// Emits the loops for `layer_index`, split at the seam point
    /// (`GCode.cpp:4334-4359`, `GCode.cpp:4435-4441`).
    pub(super) fn emit(
        &self,
        output: &mut Vec<u8>,
        layer: SkirtLayer,
        geometry: LayerGeometry<'_>,
        state: &mut EmitState,
    ) -> Result<(), SliceError> {
        self.emit_loops(
            output,
            (layer, self.loops_for_layer(layer.first_layer)),
            geometry,
            state,
        )
    }

    fn emit_loops(
        &self,
        output: &mut Vec<u8>,
        (layer, loops): (SkirtLayer, &[Vec<Point>]),
        geometry: LayerGeometry<'_>,
        state: &mut EmitState,
    ) -> Result<(), SliceError> {
        if layer.index >= self.layer_count || loops.is_empty() {
            return Ok(());
        }
        // `generate_skirt` emits at `Point(0, 0)` (`GCode.cpp:5987`); the writer subtracts the
        // plate origin.
        motion::set_origin(state, (0.0, 0.0));
        let height = layer.height_mm as f32;
        let rounded_rectangle = 1.0 - 0.25 * std::f64::consts::PI;
        require_positive_skirt_spacing(self.width, height)?;
        let mm3_per_mm = f64::from(
            (layer.height_mm * (f64::from(self.width) - layer.height_mm * rounded_rectangle))
                as f32,
        );
        let flow = motion::SkirtLoopFlow {
            width: self.width,
            height,
            mm3_per_mm,
        };
        // `GCode::generate_skirt` (`GCode.cpp:5963-5969`) passes `find_start_point`
        // only for the first loop of the first layer; every other loop splits at
        // numeric `last_pos()` (`GCode.cpp:8543`, `GCode.hpp:224`), even when
        // `last_position_defined` was cleared by `set_extruder` (`GCode.cpp:11470`).
        let mut seam_target = if layer.first_layer {
            find_start_point(&loops[0], layer.start_angle_deg)
        } else {
            Point::new(state.last_scaled_position.0, state.last_scaled_position.1)
        };
        for loop_points in loops {
            let oriented = if state.spiral_vase {
                orient_for_spiral(loop_points, state.options.wall_direction)
            } else {
                std::borrow::Cow::Borrowed(loop_points.as_slice())
            };
            let mut split = split_at_nearest(&oriented, seam_target)
                .into_iter()
                .map(|point| (point.x(), point.y()))
                .collect::<Vec<_>>();
            // `extrude_loop` clips the seam gap on the plate-frame
            // polyline (`GCode.cpp:5804` `clip_end` before
            // `point_to_gcode` applies `m_origin`); the final endpoint
            // truncates toward zero (`Polyline.cpp:52-72` `.cast`), which
            // differs from clipping after the local-frame translate.
            motion::clip::clip_end(
                &mut split,
                state.current_seam_gap_mm() / geometry.scale.factor(),
            );
            motion::emit_skirt_loop(
                output,
                split.into_iter(),
                motion::SkirtLoopParameters {
                    flow,
                    preclipped: true,
                },
                geometry,
                state,
            )?;
            seam_target = Point::new(state.last_scaled_position.0, state.last_scaled_position.1);
        }
        Ok(())
    }

    fn loops_for_layer(&self, first_layer: bool) -> &[Vec<Point>] {
        if !first_layer && self.single_loop_draft_shield {
            &self.loops[self.loops.len() - 1..]
        } else {
            &self.loops
        }
    }
}

/// Per-layer emission inputs.
#[derive(Clone, Copy)]
pub(super) struct SkirtLayer {
    pub(super) index: usize,
    pub(super) first_layer: bool,
    pub(super) height_mm: f64,
    pub(super) start_angle_deg: f64,
}

/// `Flow.cpp:207-213`: refuse a skirt line whose rounded-rectangle spacing is
/// non-positive (width no wider than the rounded end caps at its layer height).
fn require_positive_skirt_spacing(width: f32, height: f32) -> Result<(), SliceError> {
    crate::project_slice::perimeters::flow::rounded_spacing(width, height).map(|_| ())
}

fn checked_scale(scale: CoordinateScale, millimeters: f64) -> Result<i64, SliceError> {
    scale.checked_scale(millimeters).ok_or_else(|| {
        SliceError::InvalidInput("skirt geometry is outside the supported range".to_owned())
    })
}
