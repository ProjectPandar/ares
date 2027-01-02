use std::collections::BTreeMap;

use super::PlaterSession;
use crate::{
    ConfigOverrides, HeightProfileSmoothingParams, LayerHeightEditStamp, ProfileRequest,
    ProfileSliceRequest, Project, SliceError, generate_adaptive_layer_height_profile,
    project_slice::BrushDraft,
};

/// The edited profile and whether the object now has a variable layer height profile
/// (`ModelObject::layer_height_profile` longer than four values).
#[derive(Clone, Copy, Debug)]
pub struct LayerHeightProfileEditResult<'a> {
    pub profile: &'a [f64],
    pub has_variable_layer: bool,
}

/// A variable layer height action on a selected model object (`GLCanvas3D.cpp:786–812`).
#[derive(Clone, Copy, Debug)]
pub enum LayerHeightProfileEdit {
    Adaptive { quality: f32 },
    Smooth(HeightProfileSmoothingParams),
    Reset,
    BrushStart,
    BrushStamp(LayerHeightEditStamp),
    BrushAccept,
    BrushDiscard,
}

impl PlaterSession {
    /// Replaces or clears the object's stored profile, using the project's presets and overrides.
    /// Returns the resulting unrounded pairs of Z and layer height.
    pub fn edit_layer_height_profile(
        &mut self,
        object: usize,
        edit: LayerHeightProfileEdit,
        overrides: &ConfigOverrides,
    ) -> Result<LayerHeightProfileEditResult<'_>, SliceError> {
        self.edit_profile(object, edit, |session| {
            let (mut project, _) =
                session
                    .source()
                    .load(overrides, None, None, (false, false, None, ""))?;
            project.apply_plater_edits(&session.edits_with_reloaded_towers()?);
            project.replay_slot_options(&session.slot_changes)?;
            Ok(project)
        })
    }

    /// Replaces or clears the object's stored profile using the same preset selection as slicing.
    pub fn edit_layer_height_profile_with_profiles<'a>(
        &mut self,
        object: usize,
        edit: LayerHeightProfileEdit,
        request: impl ProfileRequest<'a>,
    ) -> Result<LayerHeightProfileEditResult<'_>, SliceError> {
        let request = (
            ProfileSliceRequest {
                plate: None,
                placement: crate::Placement::None,
                ..request.request()
            },
            request.composition(),
        );
        self.edit_profile(object, edit, |session| {
            crate::profiles::with_edited_profile_source(
                session.source(),
                request,
                &session.edits_with_reloaded_towers()?,
                load_edited_profile_project,
            )
        })
    }

    fn edit_profile(
        &mut self,
        object: usize,
        edit: LayerHeightProfileEdit,
        load: impl FnOnce(&Self) -> Result<Project, SliceError>,
    ) -> Result<LayerHeightProfileEditResult<'_>, SliceError> {
        let id = self
            .project
            .objects()
            .get(object)
            .ok_or_else(|| missing_object(object))?
            .id();
        let target = || -> Result<_, SliceError> {
            let project = load(self)?;
            let index = project
                .objects()
                .iter()
                .position(|item| item.id() == id)
                .ok_or_else(|| missing_object(object))?;
            Ok((project, index))
        };
        let has_variable_layer =
            |session: &Self| session.project.objects()[object].has_variable_layer_height();
        let profile = match edit {
            LayerHeightProfileEdit::Adaptive { quality } => {
                let (project, index) = target()?;
                generate_adaptive_layer_height_profile(&project, index, quality)?
            }
            LayerHeightProfileEdit::Smooth(params) => {
                let (project, index) = target()?;
                crate::project_slice::smooth_current_layer_height_profile(&project, index, params)?
            }
            LayerHeightProfileEdit::Reset => Vec::new(),
            LayerHeightProfileEdit::BrushStart => {
                let has_variable_layer = has_variable_layer(self);
                let (project, index) = target()?;
                let draft = self
                    .layer_height_brush
                    .insert(BrushDraft::new(&project, index)?);
                return Ok(LayerHeightProfileEditResult {
                    profile: &draft.profile,
                    has_variable_layer,
                });
            }
            LayerHeightProfileEdit::BrushStamp(stamp) => {
                let has_variable_layer = has_variable_layer(self);
                let profile = self.brush_for(id)?.stamp(stamp)?;
                return Ok(LayerHeightProfileEditResult {
                    profile,
                    has_variable_layer,
                });
            }
            LayerHeightProfileEdit::BrushAccept => {
                self.brush_for(id)?;
                self.layer_height_brush.take().unwrap().profile
            }
            LayerHeightProfileEdit::BrushDiscard => {
                let has_variable_layer = has_variable_layer(self);
                if self
                    .layer_height_brush
                    .as_ref()
                    .is_some_and(|draft| draft.object_id == id)
                {
                    self.layer_height_brush = None;
                }
                return Ok(LayerHeightProfileEditResult {
                    profile: &[],
                    has_variable_layer,
                });
            }
        };
        self.layer_height_brush = None;
        self.project
            .set_object_layer_height_profile(object, profile);
        let profile = self.project.objects()[object].layer_height_profile();
        Ok(LayerHeightProfileEditResult {
            profile,
            has_variable_layer: self.project.objects()[object].has_variable_layer_height(),
        })
    }

    /// Returns the open brush's object top, nominal thickness and maximum thickness.
    pub fn layer_height_brush_dimensions(&self) -> Option<[f64; 3]> {
        self.layer_height_brush.as_ref().map(BrushDraft::dimensions)
    }

    /// Reports whether the open brush profile is already fixed for its resolved settings.
    pub fn layer_height_brush_is_fixed(&self) -> Option<bool> {
        self.layer_height_brush.as_ref().map(BrushDraft::is_fixed)
    }

    /// Generates the realized layer colors of the selected object's draft.
    pub fn layer_height_brush_texture(
        &self,
        object: usize,
    ) -> Result<crate::LayerHeightTexture, SliceError> {
        let id = self
            .project
            .objects()
            .get(object)
            .ok_or_else(|| missing_object(object))?
            .id();
        self.layer_height_brush
            .as_ref()
            .filter(|draft| draft.object_id == id)
            .ok_or_else(|| {
                SliceError::InvalidInput("no layer height brush for this object".to_owned())
            })?
            .texture()
    }

    fn brush_for(&mut self, object_id: u32) -> Result<&mut BrushDraft, SliceError> {
        self.layer_height_brush
            .as_mut()
            .filter(|draft| draft.object_id == object_id)
            .ok_or_else(|| {
                SliceError::InvalidInput("no layer height brush for this object".to_owned())
            })
    }

    pub(super) fn layer_height_profiles(&self) -> BTreeMap<u32, Vec<f64>> {
        self.project
            .objects()
            .iter()
            .map(|object| (object.id(), object.layer_height_profile().to_vec()))
            .collect()
    }
}

fn missing_object(object: usize) -> SliceError {
    SliceError::InvalidInput(format!("invalid project object index {object}"))
}

pub(super) fn load_edited_profile_project(
    source: crate::project_slice::ProjectSource<'_>,
) -> Result<Project, SliceError> {
    let mut project = crate::project_slice::load_profile_project(&source)?;
    if source.refresh.is_some() {
        project.apply_plater_edits(source.edits);
        project.replay_slot_options(&source.edits.slot_changes)?;
    }
    Ok(project)
}
