//! Object menu Transform ▸ Convert units (`ModelObject::convert_units`, `Model.cpp:2013-2077`).

use serde::Deserialize;

use crate::SliceError;

use super::shared_mesh::scale_volume_for_conversion;
use super::{Project, ProjectObject, ProjectVolume};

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
            if selected_volumes(volume_index) {
                scale_volume_for_conversion(volume, factor);
                conversion.apply_provenance(volume);
            }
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
