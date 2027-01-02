//! `--center` placement: `Model.cpp:704-722` (`center_instances_around_point`)
//! and `OrcaSlicer.cpp:4378-4392` (Z ground drop after centering).

mod instance_box;

use instance_box::merge_instance_volume_bounds;

use super::{Point3d, Project, ProjectInstance, ProjectObject, ProjectVolume, ProjectVolumeType};
use crate::plater::transformation::{rotation, with_rotation};

/// `libslic3r.h:52`: the no-op threshold for centering shifts.
const EPSILON: f64 = 1e-4;
/// `SINKING_Z_THRESHOLD` (`Model.hpp:1972`, a `float`).
const SINKING_Z_THRESHOLD: f64 = -0.001_f32 as f64;
/// `SINKING_MIN_Z_THRESHOLD` (`Model.hpp:1973`).
const SINKING_MIN_Z_THRESHOLD: f64 = 0.05;

impl ProjectObject {
    /// `Plater::layers_height_allowed()` (`Plater.cpp:15189-15200`): the object's first
    /// instance has a model part whose `ModelObject::max_z()` (`Model.cpp:1651-1685`) is above
    /// `SINKING_Z_THRESHOLD`. Uses the mesh's cached local bounds and convex hull; no per-vertex
    /// walk when the cached bounds apply.
    pub fn layer_height_allowed(&self) -> bool {
        let Some(first) = self.instances.first() else {
            return false;
        };
        let mut bbox = ([f64::MAX; 3], [f64::MIN; 3]);
        for volume in self
            .volumes
            .iter()
            .filter(|volume| volume.volume_type() == ProjectVolumeType::ModelPart)
        {
            merge_instance_volume_bounds(&mut bbox, first.transform(), volume);
        }
        bbox.1[2] > SINKING_Z_THRESHOLD
    }
}

impl Project {
    /// `Model::center_instances_around_point`: shift every instance offset by
    /// `point - world_bbox_center.xy`; `false` when the shift is below
    /// `EPSILON`. Z never moves here.
    pub(crate) fn center_instances_around_point(&mut self, point: [f64; 2]) -> bool {
        let mut min = [f64::INFINITY; 3];
        let mut max = [f64::NEG_INFINITY; 3];
        let instances = self.objects.iter().flat_map(|object| {
            object
                .instances
                .iter()
                .map(move |instance| (object, instance.transform))
        });
        for (object, transform) in instances {
            for point in world_vertices(object, transform) {
                merge_bbox_point(&mut min, &mut max, point);
            }
        }
        let shift = [
            point[0] - (min[0] + max[0]) * 0.5,
            point[1] - (min[1] + max[1]) * 0.5,
        ];
        if shift.iter().all(|value| value.abs() < EPSILON) {
            return false;
        }
        for object in &mut self.objects {
            for instance in object
                .instances
                .iter_mut()
                .chain(&mut object.import_instances)
            {
                instance.transform = instance
                    .transform
                    .pretranslated(Point3d::new(shift[0], shift[1], 0.0));
            }
        }
        true
    }

    /// `OrcaSlicer.cpp:4013` `plate_obj_size_infos` object bbox: the world
    /// bounding box over every model-part instance (`Model.cpp:1603-1618`).
    pub(crate) fn instances_world_bbox(&self) -> ([f64; 3], [f64; 3]) {
        let mut min = [f64::INFINITY; 3];
        let mut max = [f64::NEG_INFINITY; 3];
        let instances = self.objects.iter().flat_map(|object| {
            object
                .instances
                .iter()
                .map(move |instance| (object, instance.transform))
        });
        for (object, transform) in instances {
            for point in world_vertices(object, transform) {
                merge_bbox_point(&mut min, &mut max, point);
            }
        }
        (min, max)
    }

    /// `ModelObject::instance_bounding_box` (`Model.cpp:1607-1619`) of one
    /// instance over the object's model parts.
    pub(crate) fn instance_bounding_box(
        &self,
        object: usize,
        instance: usize,
    ) -> ([f64; 3], [f64; 3]) {
        let transform = self.objects[object].instances[instance].transform();
        let mut bbox = ([f64::MAX; 3], [f64::MIN; 3]);
        for volume in self.objects[object]
            .volumes
            .iter()
            .filter(|volume| volume.volume_type() == super::ProjectVolumeType::ModelPart)
        {
            merge_instance_volume_bounds(&mut bbox, transform, volume);
        }
        bbox
    }

    /// `ModelObject::instance_bounding_box` (`Model.cpp:1607-1619`) merged
    /// over the requested source objects' instances.
    pub(crate) fn objects_world_bbox(&self, sources: &[usize]) -> Option<([f64; 3], [f64; 3])> {
        let mut min = [f64::INFINITY; 3];
        let mut max = [f64::NEG_INFINITY; 3];
        for &source in sources {
            let Some(object) = self.objects.get(source) else {
                continue;
            };
            let points = object
                .instances
                .iter()
                .flat_map(|instance| world_vertices(object, instance.transform()));
            for point in points {
                merge_bbox_point(&mut min, &mut max, point);
            }
        }
        min[0].is_finite().then_some((min, max))
    }

    /// `PartPlate::get_objects_bounding_box` (PartPlate.cpp:4741–4759) uses only
    /// the instances on that plate, from objects retained by the BBS importer.
    pub(crate) fn imported_plate_bbox(
        &self,
        plate: &super::PlateMetadata,
        selected: Option<&super::PlateMetadata>,
    ) -> Option<([f64; 3], [f64; 3])> {
        let mut min = [f64::INFINITY; 3];
        let mut max = [f64::NEG_INFINITY; 3];
        let contains = |instance: &&super::ProjectInstance| {
            plate
                .instances()
                .iter()
                .any(|id| id[0] == instance.object_id() && id[1] == instance.instance_id())
        };
        for object in &self.objects {
            if selected
                .is_some_and(|plate| !plate.instances().iter().any(|id| id[0] == object.id()))
            {
                continue;
            }
            let vertices = object
                .instances
                .iter()
                .filter(contains)
                .flat_map(|instance| world_vertices(object, instance.transform));
            for point in vertices {
                merge_bbox_point(&mut min, &mut max, point);
            }
        }
        min[0].is_finite().then_some((min, max))
    }

    /// `OrcaSlicer.cpp:4382-4392`: per object, instance 0's world bounding box
    /// min Z is subtracted from every instance offset.
    pub(crate) fn drop_instances_to_ground(&mut self) {
        self.ground_objects(|_| true);
    }

    /// `ModelObject::ensure_on_bed(false)` (`Model.cpp:1896–1919`): only
    /// auto-drop objects are shifted by their first instance's min Z.
    pub fn ensure_import_objects_on_bed(&mut self) {
        self.ground_objects(|object| object.instances.iter().all(|instance| instance.auto_drop));
    }

    /// `ModelObject::ensure_on_bed(false)` (`Model.cpp:1896-1919`) for the
    /// listed objects: each shifts by its first instance's minimum Z.
    pub(crate) fn ensure_objects_on_bed(&mut self, objects: &[usize]) {
        for &object in objects {
            if let Some(object) = self.objects.get_mut(object) {
                object.ensure_on_bed();
            }
        }
    }

    /// `Plater::changed_object` (`Plater.cpp:22371-22378`) FFF grounding:
    /// `ModelObject::ensure_on_bed(true)` (`Model.cpp:1909-1932`).
    pub(crate) fn ensure_objects_on_bed_allow_negative_z(&mut self, objects: &[usize]) {
        for &object in objects {
            if let Some(object) = self.objects.get_mut(object) {
                object.ensure_on_bed_allow_negative_z();
            }
        }
    }

    fn ground_objects(&mut self, should_drop: impl Fn(&super::ProjectObject) -> bool) {
        for object in self.objects.iter_mut().filter(|object| should_drop(object)) {
            ground_object(object);
        }
    }
}

pub(super) fn ground_object(object: &mut super::ProjectObject) {
    let Some(first) = object.instances.first() else {
        return;
    };
    let min_z = world_vertices(object, first.transform)
        .map(|point| point.z)
        .fold(f64::MAX, f64::min);
    if min_z == 0.0 {
        return;
    }
    for instance in object
        .instances
        .iter_mut()
        .chain(&mut object.import_instances)
    {
        instance.transform = instance
            .transform
            .pretranslated(Point3d::new(0.0, 0.0, -min_z));
    }
}

impl super::Project {
    /// `ModelObject::ensure_on_bed()` (`Model.cpp:1909-1926`) for one session object.
    pub(crate) fn ensure_object_on_bed(&mut self, index: usize) {
        if let Some(object) = self.objects.get_mut(index) {
            object.ensure_on_bed();
        }
    }
}

impl super::ProjectObject {
    pub(crate) fn ensure_on_bed(&mut self) {
        if self.instances.iter().all(|instance| instance.auto_drop) {
            ground_object(self);
        }
    }

    /// `ModelObject::ensure_on_bed(true)` (`Model.cpp:1896-1933`) used by
    /// `Plater::changed_object` for FFF: keep a floating object when it has
    /// several model parts, but drop it when its last part is above the bed.
    pub(in crate::project) fn ensure_on_bed_allow_negative_z(&mut self) {
        if !self.instances.iter().all(|instance| instance.auto_drop) {
            return;
        }
        let Some(first) = self.instances.first() else {
            return;
        };
        let mut min_z = f64::INFINITY;
        let mut max_z = f64::NEG_INFINITY;
        let mut parts = 0usize;
        for volume in self
            .volumes
            .iter()
            .filter(|volume| volume.volume_type() == super::ProjectVolumeType::ModelPart)
        {
            parts += 1;
            let matrix = first.transform.then(volume.transform());
            for vertex in volume.mesh().vertices() {
                let z = matrix.transform_point(*vertex).z;
                min_z = min_z.min(z);
                max_z = max_z.max(z);
            }
        }
        if parts == 0 {
            return;
        }
        let z_offset = if parts == 1 {
            if min_z >= SINKING_Z_THRESHOLD || max_z < 0.0 {
                -min_z
            } else {
                0.0
            }
        } else if max_z < SINKING_MIN_Z_THRESHOLD {
            SINKING_MIN_Z_THRESHOLD - max_z
        } else {
            0.0
        };
        if z_offset == 0.0 {
            return;
        }
        for instance in self
            .instances
            .iter_mut()
            .chain(self.import_instances.iter_mut())
        {
            instance.transform = instance
                .transform
                .pretranslated(Point3d::new(0.0, 0.0, z_offset));
        }
    }
}

impl ProjectObject {
    pub(super) fn rotate_volumes_and_recenter(&mut self, delta: [f64; 3]) {
        rotate_volumes_and_recenter(&mut self.volumes, delta);
    }
}

/// `ModelObject::rotate` (`Model.cpp:1883–1894,1958–1965`): shift all
/// volume offsets by the negative center of the rotated raw bounds.
pub(super) fn rotate_volumes_and_recenter(volumes: &mut [ProjectVolume], delta: [f64; 3]) {
    for volume in &mut *volumes {
        let angles = rotation(volume.transform);
        volume.transform = with_rotation(
            volume.transform,
            std::array::from_fn(|i| angles[i] + delta[i]),
        );
    }
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];
    for volume in &*volumes {
        for vertex in volume.mesh.vertices() {
            merge_bbox_point(
                &mut min,
                &mut max,
                volume.transform.transform_point(*vertex),
            );
        }
    }
    let shift = Point3d::new(
        -(min[0] + max[0]) * 0.5,
        -(min[1] + max[1]) * 0.5,
        -(min[2] + max[2]) * 0.5,
    );
    for volume in &mut *volumes {
        volume.transform = volume.transform.pretranslated(shift);
    }
}

/// `ModelObject::instance_convex_hull_bounding_box` (`Model.cpp:1803-1813`):
/// the model-part convex-hull box in world coordinates, starting from the
/// default zero box when no model-part hull exists.
pub(crate) fn instance_convex_hull_bbox(
    object: &ProjectObject,
    instance: &ProjectInstance,
) -> crate::project::plate_bounds::BoundingBox {
    let instance = instance.transform();
    let mut bounds: crate::project::plate_bounds::BoundingBox = ([0.0; 3], [0.0; 3]);
    let mut any = false;
    for volume in object
        .volumes()
        .iter()
        .filter(|volume| volume.volume_type() == super::ProjectVolumeType::ModelPart)
    {
        let matrix = instance.then(volume.transform());
        let mut add = |point: Point3d| {
            if any {
                merge_bbox_point(&mut bounds.0, &mut bounds.1, point);
            } else {
                bounds = ([point.x, point.y, point.z], [point.x, point.y, point.z]);
                any = true;
            }
        };
        if let Some(hull) = volume.mesh().convex_hull_3d() {
            for vertex in &hull.vertices {
                add(matrix.transform_point(Point3d::new(
                    f64::from(vertex[0]),
                    f64::from(vertex[1]),
                    f64::from(vertex[2]),
                )));
            }
        }
    }
    bounds
}

/// First plate whose build volume intersects the instance's convex-hull box
/// (`PartPlateList::reload_all_objects`, `PartPlate.cpp:7490-7544`).
pub(crate) fn geometric_plate_index(
    project: &Project,
    object_index: usize,
    instance_index: usize,
) -> Option<usize> {
    let object = project.objects().get(object_index)?;
    let instance = object.instances().get(instance_index)?;
    let bbox = instance_convex_hull_bbox(object, instance);
    let plate_count = project.plates().len();
    if plate_count == 0 {
        return None;
    }
    let settings = project.settings();
    let shape = crate::project::plate_bounds::shape(settings);
    let size = crate::project::plate_bounds::dimensions(shape);
    let cols = crate::project::compute_colum_count(plate_count);
    let height = settings.printer.remaining.printable_height.0 as i32;
    (0..plate_count).find(|&index| {
        let (x, y) = crate::project::plate_origin_at(index, cols, size);
        let volume = crate::project::plate_bounds::build_volume(shape, [x, y], height);
        crate::project::plate_bounds::intersects(volume, &bbox)
    })
}

/// `Model.cpp:1603-1618 instance_bounding_box`: model-part volume vertices
/// transformed by the instance × volume matrix.
fn world_vertices(
    object: &super::ProjectObject,
    instance: crate::Transform3d,
) -> impl Iterator<Item = Point3d> + '_ {
    object
        .volumes
        .iter()
        .filter(|volume| volume.volume_type() == super::ProjectVolumeType::ModelPart)
        .flat_map(move |volume| {
            let matrix = instance.then(volume.transform());
            volume
                .mesh()
                .vertices()
                .iter()
                .map(move |vertex| matrix.transform_point(*vertex))
        })
}

fn merge_bbox_point(min: &mut [f64; 3], max: &mut [f64; 3], point: Point3d) {
    for (axis, coordinate) in [point.x, point.y, point.z].into_iter().enumerate() {
        min[axis] = min[axis].min(coordinate);
        max[axis] = max[axis].max(coordinate);
    }
}
