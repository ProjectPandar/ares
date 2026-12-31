//! `CutUtils.cpp` plane and groove cuts for a single solid volume and instance.

use super::{
    Point3d, Project, ProjectInstance, ProjectMesh, ProjectObject, ProjectVolume,
    ProjectVolumeType, Transform3d,
};
use crate::{
    CutConnectorEntry, SliceError,
    geometry::cut_mesh::{CutMesh, cut_mesh},
    plater::{CutConnectors, CutOutput, CutPlane},
};

mod connector;
mod contour;
mod dowel;
mod groove;
mod install;
mod multi;
mod one_sided;
mod oriented;
mod painting;
mod part;
mod snap;

pub(crate) use contour::{ContourCut, CutPartSelection, PartSelection};
use painting::{
    SavedPainting, is_paint_target, restore_volume_paintings, swap_triangle_winding, transform_its,
};
use part::{CutPart, center_vertices, centered_mesh, cut_vertex, placed_min_z};

impl ProjectObject {
    pub(super) fn saved_paintings(
        &self,
        instance: usize,
    ) -> Result<Vec<SavedPainting>, SliceError> {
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

    pub(super) fn restore_paintings(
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
                CutOutput::Separate(_) | CutOutput::Parts | CutOutput::Selection => {
                    self.cut_multi(instance, plane, output, (object_id, volume_id, label))
                }
                CutOutput::Groove(_, _) => Err(SliceError::InvalidInput(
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
        if let CutOutput::Groove(groove, placements) = output {
            let rotations = [0usize, 1usize]
                .map(|side| placements[side].map(|choice| plane.placement(side, choice)));
            return self.cut_groove(
                selected,
                volume,
                (from_cut, groove, rotations),
                (object_id, volume_id, label),
            );
        }
        let has_frame = plane.has_frame();
        let to_cut = instance_to_cut.then(instance_linear).then(volume.transform);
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
            .map(|&point| cut_vertex(to_cut, point))
            .collect();
        let parts = cut_mesh(vertices, &triangles, 0.0)?;
        let materialize = |part, id| CutPart::new(part, from_cut, volume, id);
        let placement = match output {
            CutOutput::Separate(placement) => placement,
            CutOutput::Groove(_, _) => unreachable!(),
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
            CutOutput::Parts | CutOutput::Selection => {
                if matches!(output, CutOutput::Parts)
                    && parts.iter().any(|part| part.triangles.is_empty())
                {
                    return Err(SliceError::InvalidInput(
                        "a cut to parts must split the solid into two nonempty halves".into(),
                    ));
                }
                let [upper, lower] = parts;
                let mut volumes = Vec::new();
                for (side, part, suffix, id) in [
                    (0usize, upper, "_A", volume_id),
                    (1usize, lower, "_B", volume_id + 1),
                ]
                .into_iter()
                .filter(|(_, part, _, _)| !part.triangles.is_empty())
                {
                    let mut cut = materialize(part, id);
                    cut.volume.name.push_str(suffix);
                    volumes.push((side, cut.volume));
                }
                if volumes.is_empty() {
                    return Err(SliceError::InvalidInput(
                        "the cut would keep no result".into(),
                    ));
                }
                let min_z = volumes
                    .iter()
                    .map(|(_, volume)| placed_min_z(volume, Transform3d::IDENTITY))
                    .fold(f64::INFINITY, f64::min);
                return Ok(vec![self.cut_object(
                    selected,
                    volumes.into_iter().map(|(_, volume)| volume).collect(),
                    (object_id, label),
                    (Transform3d::IDENTITY, min_z),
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

    pub(super) fn cut_object(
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

pub(crate) fn connector_unit_bounds(
    attributes: &crate::project::CutConnectorAttributes,
    space: f32,
    bulge: f32,
) -> ([f64; 3], [f64; 3]) {
    use crate::project::{CutConnectorShape, CutConnectorStyle, CutConnectorType};
    let sectors = match attributes.shape {
        CutConnectorShape::Triangle => 3,
        CutConnectorShape::Square => 4,
        CutConnectorShape::Hexagon => 6,
        CutConnectorShape::Circle => 360,
    };
    let vertices: Vec<[f32; 3]> = if attributes.kind == CutConnectorType::Snap {
        snap::snap_mesh([space, bulge]).vertices
    } else if attributes.style == CutConnectorStyle::Prism {
        connector::radial_vertices(1.0, sectors)
    } else if attributes.kind == CutConnectorType::Plug {
        connector::radial_vertices(0.5, sectors)
    } else {
        let mut ring = Vec::with_capacity(sectors as usize + 2);
        ring.push([0.0, 0.0, 1.0]);
        ring.push([0.0, 0.0, -1.0]);
        let step = std::f32::consts::TAU / sectors as f32;
        for index in 0..sectors {
            let angle = step * index as f32 + 0.25 * std::f32::consts::PI;
            ring.push([angle.cos(), angle.sin(), 0.0]);
        }
        ring
    };
    let mut minimum = [f64::INFINITY; 3];
    let mut maximum = [f64::NEG_INFINITY; 3];
    for vertex in vertices {
        for axis in 0..3 {
            let value = f64::from(vertex[axis]);
            minimum[axis] = minimum[axis].min(value);
            maximum[axis] = maximum[axis].max(value);
        }
    }
    (minimum, maximum)
}
