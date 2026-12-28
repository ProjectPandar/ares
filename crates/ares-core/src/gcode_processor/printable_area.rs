//! `GCodeProcessor.cpp:2930-3112`: non-custom extrusion-group bounds.
mod limits;
mod tracker;

use std::collections::BTreeMap;

use self::limits::UnprintableAreas;
use crate::gcode_processor::{ChunkedMoves, EMoveType, MoveVertex};
use crate::geometry::{BoundingBox, CoordinateScale, Point, Polygon};
use crate::options::Nullable;
use crate::{
    ExtrusionRole, Point2d, Point3d, ProjectSettings, SliceError,
    project_slice::MachineFrameTransform,
};
pub(crate) use tracker::PrintableAreaTracker;

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct PrintableAreaCheck {
    pub(crate) error_code: u16,
    pub(crate) limit_filament_maps: Vec<u64>,
    pub(crate) print_area_error_infos: BTreeMap<i32, Vec<[i32; 2]>>,
    pub(crate) print_height_error_infos: BTreeMap<i32, Vec<[i32; 2]>>,
}

pub(crate) enum PrintableAreaOutcome {
    Resolved(PrintableAreaCheck),
    NeedsExact,
}

/// Object/height state at a processor input line, kept beside the fallback moves.
#[derive(Clone, Copy)]
pub(crate) struct TagChange {
    pub(crate) source: u32,
    pub(crate) object_label_id: i32,
    pub(crate) print_z: f32,
}

/// `check_multi_extruder_gcode_valid` over the final move list. `moves` must
/// carry the reference stored positions `(end + plate_origin) as f32 + offset`.
pub(crate) fn check_moves_exact(
    moves: &ChunkedMoves,
    tags: &[TagChange],
    settings: &ProjectSettings,
    xy_offset: [f64; 2],
) -> Result<PrintableAreaCheck, SliceError> {
    let printer = &settings.printer.remaining;
    let machine_frame = MachineFrameTransform::from_printer(printer);
    let active = machine_frame.is_active();
    let extruder_offsets = extruder_offsets(settings);
    let compare = ComparePos {
        machine_frame: &machine_frame,
        xy_offset,
        z_offset: printer.z_offset.0 as f32,
        extruder_offsets: &extruder_offsets,
    };
    let mut groups: BTreeMap<(i32, usize), Group> = BTreeMap::new();
    for vertex in moves.iter() {
        if vertex.move_type != EMoveType::Extrude {
            continue;
        }
        let cp = compare.apply(vertex);
        let (object_label_id, print_z) = tag_at(tags, vertex.gcode_id);
        let z_for_height = if active { cp[2] as f32 } else { print_z };
        if vertex.extrusion_role == ExtrusionRole::Custom {
            continue;
        }
        let point = Point::new(scale_round(cp[0]), scale_round(cp[1]));
        let group = groups
            .entry((object_label_id, usize::from(vertex.extruder_id)))
            .or_insert_with(|| Group::new(point));
        group.merge_buggy(point);
        group.max_print_z = group.max_print_z.max(z_for_height);
    }
    evaluate_groups(settings, xy_offset, &groups)
}

fn tag_at(tags: &[TagChange], source: u32) -> (i32, f32) {
    let index = tags.partition_point(|tag| tag.source <= source);
    if index == 0 {
        (-1, 0.0)
    } else {
        let tag = tags[index - 1];
        (tag.object_label_id, tag.print_z)
    }
}

fn evaluate_groups(
    settings: &ProjectSettings,
    xy_offset: [f64; 2],
    groups: &BTreeMap<(i32, usize), Group>,
) -> Result<PrintableAreaCheck, SliceError> {
    let printer = &settings.printer.remaining;
    let plate = polygon(&printer.printable_area.0);
    let plate_offset = Point::new(scale_round(xy_offset[0]), scale_round(xy_offset[1]));
    let plate_bbox = plate_bbox(&plate, plate_offset);
    let multiple = settings.project.print.nozzle_diameter.0.len() > 1;
    let unprintable = if multiple {
        Some(UnprintableAreas::new(
            &plate,
            &printer.extruder_printable_area.0,
        )?)
    } else {
        None
    };
    let filament_map = &settings.project.gcode.filament_map.0;
    let mut limit_filament_maps = vec![0u64; filament_map.len()];
    let mut error_code = 0u16;
    let mut print_area_error_infos = BTreeMap::new();
    let mut print_height_error_infos = BTreeMap::new();
    for ((object, filament), group) in groups {
        let Some(extruder) = filament_map
            .get(*filament)
            .and_then(|id| id.0.checked_sub(1))
            .and_then(|id| usize::try_from(id).ok())
        else {
            continue;
        };
        let area_info = |map: &mut BTreeMap<i32, Vec<[i32; 2]>>| {
            map.entry(extruder as i32)
                .or_default()
                .push([*filament as i32, *object]);
        };
        let path_bbox = BoundingBox::new(group.min, group.max);
        if let Some(plate_bbox) = plate_bbox
            && !contains(plate_bbox, path_bbox)
        {
            error_code |= 1 << 2;
            area_info(&mut print_area_error_infos);
        }
        if !printer.belt_printer.0 && f64::from(group.max_print_z) > printer.printable_height.0 {
            error_code |= 1 << 3;
            area_info(&mut print_height_error_infos);
        }
        let Some(unprintable) = &unprintable else {
            continue;
        };
        let unprintable_mask = unprintable.mask(path_bbox, plate_offset)?;
        if extruder < unprintable.len()
            && extruder < 64
            && unprintable_mask & (1u64 << extruder) != 0
        {
            error_code |= 1;
            area_info(&mut print_area_error_infos);
        }
        if !printer.belt_printer.0
            && let Some(Nullable::Value(height)) = printer.extruder_printable_height.0.get(extruder)
            && f64::from(group.max_print_z) > height.0
        {
            error_code |= 1 << 1;
            area_info(&mut print_height_error_infos);
            if extruder < 64
                && let Some(limit) = limit_filament_maps.get_mut(*filament)
            {
                *limit |= 1u64 << extruder;
            }
        }
        if let Some(limit) = limit_filament_maps.get_mut(*filament) {
            *limit |= unprintable_mask;
        }
    }
    Ok(PrintableAreaCheck {
        error_code,
        limit_filament_maps,
        print_area_error_infos,
        print_height_error_infos,
    })
}

pub(super) struct Group {
    pub(super) min: Point,
    pub(super) max: Point,
    pub(super) max_print_z: f32,
}

impl Group {
    pub(super) fn new(point: Point) -> Self {
        Self {
            min: point,
            max: point,
            max_print_z: 0.0,
        }
    }

    fn merge_buggy(&mut self, point: Point) {
        // `MultiPoint::bounding_box` (`BoundingBox.hpp:60-89`): Eigen's
        // adjacent-lane compare orders the low 32 bits signed when the high
        // words match. Native therefore gets swapped bounds for coordinates
        // crossing the 32-bit sign boundary inside one high word, and its
        // `defined` flag can clear as a result.
        if !gt_buggy(point.x(), self.min.x()) {
            self.min = Point::new(point.x(), self.min.y());
        }
        if !gt_buggy(point.y(), self.min.y()) {
            self.min = Point::new(self.min.x(), point.y());
        }
        if gt_buggy(point.x(), self.max.x()) {
            self.max = Point::new(point.x(), self.max.y());
        }
        if gt_buggy(point.y(), self.max.y()) {
            self.max = Point::new(self.max.x(), point.y());
        }
    }

    pub(super) fn needs_exact(&self) -> bool {
        [self.min.x(), self.min.y(), self.max.x(), self.max.y()]
            .into_iter()
            .any(coordinate_needs_exact)
    }
}

fn gt_buggy(a: i64, b: i64) -> bool {
    let a_hi = (a >> 32) as i32;
    let b_hi = (b >> 32) as i32;
    if a_hi != b_hi {
        a_hi > b_hi
    } else {
        (a as i32) > (b as i32)
    }
}

fn plate_bbox(plate: &Polygon, offset: Point) -> Option<BoundingBox> {
    if plate.points().len() < 3 {
        return None;
    }
    let translated: Vec<Point> = plate
        .points()
        .iter()
        .map(|p| Point::new(p.x() + offset.x(), p.y() + offset.y()))
        .collect();
    let first = *translated.first()?;
    let mut group = Group::new(first);
    for &point in &translated[1..] {
        group.merge_buggy(point);
    }
    if !(group.min.x() < group.max.x() && group.min.y() < group.max.y()) {
        return None;
    }
    let tolerance = scale(2.0);
    Some(BoundingBox::new(
        Point::new(group.min.x() - tolerance, group.min.y() - tolerance),
        Point::new(group.max.x() + tolerance, group.max.y() + tolerance),
    ))
}

struct ComparePos<'a> {
    machine_frame: &'a MachineFrameTransform,
    xy_offset: [f64; 2],
    z_offset: f32,
    extruder_offsets: &'a [[f32; 2]],
}

impl ComparePos<'_> {
    fn apply(&self, vertex: &MoveVertex) -> [f64; 3] {
        let pos = [
            f64::from(vertex.position[0]),
            f64::from(vertex.position[1]),
            f64::from(vertex.position[2]),
        ];
        if !self.machine_frame.is_active() {
            return pos;
        }
        let offset = self
            .extruder_offsets
            .get(usize::from(vertex.extruder_id))
            .copied()
            .unwrap_or([0.0; 2]);
        let machine = Point3d::new(
            pos[0] - self.xy_offset[0] - f64::from(offset[0]),
            pos[1] - self.xy_offset[1] - f64::from(offset[1]),
            pos[2] + f64::from(self.z_offset),
        );
        let build = self.machine_frame.apply_inverse(machine);
        [
            build.x + self.xy_offset[0],
            build.y + self.xy_offset[1],
            build.z,
        ]
    }
}

pub(super) fn extruder_offsets(settings: &ProjectSettings) -> Vec<[f32; 2]> {
    let offsets = &settings.project.print.extruder_offset.0;
    let map = &settings.project.gcode.filament_map.0;
    (0..settings.filament.gcode.filament_diameter.0.len())
        .map(|filament| {
            let slot = map
                .get(filament)
                .map_or(0, |slot| (slot.0 - 1).max(0) as usize);
            offsets
                .get(slot)
                .or(offsets.first())
                .map_or([0.0; 2], |p| [p.x as f32, p.y as f32])
        })
        .collect()
}

pub(crate) fn parse_object_label_id(comment: &str) -> i32 {
    let Some((_, value)) = comment.split_once(':') else {
        return -1;
    };
    let bytes = value.as_bytes();
    let mut index = 0;
    while index < bytes.len() && bytes[index].is_ascii_whitespace() {
        index += 1;
    }
    let start = index;
    if index < bytes.len() && (bytes[index] == b'+' || bytes[index] == b'-') {
        index += 1;
    }
    let digits = index;
    while index < bytes.len() && bytes[index].is_ascii_digit() {
        index += 1;
    }
    if index == digits {
        return -1;
    }
    value[start..index].parse().unwrap_or(-1)
}

pub(crate) fn parse_print_z(value: &str) -> f32 {
    let bytes = value.as_bytes();
    let mut index = 0;
    while index < bytes.len() && bytes[index].is_ascii_whitespace() {
        index += 1;
    }
    let start = index;
    if index < bytes.len() && (bytes[index] == b'+' || bytes[index] == b'-') {
        index += 1;
    }
    let mut digits = false;
    while index < bytes.len() && bytes[index].is_ascii_digit() {
        digits = true;
        index += 1;
    }
    if index < bytes.len() && bytes[index] == b'.' {
        index += 1;
        while index < bytes.len() && bytes[index].is_ascii_digit() {
            digits = true;
            index += 1;
        }
    }
    if !digits {
        return 0.0;
    }
    if index < bytes.len() && (bytes[index] == b'e' || bytes[index] == b'E') {
        let mark = index;
        index += 1;
        if index < bytes.len() && (bytes[index] == b'+' || bytes[index] == b'-') {
            index += 1;
        }
        let exp_digits = index;
        while index < bytes.len() && bytes[index].is_ascii_digit() {
            index += 1;
        }
        if index == exp_digits {
            index = mark;
        }
    }
    value[start..index].parse().unwrap_or(0.0)
}

pub(super) fn polygon(points: &[Point2d]) -> Polygon {
    Polygon::new(
        points
            .iter()
            .map(|p| Point::new(scale(p.x), scale(p.y)))
            .collect(),
    )
}

pub(super) fn scale(v: f64) -> i64 {
    CoordinateScale::Normal.scaled_delta(v) as i64
}

pub(super) fn scale_round(v: f64) -> i64 {
    CoordinateScale::Normal.scaled_delta(v).round() as i64
}

pub(super) fn coordinate_needs_exact(value: i64) -> bool {
    value.unsigned_abs() >= (1u64 << 31)
}

pub(super) fn translated(b: BoundingBox, offset: Point) -> BoundingBox {
    BoundingBox::new(
        Point::new(b.min().x() + offset.x(), b.min().y() + offset.y()),
        Point::new(b.max().x() + offset.x(), b.max().y() + offset.y()),
    )
}

fn contains(outer: BoundingBox, inner: BoundingBox) -> bool {
    outer.min().x() <= inner.min().x()
        && outer.min().y() <= inner.min().y()
        && outer.max().x() >= inner.max().x()
        && outer.max().y() >= inner.max().y()
}
