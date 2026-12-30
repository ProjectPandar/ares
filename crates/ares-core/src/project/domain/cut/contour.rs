//! `GLGizmoCut3D::PartSelection` data and `Cut::perform_by_contour` (`CutUtils.cpp:450-545`).
use super::super::{
    Point3d, ProjectInstance, ProjectObject, ProjectVolume, ProjectVolumeType, Transform3d,
};
use super::dowel::DowelProfile;
use super::part::{center_vertices, centered_mesh, placed_min_z};
use crate::geometry::cut_mesh::CutMesh;
use crate::project::domain::split::split_islands;
use crate::{CutPlacement, CutPlacementChoice, SliceError, plater::CutPlane};

#[derive(Clone, Copy, Debug)]
pub struct CutPartSelection {
    pub selected: bool,
    pub is_modifier: bool,
}

#[derive(Clone, Debug)]
pub struct PartSelection {
    pub(crate) object: ProjectObject,
    pub(crate) parts: Vec<CutPartSelection>,
    instance_transform: Transform3d,
}

impl PartSelection {
    pub fn parts(&self) -> &[CutPartSelection] {
        &self.parts
    }
    pub fn set_selected(&mut self, index: usize, selected: bool) -> Result<(), SliceError> {
        let part = self
            .parts
            .get_mut(index)
            .ok_or_else(|| SliceError::InvalidInput(format!("there is no cut part {index}")))?;
        part.selected = selected;
        Ok(())
    }
    pub fn toggle_selection(&mut self, index: usize) -> Result<(), SliceError> {
        let part = self
            .parts
            .get_mut(index)
            .ok_or_else(|| SliceError::InvalidInput(format!("there is no cut part {index}")))?;
        part.selected = !part.selected;
        Ok(())
    }
    pub fn turn_over_selection(&mut self) {
        for part in &mut self.parts {
            part.selected = !part.selected;
        }
    }
    pub fn is_one_object(&self) -> bool {
        self.parts.len() < 2
            || self
                .parts
                .iter()
                .all(|part| part.is_modifier || part.selected == self.parts[0].selected)
    }
    pub fn get_cut_parts(&self) -> Vec<CutPartSelection> {
        self.parts.clone()
    }

    pub(crate) fn toggle_ray(&mut self, origin: [f64; 3], direction: [f64; 3]) -> bool {
        let mut nearest: Option<(usize, f64)> = None;
        for (index, volume) in self.object.volumes.iter().enumerate() {
            if volume.mesh.triangles().is_empty() {
                continue;
            }
            let matrix = self.instance_transform.then(volume.transform);
            for triangle in volume.mesh.triangles() {
                let points = triangle.map(|vertex| {
                    let point = matrix.transform_point(volume.mesh.vertices()[vertex as usize]);
                    [point.x, point.y, point.z]
                });
                if let Some(t) = crate::geometry::ray_triangle::intersect_triangle(
                    origin, direction, points, 1e-12,
                ) {
                    if t > 0.0 && nearest.is_none_or(|(_, best)| t < best) {
                        nearest = Some((index, t));
                    }
                }
            }
        }
        if let Some((index, _)) = nearest {
            self.parts[index].selected = !self.parts[index].selected;
            true
        } else {
            false
        }
    }
}

impl ProjectObject {
    pub(crate) fn part_selection(
        &self,
        instance: usize,
        plane: &CutPlane,
    ) -> Result<PartSelection, SliceError> {
        let cut = self.cut(
            instance,
            plane,
            crate::plater::CutOutput::Selection,
            ((0, 0, 0), false),
        )?;
        let mut object = cut
            .into_iter()
            .next()
            .ok_or_else(|| SliceError::InvalidInput("the cut produced no object".into()))?;
        *object.cut_connectors_mut() = self.cut_connectors().to_vec();
        let mut volumes = Vec::new();
        for volume in &object.volumes {
            if volume.mesh.triangles().is_empty() {
                volumes.push(volume.clone());
                continue;
            }
            let islands = split_islands(&volume.mesh)?;
            if islands.len() <= 1 {
                volumes.push(volume.clone());
                continue;
            }
            let origin = volume
                .transform
                .transform_point(Point3d::new(0.0, 0.0, 0.0));
            for (index, (mesh, center)) in islands.into_iter().enumerate() {
                let shift = Point3d::new(
                    origin.x + center.x,
                    origin.y + center.y,
                    origin.z + center.z,
                );
                let transform = volume.transform.without_translation().pretranslated(shift);
                let mut part = ProjectVolume::new(
                    volume.source_model_path.clone(),
                    0,
                    mesh,
                    transform,
                    (
                        format!("{}_{}", volume.name, index + 1),
                        volume.volume_type,
                        volume.region_overrides.clone(),
                        Transform3d::IDENTITY,
                    ),
                );
                part.precise_seam = volume.precise_seam;
                part.cut_connector = volume.cut_connector;
                volumes.push(part);
            }
        }
        object.volumes = volumes;
        let selected = self
            .instances
            .get(instance)
            .ok_or_else(|| SliceError::InvalidInput(format!("no instance {instance}")))?;
        let normal = plane.normal();
        let center = plane.center();
        let parts = object
            .volumes
            .iter()
            .map(|volume| {
                let mut chosen = true;
                let matrix = selected.transform().then(volume.transform);
                for vertex in volume.mesh.vertices() {
                    let point = matrix.transform_point(*vertex);
                    let distance = (point.x - center.x) * normal.x
                        + (point.y - center.y) * normal.y
                        + (point.z - center.z) * normal.z;
                    if distance.abs() > 1e-4 {
                        chosen = distance > 0.0;
                        break;
                    }
                }
                CutPartSelection {
                    selected: chosen,
                    is_modifier: volume.volume_type != ProjectVolumeType::ModelPart,
                }
            })
            .collect();
        Ok(PartSelection {
            object,
            parts,
            instance_transform: selected.transform(),
        })
    }

    pub(crate) fn perform_by_contour(
        &self,
        source: &ProjectObject,
        instance: usize,
        plane: &CutPlane,
        parts: &[CutPartSelection],
        placement: CutPlacement,
        keep: [bool; 2],
        keep_paint: bool,
        connectors: &[crate::CutOrientedConnector],
        object_id: u32,
        label: u32,
    ) -> Result<Vec<Self>, SliceError> {
        let saved = if keep_paint {
            source.saved_paintings(instance)?
        } else {
            Vec::new()
        };
        if parts.len() != self.volumes.len() {
            return Err(SliceError::InvalidInput(
                "the cut parts do not match the object volumes".into(),
            ));
        }
        let selected = source
            .instances
            .get(instance)
            .ok_or_else(|| SliceError::InvalidInput(format!("no instance {instance}")))?;
        let instance_matrix = selected.transform();
        let mut upper = Vec::new();
        let mut lower = Vec::new();
        let mut modifiers = Vec::new();
        for (index, part) in parts.iter().enumerate() {
            let volume = &self.volumes[index];
            if part.is_modifier {
                modifiers.push((volume, index));
            } else if part.selected {
                upper.push(volume.clone());
            } else {
                lower.push(volume.clone());
            }
        }
        let bounds = |volumes: &[ProjectVolume]| -> Option<([f64; 3], [f64; 3])> {
            let mut min = [f64::INFINITY; 3];
            let mut max = [f64::NEG_INFINITY; 3];
            for volume in volumes {
                let matrix = instance_matrix.then(volume.transform);
                for vertex in volume.mesh.vertices() {
                    let point = matrix.transform_point(*vertex);
                    for (axis, value) in [point.x, point.y, point.z].into_iter().enumerate() {
                        min[axis] = min[axis].min(value);
                        max[axis] = max[axis].max(value);
                    }
                }
            }
            min[0].is_finite().then_some((min, max))
        };
        let upper_bounds = bounds(&upper);
        let lower_bounds = bounds(&lower);
        let intersects = |bounds: Option<([f64; 3], [f64; 3])>, volume: &ProjectVolume| {
            let Some((min, max)) = bounds else {
                return false;
            };
            let matrix = instance_matrix.then(volume.transform);
            let mut vmin = [f64::INFINITY; 3];
            let mut vmax = [f64::NEG_INFINITY; 3];
            for vertex in volume.mesh.vertices() {
                let point = matrix.transform_point(*vertex);
                for (axis, value) in [point.x, point.y, point.z].into_iter().enumerate() {
                    vmin[axis] = vmin[axis].min(value);
                    vmax[axis] = vmax[axis].max(value);
                }
            }
            (0..3).all(|axis| max[axis] > vmin[axis] && min[axis] < vmax[axis])
        };
        for (volume, index) in modifiers {
            let _ = index;
            if intersects(upper_bounds, volume) {
                upper.push(volume.clone());
            }
            if intersects(lower_bounds, volume) {
                lower.push(volume.clone());
            }
        }
        let offset = instance_matrix.transform_point(Point3d::new(0.0, 0.0, 0.0));
        let (from_cut, to_cut) = plane.in_instance_frame(offset);
        let mut pins = Vec::new();
        let mut dowel_count = 0u32;
        for (index, connector) in connectors.iter().enumerate() {
            let ordinal = index as u32 + 1;
            let name = format!("Connector-{ordinal}");
            let ids = [1 + index as u32, 1 + connectors.len() as u32 + index as u32];
            let dowel_profile = match connector {
                crate::CutOrientedConnector::RoundDowel(_) => DowelProfile::Round,
                crate::CutOrientedConnector::HexagonalDowel(_) => DowelProfile::Hexagon,
                crate::CutOrientedConnector::TriangularDowel(_) => DowelProfile::Triangle,
                _ => DowelProfile::Square,
            };
            let tools = match connector {
                crate::CutOrientedConnector::Plug(plug) => {
                    self.oriented_plug_volumes(*plug, (offset, from_cut, &name, ids))
                }
                crate::CutOrientedConnector::Snap(snap) => {
                    self.oriented_snap_volumes(*snap, (offset, from_cut, &name, ids))
                }
                crate::CutOrientedConnector::Dowel(dowel)
                | crate::CutOrientedConnector::RoundDowel(dowel)
                | crate::CutOrientedConnector::HexagonalDowel(dowel)
                | crate::CutOrientedConnector::TriangularDowel(dowel) => {
                    let pin_id = 1 + 2 * connectors.len() as u32 + dowel_count;
                    let center = Point3d::new(
                        dowel.center[0] - offset.x,
                        dowel.center[1] - offset.y,
                        dowel.center[2] - offset.z,
                    );
                    let (tools, pin) = self.dowel_volumes(
                        (*dowel, dowel_profile),
                        (center, from_cut, Some(to_cut)),
                        &name,
                        [ids[0], ids[1], pin_id],
                    )?;
                    pins.push(self.cut_dowel_pin(
                        selected,
                        pin,
                        (object_id + 2 + dowel_count, label + 2 + dowel_count),
                        dowel.depth_per_side,
                    ));
                    dowel_count += 1;
                    tools
                }
            };
            upper.push(tools[0].clone());
            lower.push(tools[1].clone());
        }
        let merge_solids = |volumes: Vec<ProjectVolume>| -> Vec<ProjectVolume> {
            let has_solid = volumes.iter().any(|volume| {
                volume.volume_type == ProjectVolumeType::ModelPart && volume.cut_connector.is_none()
            });
            if !has_solid {
                return volumes;
            }
            let mut mesh = CutMesh::default();
            let mut others = Vec::new();
            let mut source_path = String::new();
            for volume in volumes {
                if volume.volume_type == ProjectVolumeType::ModelPart
                    && volume.cut_connector.is_none()
                {
                    if source_path.is_empty() {
                        source_path = volume.source_model_path.clone();
                    }
                    let base = mesh.vertices.len() as u32;
                    for vertex in volume.mesh.vertices() {
                        let point = volume.transform.transform_point(*vertex);
                        mesh.vertices
                            .push([point.x as f32, point.y as f32, point.z as f32]);
                    }
                    for [a, b, c] in volume.mesh.triangles() {
                        mesh.triangles.push([a + base, b + base, c + base]);
                    }
                } else {
                    others.push(volume);
                }
            }
            let (centered, center, _) = centered_mesh(mesh);
            let mut merged = ProjectVolume::new(
                source_path,
                0,
                centered,
                Transform3d::IDENTITY.pretranslated(center),
                (
                    String::new(),
                    ProjectVolumeType::ModelPart,
                    Default::default(),
                    Transform3d::IDENTITY,
                ),
            );
            let _ = center_vertices;
            merged.name = String::new();
            let mut out = others;
            out.push(merged);
            let rank = |kind: ProjectVolumeType| match kind {
                ProjectVolumeType::ModelPart => 0,
                ProjectVolumeType::NegativeVolume => 1,
                ProjectVolumeType::ParameterModifier => 2,
                ProjectVolumeType::SupportBlocker => 3,
                ProjectVolumeType::SupportEnforcer => 4,
            };
            out.sort_by_key(|volume| rank(volume.volume_type));
            out
        };
        let upper = merge_solids(upper);
        let lower = merge_solids(lower);
        let mut results = Vec::new();
        for (side, (volumes, choice)) in [
            (0usize, (upper, placement.upper)),
            (1usize, (lower, placement.lower)),
        ] {
            if !keep[side] || volumes.is_empty() {
                continue;
            }
            let rotation = plane.placement(side, choice);
            let mut min_z = volumes
                .iter()
                .filter(|volume| {
                    volume.volume_type == ProjectVolumeType::ModelPart
                        && volume.cut_connector.is_none()
                })
                .map(|volume| placed_min_z(volume, rotation))
                .fold(f64::INFINITY, f64::min);
            for volume in &volumes {
                if volume.cut_connector.is_some()
                    && volume.volume_type == ProjectVolumeType::ModelPart
                {
                    min_z = min_z.min(placed_min_z(volume, rotation));
                }
            }
            let min_z = if min_z.is_finite() { min_z } else { 0.0 };
            let index = results.len() as u32;
            results.push(self.cut_object(
                selected,
                volumes,
                (object_id + index, label + index),
                (rotation, min_z),
            ));
        }
        if results.is_empty() {
            return Err(SliceError::InvalidInput(
                "the cut would keep no result".into(),
            ));
        }
        if results.len() == 2 {
            results[0].name = format!("{}_A", source.name());
            results[1].name = format!("{}_B", source.name());
        }
        for result in &mut results {
            for volume in &mut result.volumes {
                if volume.volume_type == ProjectVolumeType::ModelPart
                    && volume.cut_connector.is_none()
                {
                    volume.name = result.name.clone();
                }
            }
        }
        results.extend(pins);
        Self::restore_paintings(&mut results, &saved)?;
        Ok(results)
    }
}
