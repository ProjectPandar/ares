//! Object menu Transform ▸ Convert units (`ModelObject::convert_units`, `Model.cpp:2013-2077`).

use serde::Deserialize;

use crate::SliceError;

use super::{Project, ProjectObject, ProjectVolume};
use crate::{Point3d, Transform3d};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ConversionType {
    ToInches,
    FromInches,
    ToMeters,
    FromMeters,
}

impl ConversionType {
    fn factor(self) -> f32 {
        match self {
            Self::FromInches => 25.4,
            Self::ToInches => 0.039_370_08,
            Self::FromMeters => 1000.0,
            Self::ToMeters => 0.001,
        }
    }

    fn apply_provenance(self, volume: &mut ProjectVolume) {
        match self {
            Self::FromInches => volume.source_provenance.converted_from_inches = true,
            Self::ToInches => volume.source_provenance.converted_from_inches = false,
            Self::FromMeters => volume.source_provenance.converted_from_meters = true,
            Self::ToMeters => volume.source_provenance.converted_from_meters = false,
        }
    }
}

impl Project {
    /// `ModelObject::convert_units` for every selected object followed by the
    /// remove-and-append order of `Plater::convert_unit` (`Plater.cpp:19499-19529`).
    /// Returns the new object positions of the converted objects, in their original order.
    pub(crate) fn convert_units(
        &mut self,
        objects: &[usize],
        volumes: &[usize],
        conversion: ConversionType,
    ) -> Result<Vec<usize>, SliceError> {
        let mut selected = objects.to_vec();
        selected.sort_unstable();
        selected.dedup();
        if selected.is_empty() {
            return Ok(Vec::new());
        }
        for &object in &selected {
            let item = self
                .objects
                .get(object)
                .ok_or_else(|| SliceError::InvalidInput(format!("no object {object}")))?;
            if volumes.iter().any(|&volume| volume >= item.volumes.len()) {
                return Err(SliceError::InvalidInput("no model volume".to_owned()));
            }
        }
        for (position, &object_index) in selected.iter().enumerate() {
            self.convert_object_volumes(
                object_index,
                selected.len() - 1 - position,
                volumes,
                conversion,
            );
            self.objects[object_index].brim_points.clear();
        }
        let selected_objects = selected.clone();
        let old_count = self.objects.len();
        let mut kept = Vec::with_capacity(old_count);
        let mut moved = Vec::with_capacity(selected.len());
        let mut replaced_ids = Vec::with_capacity(selected.len());
        for (index, object) in std::mem::take(&mut self.objects).into_iter().enumerate() {
            if selected_objects.binary_search(&index).is_ok() {
                let (old_id, new_id, object) = self.renew_object_ids(object);
                replaced_ids.push((old_id, new_id));
                moved.push(object);
            } else {
                kept.push(object);
            }
        }
        let new_indices: Vec<usize> = (kept.len()..kept.len() + moved.len()).collect();
        kept.extend(moved);
        self.objects = kept;
        for model in &mut self.models {
            for (old_id, new_id) in &replaced_ids {
                model.object_ids.retain(|id| id != old_id);
                model.object_ids.push(*new_id);
            }
        }
        Ok(new_indices)
    }

    fn convert_object_volumes(
        &mut self,
        object_index: usize,
        reverse_position: usize,
        volumes: &[usize],
        conversion: ConversionType,
    ) {
        let factor = conversion.factor();
        let selected_volumes = |index: usize| volumes.is_empty() || volumes.contains(&index);
        for (volume_index, volume) in self.objects[object_index].volumes.iter_mut().enumerate() {
            if volume.mesh.triangles().is_empty() {
                continue;
            }
            // `Plater::convert_unit` reverses obj_idxs before ModelObject::convert_units
            // fills new_objects and reverses them back.
            volume.source_provenance.object_index = reverse_position as i32;
            volume.source_provenance.volume_index = volume_index as i32;
            let converted = selected_volumes(volume_index);
            if converted {
                conversion.apply_provenance(volume);
            }
            convert_volume_for_units(volume, factor, converted);
        }
    }

    fn renew_object_ids(&mut self, mut object: ProjectObject) -> (u32, u32, ProjectObject) {
        let old_id = object.id;
        let new_id = self.allocate_object_id();
        let first_volume = self.allocate_volume_ids(object.volumes.len());
        for (index, volume) in object.volumes.iter_mut().enumerate() {
            volume.id = first_volume.saturating_add(index as u32);
        }
        object.id = new_id;
        for instance in &mut object.instances {
            instance.object_id = new_id;
        }
        for instance in &mut object.import_instances {
            instance.object_id = new_id;
        }
        (old_id, new_id, object)
    }
}

/// `ModelObject::convert_units` (`Model.cpp:2013-2077`) builds each volume with
/// `new_object->add_volume(mesh)` (`:1389-1400`): identity transformation, mesh centered by
/// `center_geometry_after_creation` (`:2806-2822`), then `scale_geometry_after_creation`
/// and `set_offset(koef * old_offset)` for converted volumes or the old offset otherwise.
fn convert_volume_for_units(volume: &mut ProjectVolume, factor: f32, converted: bool) {
    let matrix = volume.transform.to_column_major();
    let offset = [matrix[12], matrix[13], matrix[14]];
    let scale = if converted { f64::from(factor) } else { 1.0 };
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];
    for vertex in volume.mesh.vertices() {
        let values = [vertex.x, vertex.y, vertex.z];
        for axis in 0..3 {
            min[axis] = min[axis].min(values[axis]);
            max[axis] = max[axis].max(values[axis]);
        }
    }
    let shift = [0, 1, 2].map(|axis| 0.5 * (min[axis] + max[axis]));
    let centered = shift.iter().any(|value| value.abs() > 1e-6);
    volume.detach_mesh_geometry();
    volume.mesh.clear_pre_center_hull();
    if centered {
        for vertex in volume.mesh.geometry_vertices_mut() {
            vertex.x -= shift[0];
            vertex.y -= shift[1];
            vertex.z -= shift[2];
        }
    }
    if converted {
        volume.mesh.geometry_scale(factor);
        volume.mesh.scale_stats_volume(factor);
    }
    volume.mesh.clear_own_hull();
    volume.transform = Transform3d::IDENTITY.pretranslated(Point3d::new(
        offset[0] * scale,
        offset[1] * scale,
        offset[2] * scale,
    ));
    volume.source_transform = Transform3d::IDENTITY;
    volume.cut_connector = None;
    volume.emboss_shape = None;
    volume.text_configuration = None;
    volume.source_provenance.offset = [Some(shift[0]), Some(shift[1]), Some(shift[2])];
    volume.set_local_mesh_center_shift(shift);
    volume.mesh_stat_reset = true;
    volume.reset_live_mesh_preparation();
}
