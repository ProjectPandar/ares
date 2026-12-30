//! Text emboss volumes in the plater session (`EmbossJob.cpp:294-415,1063-1200`,
//! `GLGizmoEmboss.cpp:371-405,1438-1485`). Slice B: object/part/negative/modifier,
//! edit, empty close deletion, save/load and undo.

use crate::emboss::EmbossFont;
use crate::project::{ProjectMesh, ProjectVolumeType, TextVolumeData, Transform3d};
use crate::{Point3d, SliceError};

use super::{PlaterSession, clipboard_grid, selection};

#[path = "emboss_text/model.rs"]
mod model;

use model::{
    TextMesh, emboss_error, mesh_bounds, mesh_from_text, project_mesh, style_shape,
    text_configuration, volume_name,
};
pub use model::{TextVolumeSettings, is_text_empty};

impl PlaterSession {
    /// Loads one font file into the session font registry; its `path` must equal the
    /// `style.path` used by text volumes. Font bytes never enter the 3MF.
    pub fn register_text_font(&mut self, path: &str, data: &[u8]) -> Result<(), SliceError> {
        if path.is_empty() {
            return Err(SliceError::InvalidInput(
                "font descriptor path must not be empty".into(),
            ));
        }
        let font = EmbossFont::load(data).map_err(emboss_error)?;
        self.text_fonts.insert(path.to_owned(), font);
        Ok(())
    }

    pub fn is_text_font_loaded(&self, path: &str) -> bool {
        self.text_fonts.contains_key(path)
    }

    pub fn remove_text_font(&mut self, path: &str) -> bool {
        self.text_fonts.remove(path).is_some()
    }

    fn text_font_and_mesh(
        &mut self,
        settings: &TextVolumeSettings,
        volume_type: ProjectVolumeType,
    ) -> Result<TextMesh, SliceError> {
        if is_text_empty(&settings.text) {
            return Err(SliceError::InvalidInput(
                "Cannot create empty text volume".into(),
            ));
        }
        let font = self
            .text_fonts
            .get_mut(&settings.style.path)
            .ok_or_else(|| {
                SliceError::InvalidInput(format!("UnknownFont: {}", settings.style.path))
            })?;
        mesh_from_text(font, settings, volume_type)
    }

    /// Adds a new text object centered at `bed_position` (or the current plate centre).
    /// Returns the new object index.
    pub fn add_text_object(
        &mut self,
        settings: &TextVolumeSettings,
        bed_position: Option<[f64; 2]>,
    ) -> Result<usize, SliceError> {
        let text_mesh = self.text_font_and_mesh(settings, ProjectVolumeType::ModelPart)?;
        let (min, max) = mesh_bounds(&text_mesh.mesh);
        let center = Point3d::new(
            (min.x + max.x) * 0.5,
            (min.y + max.y) * 0.5,
            (min.z + max.z) * 0.5,
        );
        let build_volume = clipboard_grid::build_volume(self);
        let [bed_x, bed_y, _] = clipboard_grid::center(&build_volume);
        let [target_x, target_y] = bed_position
            .filter(|&[x, y]| {
                x >= build_volume.0[0]
                    && x <= build_volume.1[0]
                    && y >= build_volume.0[1]
                    && y <= build_volume.1[1]
            })
            .unwrap_or([bed_x, bed_y]);
        // `center_geometry_after_creation` translates the f32 TriangleMesh vertices
        // (`Model.cpp:2806-2827`); the volume offset keeps the f64 centre.
        let centered_mesh = ProjectMesh::new(
            text_mesh
                .mesh
                .vertices
                .iter()
                .map(|vertex| {
                    Point3d::new(
                        f64::from(vertex[0] - center.x as f32),
                        f64::from(vertex[1] - center.y as f32),
                        f64::from(vertex[2] - center.z as f32),
                    )
                })
                .collect(),
            text_mesh.mesh.indices.clone(),
            Vec::new(),
        );
        let volume_transform = Transform3d::IDENTITY.pretranslated(center);
        let instance_transform = Transform3d::IDENTITY.pretranslated(Point3d::new(
            target_x - center.x,
            target_y - center.y,
            settings.depth * 0.5 - center.z,
        ));
        let name = volume_name(&settings.text);
        let identify_id = self.next_identify_id();
        let object = self.project.add_text_object(
            volume_transform,
            instance_transform,
            TextVolumeData {
                mesh: centered_mesh,
                name,
                emboss_shape: style_shape(settings, &text_mesh.shape),
                text_configuration: text_configuration(settings),
            },
            identify_id,
        )?;
        self.project.ensure_objects_on_bed(&[object]);
        self.notify_instance_update((object, 0), true);
        Ok(object)
    }

    /// Adds a text volume to an existing object. `volume_type` may be `ModelPart`,
    /// `NegativeVolume` or `ParameterModifier`; `transform` is the explicit volume frame,
    /// or `None` for `EmbossJob.cpp:1138-1150`'s placement under the instance.
    pub fn add_text_volume(
        &mut self,
        object: usize,
        volume_type: ProjectVolumeType,
        settings: &TextVolumeSettings,
        transform: Option<Transform3d>,
    ) -> Result<usize, SliceError> {
        let existing = self
            .project
            .objects()
            .get(object)
            .ok_or_else(|| SliceError::InvalidInput(format!("there is no object {object}")))?;
        if existing.instances().is_empty() {
            return Err(SliceError::InvalidInput(
                "the object has no instance".into(),
            ));
        }
        let text_mesh = self.text_font_and_mesh(settings, volume_type)?;
        let volume_transform = if let Some(transform) = transform {
            transform
        } else {
            let (min, max) = mesh_bounds(&text_mesh.mesh);
            let volume_size = [max.x - min.x, max.y - min.y, max.z - min.z];
            let instance_bb = selection::instance_bounding_box(&self.project, (object, 0));
            let instance_size = [
                instance_bb.1[0] - instance_bb.0[0],
                instance_bb.1[1] - instance_bb.0[1],
                instance_bb.1[2] - instance_bb.0[2],
            ];
            let instance = self.project.objects()[object].instances()[0].transform();
            let no_offset = instance
                .without_translation()
                .try_inverse_affine()
                .ok_or_else(|| {
                    SliceError::InvalidInput("instance transform is not invertible".into())
                })?;
            let offset = Transform3d::IDENTITY.pretranslated(Point3d::new(
                0.0,
                -instance_size[1] * 0.5 - volume_size[1] * 0.5,
                volume_size[2] * 0.5 - instance_size[2] * 0.5,
            ));
            no_offset.then(offset)
        };
        let volume = self.project.add_text_volume(
            object,
            volume_type,
            volume_transform,
            TextVolumeData {
                mesh: project_mesh(&text_mesh.mesh),
                name: volume_name(&settings.text),
                emboss_shape: style_shape(settings, &text_mesh.shape),
                text_configuration: text_configuration(settings),
            },
        )?;
        if volume_type == ProjectVolumeType::ModelPart {
            self.project.ensure_objects_on_bed(&[object]);
        }
        let id = self.project.objects()[object].id();
        if !self.split_objects.contains(&id) {
            self.split_objects.push(id);
        }
        Ok(volume)
    }

    /// Updates an existing text volume. Empty or whitespace text leaves the volume as it was
    /// (`GLGizmoEmboss.cpp:1443-1446`); `close_text_volume` deletes it instead.
    pub fn update_text_volume(
        &mut self,
        object: usize,
        volume: usize,
        settings: &TextVolumeSettings,
    ) -> Result<bool, SliceError> {
        let existing = self
            .project
            .objects()
            .get(object)
            .and_then(|item| item.volumes().get(volume))
            .ok_or_else(|| {
                SliceError::InvalidInput(format!("there is no volume {volume} of object {object}"))
            })?;
        if !existing.is_text() {
            return Err(SliceError::InvalidInput(
                "the selected volume is not a text volume".into(),
            ));
        }
        if is_text_empty(&settings.text) {
            return Ok(false);
        }
        let volume_type = existing.volume_type();
        let text_mesh = self.text_font_and_mesh(settings, volume_type)?;
        self.project.update_text_volume(
            object,
            volume,
            TextVolumeData {
                mesh: project_mesh(&text_mesh.mesh),
                name: volume_name(&settings.text),
                emboss_shape: style_shape(settings, &text_mesh.shape),
                text_configuration: text_configuration(settings),
            },
        )?;
        let id = self.project.objects()[object].id();
        if !self.split_objects.contains(&id) {
            self.split_objects.push(id);
        }
        Ok(true)
    }

    /// `GLGizmoEmboss::close` (`:1468-1487`): delete the text volume when the edited text is
    /// empty, or the whole object when it is the only volume. Returns whether it was deleted.
    pub fn close_text_volume(
        &mut self,
        object: usize,
        volume: usize,
        text: &str,
    ) -> Result<bool, SliceError> {
        let item = self
            .project
            .objects()
            .get(object)
            .ok_or_else(|| SliceError::InvalidInput(format!("there is no object {object}")))?;
        let target = item.volumes().get(volume).ok_or_else(|| {
            SliceError::InvalidInput(format!("there is no volume {volume} of object {object}"))
        })?;
        if !target.is_text() || !is_text_empty(text) {
            return Ok(false);
        }
        if item.volumes().len() == 1 {
            self.delete_object(object)?;
            return Ok(true);
        }
        let id = item.id();
        self.project.delete_text_volume(object, volume)?;
        if !self.split_objects.contains(&id) {
            self.split_objects.push(id);
        }
        Ok(true)
    }

    /// The stored text settings of a text volume, or `None` for a non-text volume.
    pub fn text_volume_settings(
        &self,
        object: usize,
        volume: usize,
    ) -> Result<Option<TextVolumeSettings>, SliceError> {
        let volume = self
            .project
            .objects()
            .get(object)
            .and_then(|item| item.volumes().get(volume))
            .ok_or_else(|| {
                SliceError::InvalidInput(format!("there is no volume {volume} of object {object}"))
            })?;
        let (Some(shape), Some(text)) = (volume.emboss_shape(), volume.text_configuration()) else {
            return Ok(None);
        };
        Ok(Some(TextVolumeSettings {
            text: text.text.clone(),
            style: text.style.clone(),
            depth: shape.depth,
        }))
    }
}
