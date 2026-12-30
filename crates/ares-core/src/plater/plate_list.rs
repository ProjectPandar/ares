//! `PartPlateList` (`slic3r/GUI/PartPlate.cpp`): the plate grid, the
//! instances each plate holds, and the unprintable plate beside the grid.

use std::collections::BTreeSet;

use super::session::Model;
use crate::arrangement::imex_zones::ImexZoneLayout;
pub(super) use crate::project::plate_bounds::BoundingBox;
use crate::project::plate_bounds::{self, SCENE_EPSILON, Shape};
use crate::project::{compute_colum_count, plate_origin_at};
use crate::project_slice::gcode_emit::wipe_tower_estimate::config::DynamicPrintConfig;
use crate::{Project, SliceError};
#[path = "plate_list/arrange.rs"]
mod arrange;
mod exclusion_filaments;
#[path = "plate_list/extruders.rs"]
mod extruders;
mod imex;
mod model;
mod outside;
pub(crate) use extruders::volume_extruders;
pub(in crate::plater) use model::Plate;
#[path = "plate_list/tower_default.rs"]
mod tower_default;
pub(super) use tower_default::tower_seed_position;
#[path = "plate_list/wipe_tower.rs"]
mod wipe_tower;
pub(super) use wipe_tower::{Relocation, Towers};
/// `(object index, instance index)`, the key of `PartPlate::obj_to_instance_set`.
pub(super) type InstanceKey = (usize, usize);
/// What `check_outside` reads besides the plates: the model, the full config and every plate's
/// IMEX zones (`PlateList::imex_zones`), computed once per pass.
pub(super) type OutsideInputs<'a> = (&'a Project, &'a DynamicPrintConfig, &'a [ImexZoneLayout]);
/// The model the plate list reads and moves (`PartPlate::m_model`).
pub(super) trait PlateModel {
    /// Every instance in `Model::objects` / `instances` order.
    fn keys(&self) -> Vec<InstanceKey>;
    /// `ModelObject::instance_convex_hull_bounding_box` (`Model.cpp:1623-1638`).
    fn convex_hull_bounding_box(&self, key: InstanceKey) -> BoundingBox;
    /// `ModelInstance::set_offset(get_offset() + offset)`.
    fn translate(&mut self, key: InstanceKey, offset: [f64; 2]);
    /// `PartPlate::valid_instance` (`PartPlate.cpp:595-605` at v2.5.0-beta `345efec64`): the pair
    /// names an instance. A plate keeps a pair whose instance "Delete" removed.
    fn valid_instance(&self, key: InstanceKey) -> bool;
}
#[derive(Clone, Debug)]
pub(super) struct PlateList {
    pub(super) plates: Vec<Plate>,
    pub(super) unprintable: Plate,
    /// `m_plate_width`, `m_plate_depth`, `m_plate_height`.
    size: (i32, i32),
    height: i32,
    /// The printable area's bounding box before the plate offset (`m_shape`).
    shape: Shape,
    cols: usize,
    /// Whether this list is a command-line `PartPlateList` (`m_plater == nullptr`),
    /// so `check_outside` uses the legacy exclusion boxes instead of the resolved
    /// config regions and IMEX zones.
    command_line: bool,
}
/// The bed geometry a config change applies (`on_config_change`).
pub(in crate::plater) struct BedGeometry {
    pub(in crate::plater) size: (i32, i32),
    pub(in crate::plater) height: i32,
    pub(in crate::plater) shape: Shape,
}

impl PlateList {
    pub(super) fn size_width(&self) -> i32 {
        self.size.0
    }

    pub(super) fn size_depth(&self) -> i32 {
        self.size.1
    }

    pub(super) fn size_height(&self) -> i32 {
        self.height
    }

    pub(super) fn shape_bounds(&self) -> Shape {
        self.shape
    }

    /// `PartPlateList::rebuild_plates_after_deserialize` (`PartPlate.cpp:8370-8392`): the
    /// snapshot does not store `m_shape`, so the current printer's shape stays selected.
    pub(super) fn keep_shape(&mut self, shape: Shape) {
        self.shape = shape;
    }

    pub(super) fn new(
        plates: Vec<BTreeSet<InstanceKey>>,
        size: (i32, i32),
        height: i32,
        shape: Shape,
    ) -> Self {
        let cols = compute_colum_count(plates.len());
        let plates = plates
            .into_iter()
            .enumerate()
            .map(|(index, instances)| Plate {
                origin: origin(index, cols, size),
                name: String::new(),
                instances,
                outside: BTreeSet::new(),
                source: Some(index),
                locked: false,
                grouping: None,
                sequences: None,
                spiral_mode: None,
            })
            .collect::<Vec<_>>();
        let mut list = Self {
            unprintable: Plate::empty([0.0; 2]),
            plates,
            size,
            height,
            shape,
            cols,
            command_line: false,
        };
        list.unprintable.origin = list.origin_for_unprintable();
        list
    }
    /// `m_plate_width`, `m_plate_depth`.
    pub(super) fn size(&self) -> (i32, i32) {
        self.size
    }
    pub(super) fn plate_origin(&self, index: usize) -> [f64; 2] {
        self.plates[index].origin
    }

    /// `PartPlateList::reset_size` + `set_shapes` for a changed bed: new size/shape/origins,
    /// instances reassigned to the first plate they intersect, outside flags refreshed.
    pub(in crate::plater) fn apply_bed_change(
        &mut self,
        geometry: BedGeometry,
        project: &mut Project,
        config: &DynamicPrintConfig,
    ) -> Result<(bool, bool), SliceError> {
        let BedGeometry {
            size,
            height,
            shape,
        } = geometry;
        let size_changed = self.size != size || self.height != height;
        let shape_changed = self.shape != shape;
        self.size = size;
        self.height = height;
        self.shape = shape;
        if size_changed {
            self.update_all_plates_pos(false, false, &mut Model(project));
            self.reload_all_objects(&Model(project));
        }
        let zones = self.imex_zones(project, config);
        for index in 0..self.plates.len() {
            let keys: Vec<_> = self.plates[index].instances.iter().copied().collect();
            self.update_outside(index, keys, (project, config, &zones))?;
        }
        Ok((size_changed || shape_changed, size_changed))
    }

    /// `belt_edge_changed`: every instance is checked against its plate again; nothing else moves.
    pub(in crate::plater) fn recheck_belt_edge(
        &mut self,
        project: &Project,
        config: &DynamicPrintConfig,
    ) -> Result<(), SliceError> {
        self.recheck_outside(project, config)
    }

    /// Re-checks every instance against its plate with the current bed shape and areas.
    pub(in crate::plater) fn recheck_outside(
        &mut self,
        project: &Project,
        config: &DynamicPrintConfig,
    ) -> Result<(), SliceError> {
        let zones = self.imex_zones(project, config);
        for index in 0..self.plates.len() {
            let keys: Vec<_> = self.plates[index].instances.iter().copied().collect();
            self.update_outside(index, keys, (project, config, &zones))?;
        }
        Ok(())
    }

    /// `compute_origin_for_unprintable` (`PartPlate.cpp:3942-3949`).
    fn origin_for_unprintable(&self) -> [f64; 2] {
        let count = self.plates.len();
        if self.cols == 0 {
            return [0.0; 2];
        }
        let max_count = self.cols * self.cols;
        if count == max_count {
            origin(max_count + self.cols - 1, self.cols + 1, self.size)
        } else {
            origin(count, self.cols, self.size)
        }
    }

    /// `PartPlate::get_center_origin` (`PartPlate.cpp:4266-4275`) in X and Y: the centre of the plate's
    /// shape box at its origin.
    pub(in crate::plater) fn center_origin(&self, index: usize) -> [f64; 2] {
        let origin = self.plates[index].origin;
        let (min, max) = self.shape;
        std::array::from_fn(|axis| ((min[axis] + origin[axis]) + (max[axis] + origin[axis])) / 2.0)
    }

    /// `PartPlate::get_build_volume(true)` (`PartPlate.cpp:5293-5314`) of the plate at `index`:
    /// the box of the nozzle areas' shared polygon (`get_shared_poly` of the areas moved by the
    /// plate origin, `set_shape` `:5150-5173`), else the plate box.
    pub(in crate::plater) fn shared_build_volume(
        &self,
        index: usize,
        extruder_areas: &[Vec<crate::Point2d>],
        bed: &[crate::Point2d],
    ) -> BoundingBox {
        let origin = self.plates[index].origin;
        if extruder_areas.is_empty() {
            return self.plate_box(origin);
        }
        let moved = |area: &[crate::Point2d]| {
            area.iter()
                .map(|point| crate::Point2d {
                    x: point.x + origin[0],
                    y: point.y + origin[1],
                })
                .collect::<Vec<_>>()
        };
        let moved_areas: Vec<_> = extruder_areas.iter().map(|area| moved(area)).collect();
        let moved_bed = moved(bed);
        let shared = super::arrange_job::shared_poly(&moved_areas, &moved_bed);
        if shared.is_empty() {
            return self.plate_box(origin);
        }
        let unscale = |value: i64| value as f64 * crate::arrangement::SCALING_FACTOR;
        let (mut min, mut max) = ([f64::MAX; 2], [f64::MIN; 2]);
        for point in &shared {
            for (axis, value) in [point.x(), point.y()].into_iter().enumerate() {
                min[axis] = min[axis].min(unscale(value));
                max[axis] = max[axis].max(unscale(value));
            }
        }
        (
            [
                min[0] - SCENE_EPSILON,
                min[1] - SCENE_EPSILON,
                -SCENE_EPSILON,
            ],
            [
                max[0] + SCENE_EPSILON,
                max[1] + SCENE_EPSILON,
                f64::from(self.height) + SCENE_EPSILON,
            ],
        )
    }

    pub(in crate::plater) fn plate_box(&self, origin: [f64; 2]) -> BoundingBox {
        plate_bounds::build_volume(self.shape, origin, self.height)
    }

    /// `PartPlate::intersect_instance` (`PartPlate.cpp:2665-2688`); the
    /// unprintable plate tests `is_left_top_of` (`:2690-2708`).
    fn intersects(&self, plate: &Plate, printable: bool, bbox: &BoundingBox) -> bool {
        if !printable {
            return plate.origin[0] <= bbox.0[0] && plate.origin[1] >= bbox.0[1];
        }
        plate_bounds::intersects(self.plate_box(plate.origin), bbox)
    }

    /// The first printable plate whose box intersects the instance's position
    /// (`PartPlateList::notify_instance_update`'s new-plate search, `PartPlate.cpp:7273-7305`).
    pub(super) fn plate_at_position(
        &self,
        model: &impl PlateModel,
        key: InstanceKey,
    ) -> Option<usize> {
        let bbox = model.convex_hull_bounding_box(key);
        (0..self.plates.len()).find(|index| self.intersects(&self.plates[*index], true, &bbox))
    }

    /// `PartPlateList::notify_instance_update` (`PartPlate.cpp:5039-5170`)
    /// for a moved or rotated instance.
    /// `PartPlateList::notify_instance_removed(obj, instance)` (`PartPlate.cpp:7396-7425`): the
    /// instance leaves the plate holding it and the unprintable plate.
    pub(super) fn notify_instance_removed(&mut self, key: InstanceKey) {
        for plate in self.plates.iter_mut().chain([&mut self.unprintable]) {
            plate.instances.remove(&key);
            plate.outside.remove(&key);
        }
    }

    /// `notify_instance_removed(obj, -1)` (`PartPlate.cpp:7396-7455`): every instance of the object
    /// leaves the plates, and `update_object_index` moves each later object's entries down by one.
    pub(super) fn notify_object_removed(&mut self, object: usize) {
        for plate in self.plates.iter_mut().chain([&mut self.unprintable]) {
            plate.instances = std::mem::take(&mut plate.instances)
                .into_iter()
                .filter(|&(item, _)| item != object)
                .map(|(item, instance)| (if item > object { item - 1 } else { item }, instance))
                .collect();
            plate.outside = std::mem::take(&mut plate.outside)
                .into_iter()
                .filter(|&(item, _)| item != object)
                .map(|(item, instance)| (if item > object { item - 1 } else { item }, instance))
                .collect();
        }
    }

    /// `PartPlateList::clear()` (`PartPlate.cpp:6454-6499`, `delete_plates` false): every plate and
    /// the unprintable plate lose their instances; `PartPlate::clear` (`:4173-4184`) keeps the plates'
    /// locks and settings.
    pub(super) fn clear(&mut self) {
        for plate in self.plates.iter_mut().chain([&mut self.unprintable]) {
            plate.instances.clear();
            plate.outside.clear();
        }
    }

    pub(super) fn notify_instance_update(
        &mut self,
        model: &impl PlateModel,
        key: InstanceKey,
    ) -> Option<usize> {
        let bbox = model.convex_hull_bounding_box(key);
        if let Some(index) = self
            .plates
            .iter()
            .position(|plate| plate.instances.contains(&key))
        {
            // Session instance boxes are plate-local (the stored
            // coordinates), so the holding plate's test is its box at the
            // origin: an instance still intersecting the bed shape keeps
            // its plate (`PartPlate::intersect_instance` in the plate's
            // own frame).
            let (min, max) = self.plate_box([0.0, 0.0]);
            if (0..3).all(|axis| min[axis] < bbox.1[axis] && max[axis] > bbox.0[axis]) {
                return None;
            }
            self.plates[index].instances.remove(&key);
            self.plates[index].outside.remove(&key);
        } else if self.unprintable.instances.contains(&key) {
            if self.intersects(&self.unprintable, false, &bbox) {
                return None;
            }
            self.unprintable.instances.remove(&key);
            self.unprintable.outside.remove(&key);
        }
        if let Some(index) =
            (0..self.plates.len()).find(|index| self.intersects(&self.plates[*index], true, &bbox))
        {
            self.plates[index].instances.insert(key);
            Some(index)
        } else {
            if self.intersects(&self.unprintable, false, &bbox) {
                self.unprintable.instances.insert(key);
            }
            None
        }
    }

    /// `PartPlate::set_pos_and_size` (`PartPlate.cpp:2338-2398`) for an
    /// unchanged size: with `move_instances`, every instance follows the
    /// plate by the integer-truncated origin change.
    fn set_origin(
        plate: &mut Plate,
        origin: [f64; 2],
        move_instances: bool,
        model: &mut impl PlateModel,
    ) {
        if plate.origin == origin {
            return;
        }
        if move_instances {
            let offset = [0, 1].map(|axis| f64::from((origin[axis] - plate.origin[axis]) as i32));
            // `PartPlate::set_pos` skips an invalid pair (`PartPlate.cpp:4211-4212`).
            let valid: Vec<InstanceKey> = plate
                .instances
                .iter()
                .copied()
                .filter(|&key| model.valid_instance(key))
                .collect();
            for key in valid {
                model.translate(key, offset);
            }
        }
        plate.origin = origin;
    }

    /// `update_all_plates_pos_and_size` (`PartPlate.cpp:4872-4890`).
    fn update_all_plates_pos(
        &mut self,
        move_instances: bool,
        move_unprintable: bool,
        model: &mut impl PlateModel,
    ) {
        for index in 0..self.plates.len() {
            let target = origin(index, self.cols, self.size);
            Self::set_origin(&mut self.plates[index], target, move_instances, model);
        }
        let target = self.origin_for_unprintable();
        Self::set_origin(&mut self.unprintable, target, move_unprintable, model);
    }

    /// `PartPlateList::create_plate(true)` (`PartPlate.cpp:4407-4480`) and
    /// `construct_objects_list_for_new_plate` (`:5310-5360`).
    pub(super) fn create_plate(&mut self, model: &mut impl PlateModel) {
        let new_index = self.plates.len();
        let cols = compute_colum_count(new_index + 1);
        let old_cols = compute_colum_count(new_index);
        self.plates
            .push(Plate::empty(origin(new_index, cols, self.size)));
        self.cols = compute_colum_count(self.plates.len());
        if old_cols != cols {
            self.update_all_plates_pos(true, false, model);
        } else {
            let target = self.origin_for_unprintable();
            Self::set_origin(&mut self.unprintable, target, false, model);
        }
        self.unprintable.instances.clear();
        for key in model.keys() {
            if self.plates[..new_index]
                .iter()
                .any(|plate| plate.instances.contains(&key))
            {
                continue;
            }
            let bbox = model.convex_hull_bounding_box(key);
            if self.intersects(&self.plates[new_index], true, &bbox) {
                self.plates[new_index].instances.insert(key);
            } else if self.intersects(&self.unprintable, false, &bbox) {
                self.unprintable.instances.insert(key);
            }
        }
    }

    /// `PartPlateList::delete_plate` (`PartPlate.cpp:4554-4660`): the plate's
    /// instances move with it to the unprintable position, later plates move
    /// up, and the deleted instances go to the last plate or the unprintable one.
    pub(super) fn delete_plate(&mut self, index: usize, model: &mut impl PlateModel) -> bool {
        if index >= self.plates.len() || self.plates.len() <= 1 {
            return false;
        }
        let cols = compute_colum_count(self.plates.len() - 1);
        let old_cols = compute_colum_count(self.plates.len());
        let mut deleted = self.plates.remove(index);
        self.cols = compute_colum_count(self.plates.len());
        let target = self.origin_for_unprintable();
        Self::set_origin(&mut deleted, target, true, model);
        for later in index..self.plates.len() {
            let target = origin(later, self.cols, self.size);
            Self::set_origin(&mut self.plates[later], target, true, model);
        }
        if old_cols != cols {
            self.update_all_plates_pos(true, true, model);
        } else {
            let target = self.origin_for_unprintable();
            Self::set_origin(&mut self.unprintable, target, true, model);
        }
        let last = self.plates.len() - 1;
        // `move_instances_to` (`PartPlate.cpp:5018-5031`): `intersect_instance` and `add_instance`
        // refuse an invalid pair, so it is dropped.
        for key in deleted.instances {
            if !model.valid_instance(key) {
                continue;
            }
            let bbox = model.convex_hull_bounding_box(key);
            if self.intersects(&self.plates[last], true, &bbox) {
                self.plates[last].instances.insert(key);
            } else {
                self.unprintable.instances.insert(key);
            }
        }
        true
    }
}

fn origin(index: usize, cols: usize, size: (i32, i32)) -> [f64; 2] {
    let (x, y) = plate_origin_at(index, cols, size);
    [x, y]
}
