//! Text emboss volumes in the plater session (`EmbossJob.cpp:294-415,1063-1200`,
//! `GLGizmoEmboss.cpp:371-405,1438-1485`): object/part/negative/modifier, edit, empty close
//! deletion, save/load and undo.

use crate::emboss::{EmbossFont, SurfacePart};
use crate::geometry::{Point, Polygon};
use crate::project::{ProjectMesh, ProjectVolumeType, TextVolumeData, Transform3d};
use crate::{Point3d, SliceError};

use super::{PlaterSession, emboss_surface, selection};

#[path = "emboss_text/metadata.rs"]
mod metadata;
#[path = "emboss_text/model.rs"]
mod model;

pub use metadata::TextFontMetadata;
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
        parts: &[SurfacePart],
        text_transform: Option<Transform3d>,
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
        mesh_from_text(font, settings, volume_type, parts, text_transform)
    }

    fn surface_parts(&self, object: usize, exclude: Option<usize>) -> Vec<SurfacePart> {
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

    /// Adds a new text object centered at `bed_position` (or the current plate centre).
    /// Returns the new object index.
    pub fn add_text_object(
        &mut self,
        settings: &TextVolumeSettings,
        bed_position: Option<[f64; 2]>,
    ) -> Result<usize, SliceError> {
        let text_mesh =
            self.text_font_and_mesh(settings, ProjectVolumeType::ModelPart, &[], None)?;
        let (min, max) = mesh_bounds(&text_mesh.mesh);
        let center = Point3d::new(
            (min.x + max.x) * 0.5,
            (min.y + max.y) * 0.5,
            (min.z + max.z) * 0.5,
        );
        // `EmbossJob.cpp:348-358`, `3DBed.cpp:314-336`: the current plate's printable polygon
        // in whole millimetres; a point outside it falls back to the polygon centroid.
        let [origin_x, origin_y] = self.plates.plate_origin(self.current_plate);
        let bed = Polygon::new(
            self.project
                .settings()
                .printer
                .remaining
                .printable_area
                .0
                .iter()
                .map(|point| Point::new((point.x + origin_x) as i64, (point.y + origin_y) as i64))
                .collect(),
        );
        let centroid = bed.centroid();
        let [target_x, target_y] = bed_position
            .filter(|&[x, y]| bed.contains(&Point::new(x as i64, y as i64)))
            .unwrap_or([centroid.x() as f64, centroid.y() as f64]);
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
        let parts = self.surface_parts(object, None);
        let mut text_mesh = self.text_font_and_mesh(settings, volume_type, &[], None)?;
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
        if settings.style.prop.per_glyph && !parts.is_empty() {
            text_mesh =
                self.text_font_and_mesh(settings, volume_type, &parts, Some(volume_transform))?;
        }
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
        // `GUI_ObjectList.cpp:7198-7213` ends with `changed_object` (`Model.cpp:1909-1932`).
        self.project
            .ensure_objects_on_bed_allow_negative_z(&[object]);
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
        let mut text_transform = existing.transform();
        if let Some(fix) = existing.emboss_shape().and_then(|shape| shape.fix_3mf_tr) {
            let inverse = fix.try_inverse_affine().ok_or_else(|| {
                SliceError::InvalidInput("emboss 3mf transform is not invertible".into())
            })?;
            text_transform = text_transform.then(inverse);
        }
        let parts = self.surface_parts(object, Some(volume));
        let text_mesh =
            self.text_font_and_mesh(settings, volume_type, &parts, Some(text_transform))?;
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
        // `Plater::changed_object` (`EmbossJob.cpp:483`): `ensure_on_bed(true)`.
        self.project
            .ensure_objects_on_bed_allow_negative_z(&[object]);
        let id = self.project.objects()[object].id();
        if !self.split_objects.contains(&id) {
            self.split_objects.push(id);
        }
        Ok(true)
    }

    /// `GLGizmoEmboss::close` (`:1468-1487`): delete the text volume when the edited text is
    /// empty, or the whole object when the text is its only model part
    /// (`ModelVolume::is_the_only_one_part`, `Model.cpp:2141-2158`).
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
        let only_part = target.volume_type() == ProjectVolumeType::ModelPart
            && item
                .volumes()
                .iter()
                .filter(|volume| volume.volume_type() == ProjectVolumeType::ModelPart)
                .count()
                == 1;
        if only_part {
            self.delete_object(object)?;
            return Ok(true);
        }
        self.delete_volume(object, volume)?;
        Ok(true)
    }

    /// `ObjectList::del_subobject_from_object` (`GUI_ObjectList.cpp:3037-3105`): the normal
    /// "Delete" of a volume; a cut object asks first and the last solid part is refused.
    pub fn delete_volume(&mut self, object: usize, volume: usize) -> Result<(), SliceError> {
        let item = self
            .project
            .objects()
            .get(object)
            .ok_or_else(|| SliceError::InvalidInput(format!("there is no object {object}")))?;
        let target = item.volumes().get(volume).ok_or_else(|| {
            SliceError::InvalidInput(format!("there is no volume {volume} of object {object}"))
        })?;
        let target_type = target.volume_type();
        let solid_parts = item
            .volumes()
            .iter()
            .filter(|volume| volume.volume_type() == ProjectVolumeType::ModelPart)
            .count();
        if target_type == ProjectVolumeType::ModelPart && solid_parts == 1 {
            return Err(SliceError::InvalidInput(
                "Deleting the last solid part is not allowed.".into(),
            ));
        }
        if item.is_cut()
            && matches!(
                target_type,
                ProjectVolumeType::ModelPart | ProjectVolumeType::NegativeVolume
            )
        {
            let title = if target_type == ProjectVolumeType::ModelPart {
                "Delete solid part from object which is a part of cut"
            } else {
                "Delete negative volume from object which is a part of cut"
            };
            return Err(SliceError::InvalidInput(format!(
                "{title}\nThis action will break a cut correspondence.\nAfter that, model consistency can't be guaranteed.\n\nTo manipulate with solid parts or negative volumes you have to invalidate cut information first."
            )));
        }
        let id = item.id();
        let instances = item.instances().len();
        self.project.delete_volume(object, volume)?;
        if !self.split_objects.contains(&id) {
            self.split_objects.push(id);
        }
        for instance in 0..instances {
            self.notify_instance_update((object, instance), false);
        }
        self.project
            .ensure_objects_on_bed_allow_negative_z(&[object]);
        Ok(())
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

    /// The stored text settings of a text volume, or `None` for a non-text volume.
    pub fn text_volume_settings(
        &self,
        object: usize,
        volume: usize,
    ) -> Result<Option<TextVolumeSettings>, SliceError> {
        let target = self
            .project
            .objects()
            .get(object)
            .and_then(|item| item.volumes().get(volume))
            .ok_or_else(|| {
                SliceError::InvalidInput(format!("there is no volume {volume} of object {object}"))
            })?;
        let (Some(shape), Some(text)) = (target.emboss_shape(), target.text_configuration()) else {
            return Ok(None);
        };
        Ok(Some(TextVolumeSettings {
            text: text.text.clone(),
            style: text.style.clone(),
            depth: shape.depth,
            from_surface: emboss_surface::distance_to_surface(&self.project, object, volume),
        }))
    }
}
