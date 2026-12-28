//! `GCodeProcessor.cpp:2934-3120`: non-custom extrusion-group bounds.
mod limits;

use std::collections::BTreeMap;

use self::limits::UnprintableAreas;
use crate::geometry::{BoundingBox, CoordinateScale, Point, Polygon};
use crate::options::Nullable;
use crate::{Point2d, Point3d, ProjectSettings, SliceError, project_slice::MachineFrameTransform};

pub(crate) struct PrintableAreaTracker {
    groups: BTreeMap<(i32, usize), Group>,
    object: i32,
    print_z: f32,
    custom: bool,
    offsets: Vec<[f32; 2]>,
    xy_offset: [f64; 2],
    z_offset: f32,
    machine_frame: MachineFrameTransform,
    belt_printer: bool,
    max_tag_z: Option<f32>,
}

struct Group {
    bounds: BoundingBox,
    max_print_z: f32,
}

impl PrintableAreaTracker {
    pub(crate) fn new(settings: &ProjectSettings, xy_offset: [f64; 2]) -> Self {
        let map = &settings.project.gcode.filament_map.0;
        let offsets = &settings.project.print.extruder_offset.0;
        let offsets = (0..settings.filament.gcode.filament_diameter.0.len())
            .map(|filament| {
                let slot = map
                    .get(filament)
                    .map_or(0, |slot| (slot.0 - 1).max(0) as usize);
                offsets
                    .get(slot)
                    .or(offsets.first())
                    .map_or([0.0; 2], |p| [p.x as f32, p.y as f32])
            })
            .collect();
        Self {
            groups: BTreeMap::new(),
            object: -1,
            print_z: 0.0,
            custom: false,
            offsets,
            xy_offset,
            z_offset: settings.printer.remaining.z_offset.0 as f32,
            machine_frame: MachineFrameTransform::from_printer(&settings.printer.remaining),
            belt_printer: settings.printer.remaining.belt_printer.0,
            max_tag_z: None,
        }
    }

    /// `process_tags`, :3121-3143; unknown/malformed numeric tags retain Native defaults.
    pub(crate) fn tag(&mut self, line: &str, bbl: bool) {
        let Some(comment) = line.strip_prefix(';') else {
            return;
        };
        let role = if bbl { " FEATURE: " } else { "TYPE:" };
        if let Some(role) = comment.strip_prefix(role) {
            self.custom = role == "Custom";
            return;
        }
        if comment.starts_with(" start printing object") {
            self.object = comment
                .split_once(':')
                .and_then(|(_, v)| v.split_whitespace().next())
                .and_then(|v| v.parse().ok())
                .unwrap_or(-1);
            return;
        }
        if comment.starts_with(" stop printing object") {
            self.object = -1;
            return;
        }
        let z = comment.strip_prefix(" Z_HEIGHT:").or_else(|| {
            self.belt_printer
                .then_some(comment)
                .and_then(|c| c.strip_prefix("Z:"))
        });
        let Some(z) = z else {
            return;
        };
        let z = z
            .split_whitespace()
            .next()
            .and_then(|v| v.parse::<f32>().ok())
            .unwrap_or(0.0);
        self.print_z = z;
        if self.belt_printer {
            self.max_tag_z = Some(self.max_tag_z.map_or(z, |max| max.max(z)));
        }
    }

    /// Belt per-layer print Z (`m_belt_layer_zs`, `GCodeViewer.cpp:1633-1645`).
    pub(crate) fn max_tag_z(&self) -> Option<f32> {
        self.max_tag_z
    }

    /// Belt ToolpathOutside uses the back-transformed path box against the bed bounding box
    /// offset by 1 mm (`GCodeViewer.cpp:1681-1688`), not `BuildVolume::all_paths_inside`.
    pub(crate) fn belt_bounds_inside(&self, settings: &ProjectSettings) -> bool {
        let printer = &settings.printer.remaining;
        let plate = polygon(&printer.printable_area.0);
        let Some(bounds) = BoundingBox::from_polygon(&plate) else {
            return true;
        };
        let offset = Point::new(scale(self.xy_offset[0]), scale(self.xy_offset[1]));
        let bed = translated(bounds, offset).inflated(scale(1.0));
        if printer.printable_height.0 > 0.0
            && self
                .groups
                .values()
                .any(|group| f64::from(group.max_print_z) > printer.printable_height.0 + 1.0)
        {
            return false;
        }
        self.groups
            .values()
            .all(|group| contains(bed, group.bounds))
    }

    pub(crate) fn motion(&mut self, delta: [f64; 4], end: [f64; 4], wiping: bool, filament: usize) {
        if wiping
            || self.custom
            || delta[3] <= 0.0
            || (delta[0] == 0.0
                && delta[1] == 0.0
                && (delta[2] == 0.0 || !self.machine_frame.is_active()))
        {
            return;
        }
        // `store_move_vertex:5680`: addition is in f32 before conversion to fixed XY.
        let offset = self.offsets[filament];
        let x = f64::from((end[0] + self.xy_offset[0]) as f32 + offset[0]);
        let y = f64::from((end[1] + self.xy_offset[1]) as f32 + offset[1]);
        let (p, print_z) = if self.machine_frame.is_active() {
            // Match store_move_vertex's float position, then remove the preview offsets
            // before inverting the shear/scale (GCodeProcessor.cpp:2962-2974).
            let raw = Point3d::new(
                x - self.xy_offset[0] - f64::from(offset[0]),
                y - self.xy_offset[1] - f64::from(offset[1]),
                f64::from(end[2] as f32 - self.z_offset) + f64::from(self.z_offset),
            );
            let build = self.machine_frame.apply_inverse(raw);
            (
                Point::new(
                    scale(build.x + self.xy_offset[0]),
                    scale(build.y + self.xy_offset[1]),
                ),
                build.z as f32,
            )
        } else {
            (Point::new(scale(x), scale(y)), self.print_z)
        };
        let group = self.groups.entry((self.object, filament)).or_insert(Group {
            bounds: BoundingBox::new(p, p),
            max_print_z: 0.0,
        });
        group.bounds.merge_point(p);
        group.max_print_z = group.max_print_z.max(print_z);
    }

    /// Called by the core `GCode::export` completion boundary, not standalone move decoding.
    pub(crate) fn check(
        &self,
        settings: &ProjectSettings,
    ) -> Result<PrintableAreaCheck, SliceError> {
        let printer = &settings.printer.remaining;
        let plate = polygon(&printer.printable_area.0);
        let offset = Point::new(scale(self.xy_offset[0]), scale(self.xy_offset[1]));
        let plate_bbox = (plate.points().len() >= 3)
            .then(|| BoundingBox::from_polygon(&plate))
            .flatten()
            .map(|b| translated(b, offset).inflated(scale(2.0)));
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
        let mut print_area_error_infos: BTreeMap<i32, Vec<[i32; 2]>> = BTreeMap::new();
        let mut print_height_error_infos: BTreeMap<i32, Vec<[i32; 2]>> = BTreeMap::new();
        for ((object, filament), group) in &self.groups {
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
            if plate_bbox.is_some_and(|plate| !contains(plate, group.bounds)) {
                error_code |= 1 << 2;
                area_info(&mut print_area_error_infos);
            }
            if !printer.belt_printer.0 && f64::from(group.max_print_z) > printer.printable_height.0
            {
                error_code |= 1 << 3;
                area_info(&mut print_height_error_infos);
            }
            let Some(unprintable) = &unprintable else {
                continue;
            };
            let unprintable_mask = unprintable.mask(group.bounds, offset)?;
            if extruder < unprintable.len()
                && extruder < 64
                && unprintable_mask & (1u64 << extruder) != 0
            {
                error_code |= 1;
                area_info(&mut print_area_error_infos);
            }
            if !printer.belt_printer.0
                && let Some(Nullable::Value(height)) =
                    printer.extruder_printable_height.0.get(extruder)
                && f64::from(group.max_print_z) > height.0
            {
                error_code |= 1 << 1;
                area_info(&mut print_height_error_infos);
                set_limit(&mut limit_filament_maps, *filament, extruder);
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
}

fn set_limit(limits: &mut [u64], filament: usize, extruder: usize) {
    if extruder < 64
        && let Some(limit) = limits.get_mut(filament)
    {
        *limit |= 1u64 << extruder;
    }
}

pub(crate) struct PrintableAreaCheck {
    pub(crate) error_code: u16,
    pub(crate) limit_filament_maps: Vec<u64>,
    pub(crate) print_area_error_infos: BTreeMap<i32, Vec<[i32; 2]>>,
    pub(crate) print_height_error_infos: BTreeMap<i32, Vec<[i32; 2]>>,
}

fn scale(v: f64) -> i64 {
    CoordinateScale::Normal.scaled_delta(v) as i64
}

fn polygon(points: &[Point2d]) -> Polygon {
    Polygon::new(
        points
            .iter()
            .map(|p| Point::new(scale(p.x), scale(p.y)))
            .collect(),
    )
}

fn translated(b: BoundingBox, offset: Point) -> BoundingBox {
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
