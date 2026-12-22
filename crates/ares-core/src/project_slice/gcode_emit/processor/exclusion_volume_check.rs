//! Processor-side exclusion-volume path check (`ExclusionVolumePathCheck.{hpp,cpp}`).

mod geometry;

use super::filament_change::FilamentChange;
use super::motion::MotionState;
use crate::gcode_processor::EMoveType;
use crate::geometry::{BoundingBox, Point};
use crate::options::bed_exclusion::{BedExcludeRegion, get_bed_excluded_regions_by_extruder};
use crate::{DynamicPrintConfig, ProjectSettings};
use geometry::segment_intersects_region;

const SCALED_EPSILON: i64 = 100;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum ExclusionVolumeMotionType {
    Travel,
    Extrude,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct ExclusionVolumePathHit {
    pub(super) move_id: usize,
    pub(super) gcode_id: u32,
    pub(super) motion_type: ExclusionVolumeMotionType,
    pub(super) source_move_type: u8,
    pub(super) extruder_id: i32,
    pub(super) region_id: usize,
    pub(super) from: [f64; 3],
    pub(super) to: [f64; 3],
    pub(super) used_unknown_z: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct ExclusionVolumePathCheckResult {
    pub(super) has_any_conflict: bool,
    pub(super) has_travel_conflict: bool,
    pub(super) has_extrusion_conflict: bool,
    pub(super) has_other_motion_conflict: bool,
    pub(super) first_hit: Option<ExclusionVolumePathHit>,
}

#[derive(Clone, Copy)]
pub(super) struct ExclusionRecordedMotion {
    pub(super) start: [f64; 4],
    pub(super) end: [f64; 4],
    pub(super) start_axis_known: [bool; 3],
    pub(super) end_axis_known: [bool; 3],
    pub(super) source: usize,
    pub(super) move_id: usize,
    pub(super) homing: bool,
}

struct ExclusionMotion {
    from: [f64; 3],
    to: [f64; 3],
    start_axis_known: [bool; 3],
    end_axis_known: [bool; 3],
    active_extruder_id: i32,
    motion_type: ExclusionVolumeMotionType,
    source_move_type: u8,
    gcode_id: u32,
    move_id: usize,
}

#[derive(Default)]
pub(super) struct ExclusionVolumePathChecker {
    configured: bool,
    extruder_offsets: Vec<[f64; 2]>,
    regions_by_extruder: Vec<Vec<PreparedRegion>>,
    result: ExclusionVolumePathCheckResult,
}

pub(super) struct PreparedRegion {
    pub(super) region: BedExcludeRegion,
    pub(super) bbox: BoundingBox,
    pub(super) edges: Vec<(Point, Point)>,
}

fn prepare_region(region: BedExcludeRegion) -> Option<PreparedRegion> {
    if !region.is_collision_volume()
        || region.polygon.points().len() < 3
        || region.z_max < region.z_min
    {
        return None;
    }
    let points = region.polygon.points();
    let (mut min_x, mut min_y) = (points[0].x(), points[0].y());
    let (mut max_x, mut max_y) = (min_x, min_y);
    for point in &points[1..] {
        min_x = min_x.min(point.x());
        min_y = min_y.min(point.y());
        max_x = max_x.max(point.x());
        max_y = max_y.max(point.y());
    }
    let mut bbox = BoundingBox::new(Point::new(min_x, min_y), Point::new(max_x, max_y));
    bbox.offset(SCALED_EPSILON);
    let edges = (0..points.len())
        .map(|index| (points[index], points[(index + 1) % points.len()]))
        .collect();
    Some(PreparedRegion {
        region,
        bbox,
        edges,
    })
}

impl ExclusionVolumePathChecker {
    pub(super) fn configure(settings: &ProjectSettings) -> Self {
        let Ok(config) = DynamicPrintConfig::new(settings) else {
            return Self::default();
        };
        let mut checker = Self::default();
        checker.configure_config(&config);
        checker
    }

    pub(super) fn configure_config(&mut self, config: &DynamicPrintConfig) {
        self.clear();
        self.configured = true;
        self.extruder_offsets = config.option("extruder_offset").points();
        let regions = get_bed_excluded_regions_by_extruder(config);
        if self.extruder_offsets.len() < regions.len() {
            self.extruder_offsets.resize(regions.len(), [0.0; 2]);
        }
        self.regions_by_extruder = regions
            .into_iter()
            .map(|group| group.into_iter().filter_map(prepare_region).collect())
            .collect();
    }

    pub(super) fn clear(&mut self) {
        self.configured = false;
        self.extruder_offsets.clear();
        self.regions_by_extruder.clear();
        self.result = ExclusionVolumePathCheckResult::default();
    }

    pub(super) fn configured(&self) -> bool {
        self.configured
    }

    pub(super) fn result(&self) -> &ExclusionVolumePathCheckResult {
        &self.result
    }

    fn check_motion(&mut self, motion: ExclusionMotion) {
        let start_xy_known = motion.start_axis_known[0] && motion.start_axis_known[1];
        let end_xy_known = motion.end_axis_known[0] && motion.end_axis_known[1];
        if !self.configured
            || self.result.has_any_conflict
            || !start_xy_known
            || !end_xy_known
            || self.regions_by_extruder.is_empty()
        {
            return;
        }
        let z_known = motion.start_axis_known[2] && motion.end_axis_known[2];
        let active_extruder_valid = motion.active_extruder_id >= 0
            && (motion.active_extruder_id as usize) < self.regions_by_extruder.len();
        let first_extruder = active_extruder_valid.then_some(motion.active_extruder_id as usize);
        let last_extruder = if active_extruder_valid {
            first_extruder.unwrap_or_default() + 1
        } else {
            self.regions_by_extruder.len()
        };
        for extruder_id in first_extruder.unwrap_or_default()..last_extruder {
            let offset = self
                .extruder_offsets
                .get(extruder_id)
                .copied()
                .unwrap_or([0.0; 2]);
            let model_from = [
                motion.from[0] + offset[0],
                motion.from[1] + offset[1],
                motion.from[2],
            ];
            let model_to = [
                motion.to[0] + offset[0],
                motion.to[1] + offset[1],
                motion.to[2],
            ];
            let Some(region_id) = self.regions_by_extruder[extruder_id]
                .iter()
                .position(|region| {
                    segment_intersects_region(model_from, model_to, z_known, region)
                })
            else {
                continue;
            };
            self.result.has_any_conflict = true;
            self.result.has_travel_conflict =
                motion.motion_type == ExclusionVolumeMotionType::Travel;
            self.result.has_extrusion_conflict =
                motion.motion_type == ExclusionVolumeMotionType::Extrude;
            self.result.has_other_motion_conflict =
                motion.motion_type == ExclusionVolumeMotionType::Other;
            self.result.first_hit = Some(ExclusionVolumePathHit {
                move_id: motion.move_id,
                gcode_id: motion.gcode_id,
                motion_type: motion.motion_type,
                source_move_type: motion.source_move_type,
                extruder_id: extruder_id as i32,
                region_id,
                from: model_from,
                to: model_to,
                used_unknown_z: !z_known,
            });
            return;
        }
    }

    pub(super) fn check_recorded(
        &mut self,
        state: &MotionState,
        filament: &FilamentChange<'_>,
        recorded: ExclusionRecordedMotion,
    ) {
        if recorded.homing || !self.configured || self.result.has_any_conflict {
            return;
        }
        let delta = std::array::from_fn(|axis| recorded.end[axis] - recorded.start[axis]);
        let source_move_type =
            crate::project_slice::gcode_emit::processor::moves::move_type(state.wiping, delta);
        let motion_type = match source_move_type {
            EMoveType::Travel => ExclusionVolumeMotionType::Travel,
            EMoveType::Extrude | EMoveType::Wipe => ExclusionVolumeMotionType::Extrude,
            EMoveType::Retract | EMoveType::Unretract => ExclusionVolumeMotionType::Other,
            _ => return,
        };
        self.check_motion(ExclusionMotion {
            from: [recorded.start[0], recorded.start[1], recorded.start[2]],
            to: [recorded.end[0], recorded.end[1], recorded.end[2]],
            start_axis_known: recorded.start_axis_known,
            end_axis_known: recorded.end_axis_known,
            active_extruder_id: filament.extruder_id(),
            motion_type,
            source_move_type: source_move_type as u8,
            gcode_id: recorded.source as u32,
            move_id: recorded.move_id,
        });
    }

    pub(super) fn apply_to_result(&self, result: &mut crate::GCodeProcessorResult) {
        result.exclusion_volume_path_checked = self.configured();
        let check = self.result();
        result.exclusion_volume_path_conflict = check.has_any_conflict;
        result.exclusion_volume_travel_conflict = check.has_travel_conflict;
        result.exclusion_volume_extrusion_conflict = check.has_extrusion_conflict;
        result.exclusion_volume_other_motion_conflict = check.has_other_motion_conflict;
        let Some(hit) = &check.first_hit else {
            return;
        };
        result.exclusion_volume_conflict_gcode_id = hit.gcode_id;
        result.exclusion_volume_conflict_move_id = hit.move_id;
        result.exclusion_volume_conflict_move_type = move_type_from_code(hit.source_move_type);
        result.exclusion_volume_conflict_extruder_id = hit.extruder_id;
        result.exclusion_volume_conflict_region_id = hit.region_id;
        result.exclusion_volume_conflict_used_unknown_z = hit.used_unknown_z;
    }
}

fn move_type_from_code(code: u8) -> EMoveType {
    match code {
        1 => EMoveType::Retract,
        2 => EMoveType::Unretract,
        3 => EMoveType::Seam,
        4 => EMoveType::ToolChange,
        5 => EMoveType::ColorChange,
        6 => EMoveType::PausePrint,
        7 => EMoveType::CustomGCode,
        8 => EMoveType::Travel,
        9 => EMoveType::Wipe,
        10 => EMoveType::Extrude,
        _ => EMoveType::Noop,
    }
}
