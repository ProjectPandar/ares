//! `ModelObject::rotate`, `ModelVolume::rotate`, `center_around_origin`,
//! `ensure_on_bed` (`Model.cpp:1883-1921,1967-1980,3098-3101`).
use super::{Point3d, Project, ProjectVolumeType};

impl Project {
    /// `ModelObject::rotate` without the automatic bed drop: rotates object
    /// volumes and recenters them (`Model.cpp:1967-1974`).
    pub(crate) fn rotate_calibration_object(&mut self, index: usize, delta: [f64; 3]) {
        self.objects[index].rotate_volumes_and_recenter(delta);
    }

    pub(crate) fn apply_object_orientation(&mut self, index: usize, delta: [f64; 3]) {
        let object = &mut self.objects[index];
        object.rotate_volumes_and_recenter(delta);
        // The legacy build-item carrier is object-wide: any auto_drop="0" wins.
        if !object.instances.iter().all(|instance| instance.auto_drop) {
            return;
        }
        // Model.cpp:1644-1671 computes the object's Z bounds from the first instance only.
        let Some(instance) = object.instances.first().map(|instance| instance.transform) else {
            return;
        };
        let mut min_z = f64::INFINITY;
        for volume in object
            .volumes
            .iter()
            .filter(|volume| volume.volume_type == ProjectVolumeType::ModelPart)
        {
            let transform = instance.then(volume.transform);
            min_z = volume
                .mesh
                .vertices()
                .iter()
                .map(|vertex| transform.transform_point(*vertex).z)
                .fold(min_z, f64::min);
        }
        for instance in object
            .instances
            .iter_mut()
            .chain(&mut object.import_instances)
        {
            instance.transform = instance
                .transform
                .pretranslated(Point3d::new(0., 0., -min_z));
        }
    }
}
