//! `CutUtils.cpp` plane and groove cuts for a single solid volume and instance.

use super::{
    Point3d, Project, ProjectInstance, ProjectMesh, ProjectObject, ProjectVolume,
    ProjectVolumeType, Transform3d,
};
use crate::{
    CutConnectorEntry, SliceError,
    geometry::cut_mesh::{CutMesh, cut_mesh},
    plater::{CutConnectors, CutOutput, CutPlane},
    project::facets_annotation::{FacetsAnnotation, remap_painting_onto},
};

mod connector;
mod dowel;
mod groove;
mod install;
mod multi;
mod one_sided;
mod oriented;
mod snap;

#[derive(Clone)]
struct SavedPainting {
    supported: FacetsAnnotation,
    seam: FacetsAnnotation,
    mmu: FacetsAnnotation,
    fuzzy: FacetsAnnotation,
    vertices: Vec<[f32; 3]>,
    triangles: Vec<[u32; 3]>,
}

fn transform_its(vertices: &[Point3d], transform: Transform3d) -> Vec<[f32; 3]> {
    vertices
        .iter()
        .map(|vertex| {
            let point = Point3d::new(
                f64::from(vertex.x as f32),
                f64::from(vertex.y as f32),
                f64::from(vertex.z as f32),
            );
            let point = transform.transform_point(point);
            [point.x as f32, point.y as f32, point.z as f32]
        })
        .collect()
}

fn swap_triangle_winding(triangles: &mut [[u32; 3]]) {
    for triangle in triangles {
        triangle.swap(1, 2);
    }
}

fn is_paint_target(volume: &ProjectVolume) -> bool {
    volume.volume_type == ProjectVolumeType::ModelPart && volume.cut_connector.is_none()
}

fn remap_saved_painting(
    source: &FacetsAnnotation,
    target: &mut FacetsAnnotation,
    painting: &SavedPainting,
    target_vertices: &[[f32; 3]],
    target_triangles: &[[u32; 3]],
) -> Result<(), SliceError> {
    if source.codes.is_empty() {
        return Ok(());
    }
    let result = remap_painting_onto(
        (source, &painting.vertices, &painting.triangles),
        (target_vertices, target_triangles),
        Some(target),
    )?;
    if !result.codes.is_empty() {
        target.set(result);
    }
    Ok(())
}

fn restore_volume_paintings(
    volume: &mut ProjectVolume,
    saved: &[SavedPainting],
) -> Result<(), SliceError> {
    let target_transform = Transform3d::IDENTITY.pretranslated(volume.mesh_init_shift());
    let target_vertices = transform_its(volume.mesh.vertices(), target_transform);
    let target_triangles = volume.mesh.triangles().to_vec();
    for painting in saved {
        remap_saved_painting(
            &painting.supported,
            &mut volume.mesh.supported_facets,
            painting,
            &target_vertices,
            &target_triangles,
        )?;
        remap_saved_painting(
            &painting.seam,
            &mut volume.mesh.seam_facets,
            painting,
            &target_vertices,
            &target_triangles,
        )?;
        remap_saved_painting(
            &painting.mmu,
            &mut volume.mesh.mmu_segmentation_facets,
            painting,
            &target_vertices,
            &target_triangles,
        )?;
        remap_saved_painting(
            &painting.fuzzy,
            &mut volume.mesh.fuzzy_skin_facets,
            painting,
            &target_vertices,
            &target_triangles,
        )?;
    }
    Ok(())
}

impl ProjectObject {
    fn saved_paintings(&self, instance: usize) -> Result<Vec<SavedPainting>, SliceError> {
        let Some(selected) = self.instances.get(instance) else {
            return Err(SliceError::InvalidInput(format!(
                "no instance {instance} of object {}",
                self.id
            )));
        };
        let instance_linear = selected.transform().without_translation();
        let mut saved = Vec::new();
        for volume in &self.volumes {
            if volume.volume_type != ProjectVolumeType::ModelPart
                || volume.mesh.triangles().is_empty()
                || !volume.mesh.has_painted_facets()
            {
                continue;
            }
            let transform = instance_linear.then(volume.transform);
            let vertices = transform_its(volume.mesh.vertices(), transform);
            let mut triangles = volume.mesh.triangles().to_vec();
            if transform.linear_determinant() < 0.0 {
                swap_triangle_winding(&mut triangles);
            }
            saved.push(SavedPainting {
                supported: volume.mesh.supported_facets.clone(),
                seam: volume.mesh.seam_facets.clone(),
                mmu: volume.mesh.mmu_segmentation_facets.clone(),
                fuzzy: volume.mesh.fuzzy_skin_facets.clone(),
                vertices,
                triangles,
            });
        }
        Ok(saved)
    }

    fn restore_paintings(
        replacements: &mut [Self],
        saved: &[SavedPainting],
    ) -> Result<(), SliceError> {
        if saved.is_empty() {
            return Ok(());
        }
        for object in replacements {
            for volume in object
                .volumes
                .iter_mut()
                .filter(|volume| is_paint_target(volume))
            {
                restore_volume_paintings(volume, saved)?;
            }
        }
        Ok(())
    }

    pub(crate) fn cut(
        &self,
        instance: usize,
        plane: &CutPlane,
        output: CutOutput<'_>,
        (ids, keep_paint): ((u32, u32, u32), bool),
    ) -> Result<Vec<Self>, SliceError> {
        let saved = if keep_paint {
            self.saved_paintings(instance)?
        } else {
            Vec::new()
        };
        let mut replacements = self.cut_inner(instance, plane, output, ids)?;
        Self::restore_paintings(&mut replacements, &saved)?;
        Ok(replacements)
    }

    fn cut_inner(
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
        let single_solid = self.volumes.len() == 1
            && self.volumes[0].volume_type == ProjectVolumeType::ModelPart
            && !self.volumes[0].mesh.triangles().is_empty();
        if !single_solid || self.instances.len() != 1 {
            return match output {
                CutOutput::Separate(_) | CutOutput::Parts => {
                    self.cut_multi(instance, plane, output, (object_id, volume_id, label))
                }
                CutOutput::Groove(_) => Err(SliceError::InvalidInput(
                    "Dovetail groove requires one solid volume and one instance".into(),
                )),
                CutOutput::Connectors(_) => Err(SliceError::InvalidInput(
                    "connector cuts require one solid volume and one instance".into(),
                )),
            };
        }
        let [volume] = self.volumes.as_slice() else {
            unreachable!();
        };

        let instance_matrix = selected.transform();
        let offset = instance_matrix.transform_point(Point3d::new(0.0, 0.0, 0.0));
        let (from_cut, instance_to_cut) = plane.in_instance_frame(offset);
        let instance_linear = instance_matrix.without_translation();
        if let CutOutput::Groove(groove) = output {
            return self.cut_groove(
                selected,
                volume,
                (from_cut, groove),
                (object_id, volume_id, label),
            );
        }
        let has_frame = plane.has_frame();
        let to_cut = if has_frame {
            instance_to_cut.then(instance_linear).then(volume.transform)
        } else {
            instance_to_cut.then(instance_linear.then(volume.transform))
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
            CutOutput::Groove(_) => unreachable!(),
            CutOutput::Connectors(connectors) => {
                let (count, name) = match connectors {
                    CutConnectors::Horizontal(entries, name) => (entries.len() as u32, name),
                    CutConnectors::Oriented(entries)
                    | CutConnectors::OrientedPlaced(entries, _) => {
                        (entries.len() as u32, "connector")
                    }
                };
                if parts.iter().any(|part| part.triangles.is_empty()) {
                    return Err(SliceError::InvalidInput(format!(
                        "a {name} cut must split the solid into two nonempty halves"
                    )));
                }
                let [upper, lower] = parts;
                let halves = [
                    materialize(upper, volume_id),
                    materialize(lower, volume_id + 1 + count),
                ];
                let ids = (object_id, label);
                return match connectors {
                    CutConnectors::Horizontal(entries, _) => self.cut_with_connector_entries(
                        selected,
                        halves,
                        (entries, offset, from_cut),
                        ids,
                    ),
                    CutConnectors::Oriented(entries) => self.cut_oriented_connectors(
                        selected,
                        halves,
                        (entries, plane, offset, from_cut, instance_to_cut),
                        (ids, crate::CutPlacement::default()),
                    ),
                    CutConnectors::OrientedPlaced(entries, placement) => self
                        .cut_oriented_connectors(
                            selected,
                            halves,
                            (entries, plane, offset, from_cut, instance_to_cut),
                            (ids, placement),
                        ),
                };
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
                let min_z = placed_min_z(&upper.volume, rotation)
                    .min(placed_min_z(&lower.volume, rotation));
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
                    placed_min_z(&part.volume, rotation)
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

    fn cut_with_connector_entries(
        &self,
        selected: &ProjectInstance,
        halves: [CutPart; 2],
        (connectors, offset, from_cut): (&[CutConnectorEntry], Point3d, Transform3d),
        (object_id, label): (u32, u32),
    ) -> Result<Vec<Self>, SliceError> {
        let solid_ids = halves.each_ref().map(|part| part.volume.id());
        let pin_start = solid_ids[1] + 1 + connectors.len() as u32;
        let mut halves = halves.map(|part| (part.uncentered_min_z, vec![part.volume]));
        let mut pins = Vec::new();
        let plane_z = from_cut.transform_point(Point3d::new(0.0, 0.0, 0.0)).z;
        for (index, &entry) in connectors.iter().enumerate() {
            let ordinal = index as u32 + 1;
            let name = format!("Connector-{ordinal}");
            let ids = solid_ids.map(|id| id + ordinal);
            let tools = match entry {
                CutConnectorEntry::Plug(plug) => {
                    self.plug_volumes(plug, (offset, plane_z), &name, ids)
                }
                CutConnectorEntry::Snap(snap) => {
                    self.snap_volumes(snap, (offset, plane_z), &name, ids)
                }
                CutConnectorEntry::Dowel(dowel) => {
                    let pin_index = pins.len() as u32;
                    let [upper, lower] = ids;
                    let [x, y] = dowel.center;
                    let center = Point3d::new(x - offset.x, y - offset.y, 0.0);
                    let profile = match dowel.shape {
                        crate::CutDowelShape::Square => dowel::DowelProfile::Square,
                        crate::CutDowelShape::Circle => dowel::DowelProfile::Round,
                        crate::CutDowelShape::Hexagon => dowel::DowelProfile::Hexagon,
                        crate::CutDowelShape::Triangle => dowel::DowelProfile::Triangle,
                    };
                    let (tools, pin) = self.dowel_volumes(
                        (dowel, profile),
                        (center, from_cut, None),
                        &name,
                        [upper, lower, pin_start + pin_index],
                    )?;
                    pins.push(self.cut_dowel_pin(
                        selected,
                        pin,
                        (object_id + 2 + pin_index, label + 2 + pin_index),
                        dowel.depth_per_side,
                    ));
                    tools
                }
            };
            for ((_, volumes), tool) in halves.iter_mut().zip(tools) {
                volumes.push(tool);
            }
        }
        let halves = halves
            .into_iter()
            .enumerate()
            .map(|(side, (min_z, volumes))| {
                let side = side as u32;
                self.cut_object(
                    selected,
                    volumes,
                    (object_id + side, label + side),
                    (Transform3d::IDENTITY, min_z),
                )
            });
        Ok(halves.chain(pins).collect())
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
            multi_groove: false,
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
        let mut volume = ProjectVolume::new(
            source_path.to_owned(),
            volume_id,
            mesh,
            volume_transform,
            (name, kind, overrides, Transform3d::IDENTITY),
        );
        volume.set_mesh_init_shift(center);
        Self {
            volume,
            uncentered_min_z: min_z,
        }
    }
}

fn placed_min_z(volume: &ProjectVolume, rotation: Transform3d) -> f64 {
    // `ensure_on_bed` measures the mesh after resetting the instance rotation.
    let placed_volume = rotation.then(volume.transform);
    volume
        .mesh
        .vertices()
        .iter()
        .fold(f64::INFINITY, |min_z, &point| {
            min_z.min(placed_volume.transform_point(point).z)
        })
}

fn centered_mesh(
    CutMesh {
        mut vertices,
        triangles,
    }: CutMesh,
) -> (ProjectMesh, Point3d, f64) {
    let (center, min_z) = center_vertices(&mut vertices);
    let vertices = vertices.into_iter().map(connector::point).collect();
    (
        ProjectMesh::new(vertices, triangles, Vec::new()),
        center,
        min_z,
    )
}

fn center_vertices(vertices: &mut [[f32; 3]]) -> (Point3d, f64) {
    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    for point in vertices.iter() {
        for axis in 0..3 {
            min[axis] = min[axis].min(point[axis]);
            max[axis] = max[axis].max(point[axis]);
        }
    }
    let center = std::array::from_fn(|axis| (f64::from(min[axis]) + f64::from(max[axis])) * 0.5);
    let [cx, cy, cz] = center.map(|coordinate| coordinate as f32);
    for [x, y, z] in vertices {
        *x -= cx;
        *y -= cy;
        *z -= cz;
    }
    (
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
