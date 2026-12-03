//! `CutUtils.cpp::perform_with_plane`, limited to a single solid volume and instance.

use super::{
    Point3d, Project, ProjectInstance, ProjectMesh, ProjectObject, ProjectVolume,
    ProjectVolumeType, Transform3d,
};
use crate::{
    CutPlacementChoice, SliceError,
    geometry::cut_mesh::{CutMesh, cut_mesh},
    plater::CutPlane,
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
        plane: &CutPlane,
        placement: [Option<CutPlacementChoice>; 2],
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
        let (from_cut, to_cut) = plane.in_instance_frame(offset);
        let instance_linear = instance_matrix.without_translation();
        let has_frame = plane.has_frame();
        let to_cut = if has_frame {
            to_cut.then(instance_linear).then(volume.transform)
        } else {
            to_cut.then(instance_linear.then(volume.transform))
        };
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
            .map(|&point| cut_vertex(to_cut, point, has_frame))
            .collect();
        let parts = cut_mesh(vertices, &triangles, 0.0)?;
        let halves = parts
            .into_iter()
            .zip(placement)
            .enumerate()
            .filter_map(|(side, (part, placement))| {
                let placement = placement?;
                if part.triangles.is_empty() {
                    return None;
                }
                Some((part, plane.placement(side, placement)))
            })
            .enumerate()
            .map(|(index, part)| {
                let index = index as u32;
                let ids = [object_id + index, volume_id + index, label + index];
                self.cut_half(part, (from_cut, has_frame), (selected, volume), ids)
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
        (
            CutMesh {
                mut vertices,
                triangles,
            },
            rotation,
        ): (CutMesh, Transform3d),
        (from_cut, has_frame): (Transform3d, bool),
        (selected, source): (&ProjectInstance, &ProjectVolume),
        [object_id, volume_id, label]: [u32; 3],
    ) -> Self {
        // `add_cut_volume` transforms the mesh back before `add_volume` centers it.
        for point in &mut vertices {
            let [x, y, z] = point.map(f64::from);
            *point = cut_vertex(from_cut, Point3d::new(x, y, z), has_frame);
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
        // `ensure_on_bed` measures the placed mesh after resetting the instance rotation.
        let placed_volume = rotation.then(volume_transform);
        let min_z = if !has_frame && rotation == Transform3d::IDENTITY {
            f64::from(min[2])
        } else {
            mesh.vertices().iter().fold(f64::INFINITY, |min_z, &point| {
                min_z.min(placed_volume.transform_point(point).z)
            })
        };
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
        let offset = selected
            .transform
            .transform_point(Point3d::new(0.0, 0.0, 0.0));
        let transform = rotation.pretranslated(Point3d::new(offset.x, offset.y, -min_z));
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

fn cut_vertex(frame: Transform3d, point: Point3d, has_frame: bool) -> [f32; 3] {
    if !has_frame {
        return frame.transform_point_f32(point);
    }
    // `its_transform` widens the mesh vertex before applying its double affine matrix.
    let point = Point3d::new(
        f64::from(point.x as f32),
        f64::from(point.y as f32),
        f64::from(point.z as f32),
    );
    let Point3d { x, y, z } = frame.transform_point(point);
    [x as f32, y as f32, z as f32]
}
