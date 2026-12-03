//! `CutUtils.cpp::perform_with_plane`, limited to a single solid volume and instance.

use super::{
    Point3d, Project, ProjectInstance, ProjectMesh, ProjectObject, ProjectVolume,
    ProjectVolumeType, Transform3d,
};
use crate::{
    SliceError,
    geometry::cut_mesh::{CutMesh, cut_mesh},
};

impl Project {
    pub(crate) fn install_cut(&mut self, object: usize, halves: Vec<ProjectObject>) {
        self.delete_object(object);
        self.objects.extend(halves);
    }
}

impl ProjectObject {
    pub(crate) fn cut(
        &self,
        instance: usize,
        z: f64,
        keep: [bool; 2],
        (object_id, volume_id, label): (u32, u32, u32),
    ) -> Result<Vec<Self>, SliceError> {
        let Some(selected) = self.instances.get(instance) else {
            return Err(SliceError::InvalidInput(format!(
                "no instance {instance} of object {}",
                self.id
            )));
        };
        let [volume] = self.volumes.as_slice() else {
            return Err(SliceError::InvalidInput(
                "planar cut requires one solid volume".into(),
            ));
        };
        if volume.volume_type != ProjectVolumeType::ModelPart || volume.mesh.triangles().is_empty()
        {
            return Err(SliceError::InvalidInput(
                "planar cut requires one solid volume".into(),
            ));
        }
        if self.instances.len() != 1 {
            return Err(SliceError::InvalidInput(
                "planar cut requires a single instance".into(),
            ));
        }

        let instance_matrix = selected.transform();
        let offset = instance_matrix.transform_point(Point3d::new(0.0, 0.0, 0.0));
        // `GLGizmoCut3D::get_cut_matrix`: the horizontal plane in the instance frame.
        let cut_offset = z - offset.z;
        let to_cut = instance_matrix
            .without_translation()
            .then(volume.transform)
            .pretranslated(Point3d::new(0.0, 0.0, -cut_offset));
        let mut triangles = volume.mesh.triangles().to_vec();
        if to_cut.linear_determinant() < 0.0 {
            for facet in &mut triangles {
                facet.swap(1, 2);
            }
        }
        let vertices = volume
            .mesh
            .vertices()
            .iter()
            .map(|&point| to_cut.transform_point_f32(point))
            .collect();
        let parts = cut_mesh(vertices, &triangles, 0.0)?;
        let halves = parts
            .into_iter()
            .zip(keep)
            .filter_map(|(part, keep)| (keep && !part.triangles.is_empty()).then_some(part))
            .enumerate()
            .map(|(index, part)| {
                let index = index as u32;
                let ids = [object_id + index, volume_id + index, label + index];
                self.cut_half(part, cut_offset, (selected, volume), ids)
            })
            .collect::<Vec<_>>();
        if halves.is_empty() {
            return Err(SliceError::InvalidInput(
                "the cut would keep no result".into(),
            ));
        }
        Ok(halves)
    }

    fn cut_half(
        &self,
        CutMesh {
            mut vertices,
            triangles,
        }: CutMesh,
        cut_offset: f64,
        (selected, source): (&ProjectInstance, &ProjectVolume),
        [object_id, volume_id, label]: [u32; 3],
    ) -> Self {
        // `add_cut_volume` transforms the mesh back before `add_volume` centers it.
        for point in &mut vertices {
            point[2] += cut_offset as f32;
        }
        let mut min = [f32::INFINITY; 3];
        let mut max = [f32::NEG_INFINITY; 3];
        for point in &vertices {
            for axis in 0..3 {
                min[axis] = min[axis].min(point[axis]);
                max[axis] = max[axis].max(point[axis]);
            }
        }
        let center: [f64; 3] =
            std::array::from_fn(|axis| (f64::from(min[axis]) + f64::from(max[axis])) * 0.5);
        let volume_transform =
            Transform3d::IDENTITY.pretranslated(Point3d::new(center[0], center[1], center[2]));
        let vertices = vertices
            .into_iter()
            .map(|[x, y, z]| {
                Point3d::new(
                    f64::from(x - center[0] as f32),
                    f64::from(y - center[1] as f32),
                    f64::from(z - center[2] as f32),
                )
            })
            .collect();
        let mesh = ProjectMesh::new(vertices, triangles, Vec::new());
        let volume = ProjectVolume::new(
            source.source_model_path.clone(),
            volume_id,
            mesh,
            volume_transform,
            (
                source.name.clone(),
                source.volume_type,
                source.region_overrides.clone(),
                Transform3d::IDENTITY,
            ),
        );
        // `reset_instance_transformation` leaves a translation for the selected
        // instance with a horizontal cut. `ensure_on_bed(false)` drops by its min Z.
        let offset = selected
            .transform
            .transform_point(Point3d::new(0.0, 0.0, 0.0));
        let transform = Transform3d::IDENTITY.pretranslated(Point3d::new(
            offset.x,
            offset.y,
            -f64::from(min[2]),
        ));
        let instance =
            ProjectInstance::new([object_id, 0, label], selected.printable, true, transform);
        Self {
            id: object_id,
            backup_id: None,
            volumes: vec![volume],
            import_instances: vec![instance.clone()],
            instances: vec![instance],
            ..self.clone()
        }
    }
}
