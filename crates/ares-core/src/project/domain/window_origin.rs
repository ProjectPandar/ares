//! Window load `ModelObject::origin_translation`, grounding and the real
//! volume centring of non-3MF model files (`Model.cpp:1896-1907`,
//! `Plater.cpp:10005-10019`). Exports and views read the stored matrices.

use super::{Point3d, Project, ProjectObject};
use crate::plater::transformation::{rotation, with_rotation};
use crate::plater::{SINKING_MIN_Z_THRESHOLD, SINKING_Z_THRESHOLD};

impl ProjectObject {
    pub(crate) fn origin_translation(&self) -> Point3d {
        self.origin_translation
    }

    fn model_part_z_range(&self) -> Option<(f64, f64, usize)> {
        let first = self.instances.first()?;
        let mut min_z = f64::INFINITY;
        let mut max_z = f64::NEG_INFINITY;
        let mut parts = 0usize;
        for volume in &self.volumes {
            if volume.volume_type() != crate::ProjectVolumeType::ModelPart {
                continue;
            }
            parts += 1;
            let matrix = first.transform.then(volume.transform);
            let m = matrix.as_matrix();
            let row_z = [m[2][0], m[2][1], m[2][2]];
            let shift_z = m[2][3];
            let mut this_min = f64::MAX;
            let mut this_max = -f64::MAX;
            for vertex in volume.mesh().vertices() {
                let z = row_z[0] * vertex.x + row_z[1] * vertex.y + row_z[2] * vertex.z;
                this_min = this_min.min(z);
                this_max = this_max.max(z);
            }
            min_z = min_z.min(this_min + shift_z);
            max_z = max_z.max(this_max + shift_z);
        }
        (parts != 0).then_some((min_z, max_z, parts))
    }

    /// `ModelObject::ensure_on_bed(allow_negative_z)` (`Model.cpp:1909-1934`):
    /// grounds every instance of an auto-drop object, using the first
    /// instance's model-part Z range. `allow_negative_z` is true for a 3MF
    /// project file and false for geometry imports.
    pub(crate) fn ensure_window_on_bed(&mut self, allow_negative_z: bool) {
        if !self
            .instances
            .first()
            .is_some_and(|instance| instance.auto_drop)
        {
            return;
        }
        let Some((min_z, max_z, parts)) = self.model_part_z_range() else {
            return;
        };
        let z_offset = grounding_z_offset(min_z, max_z, parts, allow_negative_z);
        if z_offset != 0.0 {
            let shift = Point3d::new(0.0, 0.0, z_offset);
            for item in self.instances.iter_mut().chain(&mut self.import_instances) {
                item.transform = item.transform.pretranslated(shift);
            }
        }
    }

    /// `ModelObject::center_around_origin` for the non-3MF window load:
    /// volumes move by `T(shift)`, the stored instance frame takes the
    /// inverse `T(-shift)`, and `origin_translation` accumulates `shift`.
    pub(crate) fn center_window_volumes(&mut self) {
        for volume in &mut self.volumes {
            let transform = volume.transform;
            volume.transform = with_rotation(transform, rotation(transform));
        }
        let mut min = [f64::INFINITY; 3];
        let mut max = [f64::NEG_INFINITY; 3];
        let mut any = false;
        for volume in &self.volumes {
            for vertex in volume.mesh().vertices() {
                let point = volume.transform.transform_point(*vertex);
                any = true;
                min = [
                    min[0].min(point.x),
                    min[1].min(point.y),
                    min[2].min(point.z),
                ];
                max = [
                    max[0].max(point.x),
                    max[1].max(point.y),
                    max[2].max(point.z),
                ];
            }
        }
        if !any {
            return;
        }
        let shift = Point3d::new(
            -(min[0] + max[0]) * 0.5,
            -(min[1] + max[1]) * 0.5,
            -(min[2] + max[2]) * 0.5,
        );
        if shift.x == 0.0 && shift.y == 0.0 && shift.z == 0.0 {
            return;
        }
        self.origin_translation = add(self.origin_translation, shift);
        for volume in &mut self.volumes {
            volume.transform = volume.transform.pretranslated(shift);
        }
        let inverse = negate(shift);
        for instance in self.instances.iter_mut().chain(&mut self.import_instances) {
            instance.transform = instance.transform.translated(inverse);
        }
    }
}

fn grounding_z_offset(min_z: f64, max_z: f64, parts: usize, allow_negative_z: bool) -> f64 {
    if !allow_negative_z {
        return -min_z;
    }
    if parts == 1 {
        return if min_z >= SINKING_Z_THRESHOLD || max_z < 0.0 {
            -min_z
        } else {
            0.0
        };
    }
    if max_z < SINKING_MIN_Z_THRESHOLD {
        SINKING_MIN_Z_THRESHOLD - max_z
    } else {
        0.0
    }
}

fn add(a: Point3d, b: Point3d) -> Point3d {
    Point3d::new(a.x + b.x, a.y + b.y, a.z + b.z)
}

fn negate(a: Point3d) -> Point3d {
    Point3d::new(-a.x, -a.y, -a.z)
}

impl Project {
    pub(crate) fn ensure_window_on_bed(&mut self, allow_negative_z: bool) {
        for object in &mut self.objects {
            object.ensure_window_on_bed(allow_negative_z);
        }
    }

    pub(crate) fn center_window_volumes(&mut self) {
        for object in &mut self.objects {
            object.center_window_volumes();
        }
    }
}
