//! Font face metadata, missing glyphs and text volume operation changes.

use crate::SliceError;
use crate::project::ProjectVolumeType;

use super::model::emboss_error;
use crate::plater::PlaterSession;

/// `FontProp` metadata the original stores with the font descriptor.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TextFontMetadata {
    pub face_name: String,
    pub family: Option<String>,
    pub style: Option<String>,
    pub weight: Option<String>,
    pub bold: bool,
    pub italic: bool,
    pub collection_count: u32,
}

impl PlaterSession {
    /// Font name-table metadata for the selected face of a loaded font file.
    pub fn text_font_metadata(
        &self,
        path: &str,
        collection: u32,
    ) -> Result<TextFontMetadata, SliceError> {
        let font = self
            .text_fonts
            .get(path)
            .ok_or_else(|| SliceError::InvalidInput(format!("UnknownFont: {path}")))?;
        let face = font.face_metadata(collection).map_err(emboss_error)?;
        Ok(TextFontMetadata {
            face_name: face.face_name,
            family: face.family,
            style: face.style,
            weight: face.weight,
            bold: face.bold,
            italic: face.italic,
            collection_count: font.collection_count() as u32,
        })
    }

    /// Characters of `text` without a glyph in the loaded face.
    pub fn text_font_missing_glyphs(
        &self,
        path: &str,
        collection: u32,
        text: &str,
    ) -> Result<String, SliceError> {
        let font = self
            .text_fonts
            .get(path)
            .ok_or_else(|| SliceError::InvalidInput(format!("UnknownFont: {path}")))?;
        font.missing_glyphs(collection, text).map_err(emboss_error)
    }

    /// Changes an existing text volume's operation (`draw_model_type`) and returns its new
    /// sorted index. A switch from or into a part re-embosses with the new direction.
    pub fn set_text_volume_type(
        &mut self,
        object: usize,
        volume: usize,
        new_type: ProjectVolumeType,
    ) -> Result<usize, SliceError> {
        let settings = self.text_volume_settings(object, volume)?.ok_or_else(|| {
            SliceError::InvalidInput("the selected volume is not a text volume".into())
        })?;
        let old_type = self
            .project
            .objects()
            .get(object)
            .and_then(|item| item.volumes().get(volume))
            .ok_or_else(|| {
                SliceError::InvalidInput(format!("there is no volume {volume} of object {object}"))
            })?
            .volume_type();
        let index = self
            .project
            .set_text_volume_type(object, volume, new_type)?;
        if old_type == new_type {
            return Ok(index);
        }
        if (old_type == ProjectVolumeType::ModelPart) != (new_type == ProjectVolumeType::ModelPart)
        {
            self.update_text_volume(object, index, &settings)?;
        } else {
            let id = self.project.objects()[object].id();
            if !self.split_objects.contains(&id) {
                self.split_objects.push(id);
            }
            let instances = self.project.objects()[object].instances().len();
            for instance in 0..instances {
                self.notify_instance_update((object, instance), false)?;
            }
            self.project
                .ensure_objects_on_bed_allow_negative_z(&[object]);
        }
        Ok(index)
    }
}
