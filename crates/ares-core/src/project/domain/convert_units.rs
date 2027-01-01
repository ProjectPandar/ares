//! Object menu Transform ▸ Convert units (`ModelObject::convert_units`, `Model.cpp:2013-2077`).

use crate::SliceError;

use super::shared_mesh::scale_volume_for_conversion;
use super::{Project, ProjectVolume};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConversionType {
    ToInches,
    FromInches,
    ToMeters,
    FromMeters,
}

impl ConversionType {
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "toInches" | "CONV_TO_INCH" => Some(Self::ToInches),
            "fromInches" | "CONV_FROM_INCH" => Some(Self::FromInches),
            "toMeters" | "CONV_TO_METER" => Some(Self::ToMeters),
            "fromMeters" | "CONV_FROM_METER" => Some(Self::FromMeters),
            _ => None,
        }
    }

    fn factor(self) -> f32 {
        match self {
            Self::FromInches => 25.4,
            Self::ToInches => 0.039_370_078_7,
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
    pub(crate) fn convert_units(
        &mut self,
        objects: &[usize],
        volumes: &[usize],
        conversion: ConversionType,
    ) -> Result<bool, SliceError> {
        let mut selected = objects.to_vec();
        selected.sort_unstable();
        selected.dedup();
        if selected.is_empty() {
            return Ok(false);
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
        let factor = conversion.factor();
        let mut changed = false;
        for (position, &object_index) in selected.iter().enumerate() {
            let volume_count = self.objects[object_index].volumes.len();
            let candidates: Vec<usize> = if volumes.is_empty() {
                (0..volume_count).collect()
            } else {
                volumes.to_vec()
            };
            let selected_volumes: Vec<usize> = candidates
                .into_iter()
                .filter(|&index| {
                    !self.objects[object_index].volumes[index]
                        .mesh
                        .triangles()
                        .is_empty()
                })
                .collect();
            for &volume_index in &selected_volumes {
                let volume = &mut self.objects[object_index].volumes[volume_index];
                scale_volume_for_conversion(volume, factor);
                conversion.apply_provenance(volume);
                // `Plater::convert_unit` reverses obj_idxs before ModelObject::convert_units
                // fills new_objects and reverses them back.
                volume.source_provenance.object_index = (selected.len() - 1 - position) as i32;
                volume.source_provenance.volume_index = volume_index as i32;
                changed = true;
            }
            if !selected_volumes.is_empty() {
                self.objects[object_index].brim_points.clear();
            }
        }
        Ok(changed)
    }
}
