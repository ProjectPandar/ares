//! `Plater::priv::replace_volume_with_stl` model replacement (`Plater.cpp:11829-11925`).

use super::model_file::object_min_z;
use super::painting::restore_painting;
use super::{Point3d, Project, ProjectVolume};
use crate::SliceError;
use std::sync::Arc;

/// `SINKING_Z_THRESHOLD` (`Model.hpp:1972`).
const SINKING_Z_THRESHOLD: f64 = -0.001_f32 as f64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReplaceVolumeOutcome {
    Replaced,
    TooManyVolumes,
}

fn scale_new_volume(volume: &mut ProjectVolume, factor: f32) {
    let mut mesh = volume.mesh().clone();
    mesh.scale_stats_volume(factor);
    Arc::make_mut(&mut mesh.geometry).scale(factor);
    mesh.scale_own_hull(factor);
    volume.replace_mesh(mesh);
    let matrix = volume.transform().to_column_major();
    let scale = f64::from(factor);
    let offset = Point3d::new(matrix[12], matrix[13], matrix[14]);
    volume.set_transform(
        volume
            .transform()
            .without_translation()
            .pretranslated(Point3d::new(
                offset.x * scale,
                offset.y * scale,
                offset.z * scale,
            )),
    );
    if factor == 25.4 {
        volume.mark_converted_from_inches();
    } else if factor == 1000.0 {
        volume.mark_converted_from_meters();
    }
}

impl Project {
    /// `replace_volume_with_stl`: swap the selected volume for the loaded model's single volume.
    pub(crate) fn replace_volume_with_model(
        &mut self,
        object: usize,
        volume_index: usize,
        loaded: &Project,
        filename: &str,
        keep_painting: bool,
    ) -> Result<ReplaceVolumeOutcome, SliceError> {
        let new_objects = loaded.objects();
        let Some(new_object) = new_objects.first() else {
            return Err(SliceError::InvalidInput(
                "the replacement model is empty".to_owned(),
            ));
        };
        if new_objects.len() > 1 || new_object.volumes().len() > 1 {
            return Ok(ReplaceVolumeOutcome::TooManyVolumes);
        }
        let Some(source) = new_object.volumes().first() else {
            return Err(SliceError::InvalidInput(
                "the replacement model is empty".to_owned(),
            ));
        };
        let item = self
            .objects
            .get(object)
            .ok_or_else(|| SliceError::InvalidInput(format!("no object {object}")))?;
        let old = item
            .volumes
            .get(volume_index)
            .ok_or_else(|| SliceError::InvalidInput("no model volume".to_owned()))?
            .clone();
        let sinking = object_min_z(item) < SINKING_Z_THRESHOLD;
        let old_offset = old.local_mesh_center_shift();
        let new_offset = source.local_mesh_center_shift();
        let mut new_volume = source.clone();
        new_volume.set_volume_type_for_replace(old.volume_type());
        new_volume.set_precise_seam(old.precise_seam());
        new_volume.copy_config_from(&old);
        let delta = Point3d::new(
            new_offset[0] - old_offset[0],
            new_offset[1] - old_offset[1],
            new_offset[2] - old_offset[2],
        );
        let translation = old.transform().without_translation().transform_point(delta);
        new_volume.set_transform(old.transform().pretranslated(translation));
        if old.converted_from() == Some(crate::StlUnit::Inches) {
            scale_new_volume(&mut new_volume, 25.4);
        } else if old.converted_from() == Some(crate::StlUnit::Meters) {
            scale_new_volume(&mut new_volume, 1000.0);
        }
        new_volume.set_source_provenance(filename, new_offset, (0, 0));
        new_volume.clear_emboss_data();
        let new_triangles = new_volume.mesh().triangles().len();
        if keep_painting {
            let saved = old.save_painting();
            let target_shift = new_volume.mesh_init_shift();
            let mut saved = saved;
            if let Some(painting) = &mut saved {
                painting.translate(target_shift);
            }
            restore_painting(&mut new_volume.mesh, saved.as_ref(), target_shift, None)?;
        } else {
            new_volume.copy_painting_by_triangle(&old, new_triangles);
        }
        new_volume.reset_live_mesh_preparation();
        self.objects[object].volumes[volume_index] = new_volume;
        if self.objects[object].volumes.len() > 1 {
            self.objects[object]
                .volumes
                .sort_by_key(super::assemble::merge::volume_sort_key);
        }
        if !sinking {
            self.objects[object].ensure_on_bed();
        }
        if self.objects[object].volumes.len() == 1 {
            self.objects[object].name = self.objects[object].volumes[0].name.clone();
        }
        Ok(ReplaceVolumeOutcome::Replaced)
    }
}
