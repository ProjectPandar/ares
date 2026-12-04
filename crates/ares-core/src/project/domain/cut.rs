//! `CutUtils.cpp::perform_with_plane`, limited to a single solid volume and instance.

use super::{
    Point3d, Project, ProjectInstance, ProjectMesh, ProjectObject, ProjectVolume,
    ProjectVolumeType, Transform3d,
};
use crate::{
    SliceError,
    geometry::cut_mesh::{CutMesh, cut_mesh},
    plater::{CutOutput, CutPlane},
    project::cut_information::CutIdentity,
};

mod connector;
mod dowel;
mod one_sided;
mod snap;

impl Project {
    pub(crate) fn install_cut(&mut self, object: usize, mut replacements: Vec<ProjectObject>) {
        let mut connectors = replacements[0]
            .volumes
            .iter()
            .filter_map(|volume| volume.cut_connector);
        if let Some(connector) = connectors.next() {
            let count = 1 + connectors.count();
            let mut id = u64::from(replacements[0].id());
            while self
                .objects
                .iter()
                .any(|object| object.cut_identity.is_some_and(|cut| cut.id == id))
            {
                id += 1;
            }
            for member in &mut replacements {
                member.cut_identity = Some(CutIdentity::new(id, connector.kind, count));
            }
        }
        self.delete_object(object);
        self.objects.extend(replacements);
    }
}

impl ProjectObject {
    pub(crate) fn cut(
        &self,
        instance: usize,
        plane: &CutPlane,
        output: CutOutput<'_>,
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
        let materialize = |part, id| CutPart::new(part, (from_cut, has_frame), volume, id);
        let placement = match output {
            CutOutput::Separate(placement) => placement,
            CutOutput::Dowels(dowels) => {
                if parts.iter().any(|part| part.triangles.is_empty()) {
                    return Err(SliceError::InvalidInput(
                        "a dowel cut must split the solid into two nonempty halves".into(),
                    ));
                }
                let [upper, lower] = parts;
                return self.cut_dowels(
                    selected,
                    [
                        materialize(upper, volume_id),
                        materialize(lower, volume_id + 1 + dowels.len() as u32),
                    ],
                    (dowels, from_cut),
                    (object_id, label),
                );
            }
            CutOutput::OneSided(cut) => {
                if parts.iter().any(|part| part.triangles.is_empty()) {
                    return Err(SliceError::InvalidInput(format!(
                        "a {} cut must split the solid into two nonempty halves",
                        cut.name()
                    )));
                }
                let connectors = cut.connectors();
                let [upper, lower] = parts;
                return Ok(self.cut_one_sided(
                    selected,
                    [
                        materialize(upper, volume_id),
                        materialize(lower, volume_id + 1 + connectors.len() as u32),
                    ],
                    (connectors, from_cut),
                    (object_id, label),
                ));
            }
            CutOutput::Parts => {
                if parts.iter().any(|part| part.triangles.is_empty()) {
                    return Err(SliceError::InvalidInput(
                        "a cut to parts must split the solid into two nonempty halves".into(),
                    ));
                }
                let [upper, lower] = parts;
                let mut upper = materialize(upper, volume_id);
                let mut lower = materialize(lower, volume_id + 1);
                upper.volume.name.push_str("_A");
                lower.volume.name.push_str("_B");
                let rotation = Transform3d::IDENTITY;
                let min_z = upper
                    .placed_min_z(rotation)
                    .min(lower.placed_min_z(rotation));
                return Ok(vec![self.cut_object(
                    selected,
                    vec![upper.volume, lower.volume],
                    (object_id, label),
                    (rotation, min_z),
                )]);
            }
        };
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
            .map(|(index, (part, rotation))| {
                let index = index as u32;
                let part = materialize(part, volume_id + index);
                let min_z = if !has_frame && rotation == Transform3d::IDENTITY {
                    part.uncentered_min_z
                } else {
                    part.placed_min_z(rotation)
                };
                self.cut_object(
                    selected,
                    vec![part.volume],
                    (object_id + index, label + index),
                    (rotation, min_z),
                )
            })
            .collect::<Vec<_>>();
        if halves.is_empty() {
            return Err(SliceError::InvalidInput(
                "the cut would keep no result".into(),
            ));
        }
        Ok(halves)
    }

    fn cut_object(
        &self,
        selected: &ProjectInstance,
        volumes: Vec<ProjectVolume>,
        (object_id, label): (u32, u32),
        (rotation, min_z): (Transform3d, f64),
    ) -> Self {
        let offset = selected
            .transform
            .transform_point(Point3d::new(0.0, 0.0, 0.0));
        let transform = rotation.pretranslated(Point3d::new(offset.x, offset.y, -min_z));
        let instance =
            ProjectInstance::new([object_id, 0, label], selected.printable, true, transform);
        Self {
            id: object_id,
            backup_id: None,
            cut_identity: None,
            volumes,
            import_instances: vec![instance.clone()],
            instances: vec![instance],
            ..self.clone()
        }
    }
}

struct CutPart {
    volume: ProjectVolume,
    uncentered_min_z: f64,
}

impl CutPart {
    fn new(
        mut part: CutMesh,
        (from_cut, has_frame): (Transform3d, bool),
        source: &ProjectVolume,
        volume_id: u32,
    ) -> Self {
        // `add_cut_volume` transforms the mesh back before `add_volume` centers it.
        for point in &mut part.vertices {
            let [x, y, z] = point.map(f64::from);
            *point = cut_vertex(from_cut, Point3d::new(x, y, z), has_frame);
        }
        Self::centered(
            part,
            volume_id,
            &source.source_model_path,
            (
                source.name.clone(),
                source.volume_type,
                source.region_overrides.clone(),
            ),
        )
    }

    fn centered(
        part: CutMesh,
        volume_id: u32,
        source_path: &str,
        (name, kind, overrides): (String, ProjectVolumeType, crate::RegionOptionOverrides),
    ) -> Self {
        let (mesh, center, min_z) = centered_mesh(part);
        let volume_transform = Transform3d::IDENTITY.pretranslated(center);
        let volume = ProjectVolume::new(
            source_path.to_owned(),
            volume_id,
            mesh,
            volume_transform,
            (name, kind, overrides, Transform3d::IDENTITY),
        );
        Self {
            volume,
            uncentered_min_z: min_z,
        }
    }

    fn placed_min_z(&self, rotation: Transform3d) -> f64 {
        // `ensure_on_bed` measures the mesh after resetting the instance rotation.
        let placed_volume = rotation.then(self.volume.transform);
        self.volume
            .mesh
            .vertices()
            .iter()
            .fold(f64::INFINITY, |min_z, &point| {
                min_z.min(placed_volume.transform_point(point).z)
            })
    }
}

fn centered_mesh(
    CutMesh {
        vertices,
        triangles,
    }: CutMesh,
) -> (ProjectMesh, Point3d, f64) {
    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    for point in &vertices {
        for axis in 0..3 {
            min[axis] = min[axis].min(point[axis]);
            max[axis] = max[axis].max(point[axis]);
        }
    }
    let center = std::array::from_fn(|axis| (f64::from(min[axis]) + f64::from(max[axis])) * 0.5);
    let [cx, cy, cz] = center.map(|coordinate| coordinate as f32);
    let vertices = vertices
        .into_iter()
        .map(|[x, y, z]| Point3d::new(f64::from(x - cx), f64::from(y - cy), f64::from(z - cz)))
        .collect();
    (
        ProjectMesh::new(vertices, triangles, Vec::new()),
        Point3d::new(center[0], center[1], center[2]),
        f64::from(min[2]),
    )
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
