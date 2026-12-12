//! `PartPlateList` (`slic3r/GUI/PartPlate.cpp`): the plate grid, the
//! instances each plate holds, and the unprintable plate beside the grid.

use std::collections::BTreeSet;

use crate::Project;
use crate::arrangement::imex_zones::ImexZoneLayout;
use crate::project::{compute_colum_count, plate_origin_at};
use crate::project_slice::gcode_emit::wipe_tower_estimate::config::DynamicPrintConfig;

#[path = "plate_list/arrange.rs"]
mod arrange;
mod exclusion_filaments;
#[path = "plate_list/extruders.rs"]
mod extruders;
mod imex;
mod outside;
pub(crate) use extruders::volume_extruders;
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

/// A world bounding box `(min, max)`.
pub(super) type BoundingBox = ([f64; 3], [f64; 3]);

/// `BuildVolume::SceneEpsilon` (`BuildVolume.hpp:106`, `EPSILON`, `libslic3r.h:52`).
const SCENE_EPSILON: f64 = 1e-4;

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
pub(super) struct Plate {
    pub(super) origin: [f64; 2],
    pub(super) instances: BTreeSet<InstanceKey>,
    /// The loaded plate this one came from (its documents and per-plate data).
    pub(super) source: Option<usize>,
    /// `PartPlate::m_locked` (`PartPlate.hpp:133`).
    pub(super) locked: bool,
    /// The grouping the plate's dialog set, over the source plate's keys.
    pub(super) grouping: Option<super::PlateGrouping>,
}

#[derive(Clone, Debug)]
pub(super) struct PlateList {
    pub(super) plates: Vec<Plate>,
    pub(super) unprintable: Plate,
    /// `m_plate_width`, `m_plate_depth`, `m_plate_height`.
    size: (i32, i32),
    height: i32,
    /// The printable area's bounding box before the plate offset (`m_shape`).
    shape: ([f64; 2], [f64; 2]),
    cols: usize,
}

impl PlateList {
    pub(super) fn new(
        plates: Vec<BTreeSet<InstanceKey>>,
        size: (i32, i32),
        height: i32,
        shape: ([f64; 2], [f64; 2]),
    ) -> Self {
        let cols = compute_colum_count(plates.len());
        let plates = plates
            .into_iter()
            .enumerate()
            .map(|(index, instances)| Plate {
                origin: origin(index, cols, size),
                instances,
                source: Some(index),
                locked: false,
                grouping: None,
            })
            .collect::<Vec<_>>();
        let mut list = Self {
            unprintable: Plate {
                origin: [0.0; 2],
                instances: BTreeSet::new(),
                source: None,
                locked: false,
                grouping: None,
            },
            plates,
            size,
            height,
            shape,
            cols,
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

    /// `compute_origin_for_unprintable` (`PartPlate.cpp:3942-3949`).
    fn origin_for_unprintable(&self) -> [f64; 2] {
        let count = self.plates.len();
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

    /// `PartPlate::get_build_volume(true)` (`PartPlate.cpp:5263-5282`) of the plate at `index`: the
    /// box of the nozzle areas' shared polygon (`get_shared_poly` of the areas moved by the plate
    /// origin, `set_shape` `:5150-5173`) when there are any, else the plate box.
    pub(in crate::plater) fn shared_build_volume(
        &self,
        index: usize,
        extruder_areas: &[Vec<crate::Point2d>],
    ) -> Result<BoundingBox, crate::SliceError> {
        let origin = self.plates[index].origin;
        let [first, rest @ ..] = extruder_areas else {
            return Ok(self.plate_box(origin));
        };
        let moved = |area: &Vec<crate::Point2d>| {
            area.iter()
                .map(|point| crate::Point2d {
                    x: point.x + origin[0],
                    y: point.y + origin[1],
                })
                .collect::<Vec<_>>()
        };
        let rest: Vec<_> = rest.iter().map(moved).collect();
        let shared = super::arrange_job::shared_poly(&moved(first), &rest)?;
        let unscale = |value: i64| value as f64 * crate::arrangement::SCALING_FACTOR;
        let (mut min, mut max) = ([f64::MAX; 2], [f64::MIN; 2]);
        for point in &shared {
            for (axis, value) in [point.x(), point.y()].into_iter().enumerate() {
                min[axis] = min[axis].min(unscale(value));
                max[axis] = max[axis].max(unscale(value));
            }
        }
        Ok((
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
        ))
    }

    /// `PartPlate::get_build_volume` (`PartPlate.cpp:3280-3299`) of a plate at `origin`.
    pub(in crate::plater) fn plate_box(&self, origin: [f64; 2]) -> BoundingBox {
        let (min, max) = self.shape;
        (
            [
                min[0] + origin[0] - SCENE_EPSILON,
                min[1] + origin[1] - SCENE_EPSILON,
                -SCENE_EPSILON,
            ],
            [
                max[0] + origin[0] + SCENE_EPSILON,
                max[1] + origin[1] + SCENE_EPSILON,
                f64::from(self.height) + SCENE_EPSILON,
            ],
        )
    }

    /// `PartPlate::intersect_instance` (`PartPlate.cpp:2665-2688`); the
    /// unprintable plate tests `is_left_top_of` (`:2690-2708`).
    fn intersects(&self, plate: &Plate, printable: bool, bbox: &BoundingBox) -> bool {
        if !printable {
            return plate.origin[0] <= bbox.0[0] && plate.origin[1] >= bbox.0[1];
        }
        let (min, max) = self.plate_box(plate.origin);
        (0..3).all(|axis| min[axis] < bbox.1[axis] && max[axis] > bbox.0[axis])
    }

    /// `PartPlateList::notify_instance_update` (`PartPlate.cpp:5039-5170`)
    /// for a moved or rotated instance.
    /// `PartPlateList::notify_instance_removed(obj, instance)` (`PartPlate.cpp:7396-7425`): the
    /// instance leaves the plate holding it and the unprintable plate.
    pub(super) fn notify_instance_removed(&mut self, key: InstanceKey) {
        for plate in self.plates.iter_mut().chain([&mut self.unprintable]) {
            plate.instances.remove(&key);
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
        }
    }

    /// `PartPlateList::clear()` (`PartPlate.cpp:6454-6499`, `delete_plates` false): every plate and
    /// the unprintable plate lose their instances; `PartPlate::clear` (`:4173-4184`) keeps the plates'
    /// locks and settings.
    pub(super) fn clear(&mut self) {
        for plate in self.plates.iter_mut().chain([&mut self.unprintable]) {
            plate.instances.clear();
        }
    }

    pub(super) fn notify_instance_update(&mut self, model: &impl PlateModel, key: InstanceKey) {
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
                return;
            }
            self.plates[index].instances.remove(&key);
        } else if self.unprintable.instances.contains(&key) {
            if self.intersects(&self.unprintable, false, &bbox) {
                return;
            }
            self.unprintable.instances.remove(&key);
        }
        if let Some(index) =
            (0..self.plates.len()).find(|index| self.intersects(&self.plates[*index], true, &bbox))
        {
            self.plates[index].instances.insert(key);
        } else if self.intersects(&self.unprintable, false, &bbox) {
            self.unprintable.instances.insert(key);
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
        self.plates.push(Plate {
            origin: origin(new_index, cols, self.size),
            instances: BTreeSet::new(),
            source: None,
            locked: false,
            grouping: None,
        });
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
