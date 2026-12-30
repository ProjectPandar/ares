//! `GLGizmoCut3D::PartSelection` data and `Cut::perform_by_contour` (`CutUtils.cpp:450-545`).
use super::super::{
    Point3d, ProjectInstance, ProjectObject, ProjectVolume, ProjectVolumeType, Transform3d,
};
use super::part::placed_min_z;
use crate::project::domain::split::split_islands;
use crate::{CutPlacement, CutPlacementChoice, SliceError, plater::CutPlane};

#[derive(Clone, Copy, Debug)]
pub struct CutPartSelection {
    pub selected: bool,
    pub is_modifier: bool,
}

#[derive(Clone)]
pub struct PartSelection {
    pub(crate) object: ProjectObject,
    pub(crate) parts: Vec<CutPartSelection>,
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
            if volume.volume_type != ProjectVolumeType::ModelPart
                || volume.mesh.triangles().is_empty()
            {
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
                if volume.volume_type == ProjectVolumeType::ModelPart {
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
                }
                CutPartSelection {
                    selected: chosen,
                    is_modifier: volume.volume_type != ProjectVolumeType::ModelPart,
                }
            })
            .collect();
        Ok(PartSelection { object, parts })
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
            (0..3).all(|axis| max[axis] >= vmin[axis] && min[axis] <= vmax[axis])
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
                .map(|volume| placed_min_z(volume, rotation))
                .fold(f64::INFINITY, f64::min);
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
                if volume.volume_type == ProjectVolumeType::ModelPart {
                    volume.name = result.name.clone();
                }
            }
        }
        Self::restore_paintings(&mut results, &saved)?;
        Ok(results)
    }
}
