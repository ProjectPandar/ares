//! `GLGizmoCut3D::PartSelection` data and `Cut::perform_by_contour` (`CutUtils.cpp:450-545`).
use super::super::{
    Point3d, ProjectInstance, ProjectObject, ProjectVolume, ProjectVolumeType, Transform3d,
};
use super::multi::distribute_modifiers;
use super::oriented::ConnectorTools;
use super::part::{merge_solid_parts, placed_min_z};
use crate::project::domain::split::split_islands;
use crate::{CutOrientedConnector, CutPlacement, CutPlacementChoice, SliceError, plater::CutPlane};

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
        options: ContourCut<'_>,
    ) -> Result<Vec<Self>, SliceError> {
        let ContourCut {
            source,
            instance,
            plane,
            parts,
            placement,
            keep,
            keep_paint,
            connectors,
            object_id,
            label,
        } = options;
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
        for (volume, part) in self.volumes.iter().zip(parts) {
            if part.is_modifier {
                continue;
            }
            if part.selected {
                upper.push(volume.clone());
            } else {
                lower.push(volume.clone());
            }
        }
        distribute_modifiers(
            &self.volumes,
            parts,
            instance_matrix,
            &mut upper,
            &mut lower,
        );
        let offset = instance_matrix.transform_point(Point3d::new(0.0, 0.0, 0.0));
        let (from_cut, to_cut) = plane.in_instance_frame(offset);
        let ConnectorTools { tools, pins } = self.connector_tools(
            selected,
            [1, 1 + connectors.len() as u32],
            connectors,
            (offset, from_cut, to_cut),
            (object_id, label),
        )?;
        for [tool_upper, tool_lower] in tools {
            upper.push(tool_upper);
            lower.push(tool_lower);
        }
        let upper = merge_solid_parts(upper);
        let lower = merge_solid_parts(lower);
        let mut results = Vec::new();
        for (side, (volumes, choice)) in [
            (0usize, (upper, placement.upper)),
            (1usize, (lower, placement.lower)),
        ] {
            if !keep[side] || volumes.is_empty() {
                continue;
            }
            let rotation = plane.placement(side, choice);
            let min_z = volumes
                .iter()
                .filter(|volume| {
                    volume.volume_type == ProjectVolumeType::ModelPart
                        && volume.cut_connector.is_none()
                })
                .map(|volume| placed_min_z(volume, rotation))
                .fold(f64::INFINITY, f64::min);
            let mut min_z = min_z;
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

pub(crate) struct ContourCut<'a> {
    pub(crate) source: &'a ProjectObject,
    pub(crate) instance: usize,
    pub(crate) plane: &'a CutPlane,
    pub(crate) parts: &'a [CutPartSelection],
    pub(crate) placement: CutPlacement,
    pub(crate) keep: [bool; 2],
    pub(crate) keep_paint: bool,
    pub(crate) connectors: &'a [CutOrientedConnector],
    pub(crate) object_id: u32,
    pub(crate) label: u32,
}
