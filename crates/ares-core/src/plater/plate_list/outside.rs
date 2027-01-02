//! `PartPlate::check_outside` (`PartPlate.cpp:4524-4625` at v2.5.0-beta `345efec64`): the plate box
//! test, the sinking volume test, the bed exclusions, through the config regions the GUI reads
//! (`:4562-4601`) or else the legacy area boxes (`:4603-4612`), and the IMEX zones
//! (`:4615-4621`). See `docs/architecture/web-plater-arrange-imex.md`, "A2b2" and "A2c2".

use super::{BoundingBox, InstanceKey, OutsideInputs, PlateList};
use crate::arrangement::imex_zones::imex_hull_violates_zones;
use crate::bed_exclusion::intersection::{part_intersects, triangulated_prism_footprints, z_slab};
use crate::bed_exclusion::{
    BedExcludeRegion, active_bed_exclude_volume_mode, get_bed_excluded_regions_by_extruder,
};
use crate::geometry::{Point, Polygon, intersection_polygons_paths};
use crate::plater::arrange_job::convex_hull_2d;
use crate::plater::selection::instance_bounding_box;
use crate::plater::session::Model;
use crate::project_slice::bed_open_edge::{BedOpenEdge, infinite_axis_edge, open_edge};
use crate::project_slice::gcode_emit::wipe_tower_estimate::config::DynamicPrintConfig;
use crate::{BedExcludeVolumeMode, Project, ProjectVolumeType, SliceError};

/// `SINKING_Z_THRESHOLD` (`Model.hpp:1967`, a `float`).
const SINKING_Z_THRESHOLD: f64 = -0.001_f32 as f64;

/// `scale_(v)` into `Point(double, double)`, which rounds.
fn scaled_point(x: f64, y: f64) -> Point {
    Point::new((x / 1e-6).round() as i64, (y / 1e-6).round() as i64)
}

fn intersects(a: &Polygon, b: &Polygon) -> bool {
    !intersection_polygons_paths(std::slice::from_ref(a), std::slice::from_ref(b))
        .expect("exclusion intersection")
        .is_empty()
}

struct OutsideInstance<'a> {
    origin: [f64; 2],
    key: InstanceKey,
    project: &'a Project,
    config: &'a DynamicPrintConfig,
    instance: BoundingBox,
}

impl OutsideInstance<'_> {
    /// The resolved config region test after translating `region_src` onto the plate.
    fn region_outside(
        &self,
        region_src: &BedExcludeRegion,
        offset: Point,
        instance_hull: &mut impl FnMut() -> Polygon,
    ) -> bool {
        let polygon = translated_region(region_src, offset);
        if !intersects(&polygon, &instance_hull()) {
            return false;
        }
        if self.instance.1[2] < region_src.z_min || self.instance.0[2] > region_src.z_max {
            return false;
        }
        let translated = BedExcludeRegion {
            polygon,
            ..region_src.clone()
        };
        instance_intersects_region(self.project, self.key, &translated)
    }
}

fn translated_region(region_src: &BedExcludeRegion, offset: Point) -> Polygon {
    let mut region = Polygon::new(
        region_src
            .polygon
            .points()
            .iter()
            .map(|p| Point::new(p.x() + offset.x(), p.y() + offset.y()))
            .collect(),
    );
    if !region.is_counter_clockwise() {
        region.reverse();
    }
    region
}

/// The active nozzle's resolved bed-exclusion regions: `Some(hit)` when any region was checked.
fn resolved_regions_outside(
    context: &OutsideInstance<'_>,
    instance_hull: &mut impl FnMut() -> Polygon,
) -> Option<bool> {
    let regions_by_extruder = get_bed_excluded_regions_by_extruder(context.config);
    let mode = active_bed_exclude_volume_mode(context.config);
    let offset = scaled_point(context.origin[0], context.origin[1]);
    let mut checked = false;
    for region_src in regions_by_extruder.first().into_iter().flatten() {
        if mode != BedExcludeVolumeMode::Shared && region_src.is_collision_volume() {
            continue;
        }
        checked = true;
        if context.region_outside(region_src, offset, instance_hull) {
            return Some(true);
        }
    }
    checked.then_some(false)
}

/// `ModelInstance::intersects_bed_exclude_region` (`Model.cpp:3753-3836`), yes/no: any model part
/// through `instance matrix * volume matrix`.
fn instance_intersects_region(
    project: &Project,
    (object, instance): InstanceKey,
    region: &BedExcludeRegion,
) -> bool {
    if region.polygon.points().len() < 3 {
        return false;
    }
    let Some(slab) = z_slab(region) else {
        return false;
    };
    let footprints = triangulated_prism_footprints(&region.polygon);
    if footprints.is_empty() {
        return false;
    }
    let object = &project.objects()[object];
    let instance_matrix = object.instances()[instance].transform();
    object
        .volumes()
        .iter()
        .filter(|volume| volume.volume_type() == ProjectVolumeType::ModelPart)
        .any(|volume| {
            let mesh = volume.mesh();
            let matrix = instance_matrix.then(volume.transform());
            part_intersects(
                (mesh.vertices(), mesh.triangles()),
                matrix,
                slab,
                &footprints,
            )
        })
}

/// The legacy area boxes (`m_exclude_bounding_box`, `PartPlate.cpp:626-643`): every four
/// `bed_exclude_area` points moved by the plate origin (`set_shape`, `:5159-5161`), as
/// `BoundingBoxf3::polygon(true)` (`BoundingBox.cpp:119-134`) with truncated coordinates.
fn exclude_boxes(config: &DynamicPrintConfig, origin: [f64; 2]) -> Vec<Polygon> {
    let area = config.option("bed_exclude_area").points();
    area.as_chunks::<4>()
        .0
        .iter()
        .map(|corners| {
            let (mut min, mut max) = ([f64::MAX; 2], [f64::MIN; 2]);
            for corner in corners {
                for axis in 0..2 {
                    let value = corner[axis] + origin[axis];
                    min[axis] = min[axis].min(value);
                    max[axis] = max[axis].max(value);
                }
            }
            let point = |x: f64, y: f64| Point::new((x / 1e-6) as i64, (y / 1e-6) as i64);
            Polygon::new(vec![
                point(min[0], min[1]),
                point(max[0], min[1]),
                point(max[0], max[1]),
                point(min[0], max[1]),
            ])
        })
        .collect()
}

impl PlateList {
    /// Marks this list as the CLI `PartPlateList` (`m_plater == nullptr`).
    pub(in crate::plater) fn mark_command_line(&mut self) {
        self.command_line = true;
    }

    pub(in crate::plater) fn is_command_line(&self) -> bool {
        self.command_line
    }

    /// `PartPlate::contains(const BoundingBoxf3&)` (`PartPlate.cpp:5345-5356`): the plate
    /// shape's box in X and Y widened by `BedEpsilon`, any depth below the bed up to 1000 mm,
    /// and the belt's open edge (`open_belt_edge`).
    pub(in crate::plater) fn contains(
        &self,
        index: usize,
        bbox: &BoundingBox,
        belt_edge: Option<BedOpenEdge>,
    ) -> bool {
        // `BuildVolume::BedEpsilon`: `3. * EPSILON`.
        const BED_EPSILON: f64 = 3.0 * 1e-4;
        let origin = self.plates[index].origin;
        let (shape_min, shape_max) = self.shape;
        let mut min = [
            shape_min[0] + origin[0] - BED_EPSILON,
            shape_min[1] + origin[1] - BED_EPSILON,
            -1e10,
        ];
        let mut max = [
            shape_max[0] + origin[0] + BED_EPSILON,
            shape_max[1] + origin[1] + BED_EPSILON,
            1e3,
        ];
        let mut xy_min = [min[0], min[1]];
        let mut xy_max = [max[0], max[1]];
        open_edge(&mut xy_min, &mut xy_max, belt_edge);
        min[..2].copy_from_slice(&xy_min);
        max[..2].copy_from_slice(&xy_max);
        (0..3).all(|axis| min[axis] <= bbox.0[axis] && bbox.1[axis] <= max[axis])
    }

    /// `check_outside`: a CLI plate list (`m_plater == nullptr`) skips the resolved
    /// config regions (`PartPlate.cpp:4562-4601`) and IMEX zones (`:829-837,4615-4621`),
    /// using only the legacy exclusion boxes (`:4603-4612`); a plater list uses the
    /// resolved regions and IMEX zones.
    pub(super) fn outside(
        &self,
        index: usize,
        key: InstanceKey,
        (project, config, zones): OutsideInputs<'_>,
    ) -> Result<bool, SliceError> {
        let mut hull = None::<Polygon>;
        let mut instance_hull = || {
            hull.get_or_insert_with(|| {
                let object = &project.objects()[key.0];
                convex_hull_2d(object, object.instances()[key.1].transform())
            })
            .clone()
        };
        let origin = self.plates[index].origin;
        if self.outside_plate_or_exclusions(origin, key, (project, config), &mut instance_hull)? {
            return Ok(true);
        }
        if self.is_command_line() {
            return Ok(false);
        }
        // `imex_hull_violates` (`:1174-1178`) on the plate's secondary zones and collision strips.
        let zones = &zones[index];
        if zones.secondary_zone_boxes.is_empty() && zones.collision_zones.is_empty() {
            return Ok(false);
        }
        let hull = instance_hull();
        Ok(imex_hull_violates_zones(&zones.secondary_zone_boxes, &hull)
            || imex_hull_violates_zones(&zones.collision_zones, &hull))
    }

    /// `check_outside` up to its IMEX branch.
    fn outside_plate_or_exclusions(
        &self,
        origin: [f64; 2],
        key: InstanceKey,
        (project, config): (&Project, &DynamicPrintConfig),
        instance_hull: &mut impl FnMut() -> Polygon,
    ) -> Result<bool, SliceError> {
        let instance = instance_bounding_box(project, key);
        let belt_edge = (!self.is_command_line())
            .then(|| infinite_axis_edge(&project.settings().printer.remaining))
            .flatten();
        let (mut min, mut max) = self.plate_box(origin);
        {
            let mut xy_min = [min[0], min[1]];
            let mut xy_max = [max[0], max[1]];
            open_edge(&mut xy_min, &mut xy_max, belt_edge);
            min[..2].copy_from_slice(&xy_min);
            max[..2].copy_from_slice(&xy_max);
        }
        if instance.1[2] > min[2] {
            min[2] += instance.0[2];
        }
        if instance.0[2] < SINKING_Z_THRESHOLD {
            let intersects =
                (0..3).all(|axis| min[axis] < instance.1[axis] && max[axis] > instance.0[axis]);
            if !intersects {
                return Ok(true);
            }
            return crate::project_slice::instance_partly_outside(
                project,
                (origin[0], origin[1]),
                key,
                belt_edge,
            );
        }
        if !(0..3).all(|axis| min[axis] <= instance.0[axis] && instance.1[axis] <= max[axis]) {
            return Ok(true);
        }
        let context = OutsideInstance {
            origin,
            key,
            project,
            config,
            instance,
        };
        let resolved = (!self.is_command_line())
            .then(|| resolved_regions_outside(&context, instance_hull))
            .flatten();
        if let Some(hit) = resolved {
            return Ok(hit);
        }
        if exclude_boxes(config, origin)
            .iter()
            .any(|exclude_box| intersects(exclude_box, &instance_hull()))
        {
            return Ok(true);
        }
        Ok(false)
    }

    /// Trailing plate recycling after outside admission (`PartPlate.cpp:8387-8405`).
    pub(in crate::plater) fn recycle_trailing_plates(
        &mut self,
        project: &mut Project,
        config: &DynamicPrintConfig,
    ) -> Result<(), SliceError> {
        let mut index = self.plates.len().saturating_sub(1);
        while index > 0 {
            let deletable = self.plates[index].instances.is_empty()
                || !self.plate_has_printable_instances(index, project);
            if deletable {
                index = self.recycle_trailing_plate(index, project, config)?;
                continue;
            }
            if self.plates[index].locked {
                index -= 1;
                continue;
            }
            break;
        }
        Ok(())
    }

    /// Deletes trailing plate `index`, checks the instances moved into the new last plate,
    /// and returns the next candidate.
    fn recycle_trailing_plate(
        &mut self,
        index: usize,
        project: &mut Project,
        config: &DynamicPrintConfig,
    ) -> Result<usize, SliceError> {
        let known_index = if index == self.plates.len() - 1 {
            index - 1
        } else {
            self.plates.len() - 1
        };
        let existing = self.plates[known_index].instances.clone();
        let old_len = self.plates.len();
        self.delete_plate(index, &mut Model(project));
        project.remove_plate_custom_gcodes(index, old_len);
        let new_last = self.plates.len() - 1;
        let moved: Vec<_> = self.plates[new_last]
            .instances
            .difference(&existing)
            .copied()
            .collect();
        self.update_outside(new_last, moved, (project, config, &[]))?;
        Ok(index.saturating_sub(1))
    }

    /// Refreshes the outside flags of `keys` on the plates holding them, building the config and
    /// IMEX zones once for the whole edit (`PartPlate::notify_instance_update`, `PartPlate.cpp:7399`).
    pub(in crate::plater) fn refresh_instances_outside(
        &mut self,
        project: &Project,
        keys: &[InstanceKey],
    ) -> Result<(), SliceError> {
        if keys.is_empty() {
            return Ok(());
        }
        let config = DynamicPrintConfig::new(project.settings())?;
        let zones = self.imex_zones(project, &config);
        let mut by_plate: std::collections::BTreeMap<usize, Vec<InstanceKey>> =
            std::collections::BTreeMap::new();
        for &key in keys {
            if let Some(index) = self
                .plates
                .iter()
                .position(|plate| plate.instances.contains(&key))
            {
                by_plate.entry(index).or_default().push(key);
            }
        }
        for (index, keys) in by_plate {
            self.update_outside(index, keys, (project, &config, &zones))?;
        }
        Ok(())
    }

    /// Applies `check_outside` to `keys`, replacing their membership in the outside set.
    pub(super) fn update_outside(
        &mut self,
        index: usize,
        keys: impl IntoIterator<Item = InstanceKey>,
        inputs: OutsideInputs<'_>,
    ) -> Result<(), SliceError> {
        for key in keys {
            let outside = self.outside(index, key, inputs)?;
            let outside_set = &mut self.plates[index].outside;
            if outside {
                outside_set.insert(key);
            } else {
                outside_set.remove(&key);
            }
        }
        Ok(())
    }

    /// `PartPlate::has_printable_instances` (`PartPlate.cpp:4961-4982`).
    fn plate_has_printable_instances(&self, index: usize, project: &Project) -> bool {
        let plate = &self.plates[index];
        plate.instances.iter().any(|&(object, instance)| {
            project
                .objects()
                .get(object)
                .and_then(|object| object.instances().get(instance))
                .is_some_and(|placed| placed.printable())
                && !plate.outside.contains(&(object, instance))
        })
    }
}
