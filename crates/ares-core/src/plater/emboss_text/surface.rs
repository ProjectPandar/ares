//! Text volume distance from the object surface (`GLGizmoEmboss.cpp:3024-3068`).

use crate::SliceError;
use crate::emboss::SurfacePart;
use crate::project::ProjectVolumeType;

use super::super::{PlaterSession, emboss_surface};

impl PlaterSession {
    pub(super) fn surface_parts(&self, object: usize, exclude: Option<usize>) -> Vec<SurfacePart> {
        let Some(item) = self.project.objects().get(object) else {
            return Vec::new();
        };
        item.volumes()
            .iter()
            .enumerate()
            .filter(|(index, volume)| {
                volume.volume_type() == ProjectVolumeType::ModelPart && Some(*index) != exclude
            })
            .map(|(_, volume)| SurfacePart {
                vertices: volume
                    .mesh()
                    .vertices()
                    .iter()
                    .map(|point| [point.x as f32, point.y as f32, point.z as f32])
                    .collect(),
                triangles: volume.mesh().triangles().to_vec(),
                transform: volume.transform(),
            })
            .collect()
    }

    /// Moves the text along its local Z (`GLGizmoEmboss.cpp:3024-3068`): a flat text
    /// translates the volume, per-glyph text re-projects with the new `from_surface`.
    pub fn set_text_volume_from_surface(
        &mut self,
        object: usize,
        volume: usize,
        distance: Option<f32>,
    ) -> Result<(), SliceError> {
        let target = self
            .project
            .objects()
            .get(object)
            .and_then(|item| item.volumes().get(volume))
            .ok_or_else(|| {
                SliceError::InvalidInput(format!("there is no volume {volume} of object {object}"))
            })?;
        if !target.is_text() {
            return Err(SliceError::InvalidInput(
                "the selected volume is not a text volume".into(),
            ));
        }
        let per_glyph = target
            .text_configuration()
            .is_some_and(|text| text.style.prop.per_glyph);
        if per_glyph {
            let mut settings = self
                .text_volume_settings(object, volume)?
                .ok_or_else(|| SliceError::InvalidInput("Missing text configuration".into()))?;
            settings.from_surface = distance;
            self.update_text_volume(object, volume, &settings)?;
            return Ok(());
        }
        let current = emboss_surface::distance_to_surface(&self.project, object, volume);
        let delta = f64::from(distance.unwrap_or(0.0)) - f64::from(current.unwrap_or(0.0));
        emboss_surface::move_local_z(&mut self.project, object, volume, delta);
        let id = self.project.objects()[object].id();
        if !self.split_objects.contains(&id) {
            self.split_objects.push(id);
        }
        Ok(())
    }
}
