//! SVG emboss volume lifecycle in the model (`EmbossJob.cpp:294-415,1063-1200`,
//! `Model.cpp:1389-1413,1909-1932`).

use crate::OrcaInt;
use crate::SliceError;
use crate::options::{ObjectOptionOverrides, RegionOptionOverrides};

use super::super::model_settings::EmbossShape;
use super::text::volume_order;
use super::{
    Project, ProjectInstance, ProjectMesh, ProjectModel, ProjectObject, ProjectVolume,
    ProjectVolumeType, Transform3d,
};

/// Stored SVG data written into an SVG volume (`EmbossJob.cpp:294-310,341-415`).
pub(crate) struct SvgVolumeData {
    pub(crate) mesh: ProjectMesh,
    pub(crate) name: String,
    pub(crate) emboss_shape: EmbossShape,
}

impl Project {
    pub(crate) fn add_svg_volume(
        &mut self,
        object: usize,
        volume_type: ProjectVolumeType,
        transform: Transform3d,
        data: SvgVolumeData,
    ) -> Result<usize, SliceError> {
        if !matches!(
            volume_type,
            ProjectVolumeType::ModelPart
                | ProjectVolumeType::NegativeVolume
                | ProjectVolumeType::ParameterModifier
        ) {
            return Err(SliceError::InvalidInput(
                "SVG volume must be a part, negative part or modifier".into(),
            ));
        }
        let volume_id = self.allocate_volume_ids(1);
        let object = self
            .objects
            .get_mut(object)
            .ok_or_else(|| SliceError::InvalidInput(format!("there is no object {object}")))?;
        let overrides = RegionOptionOverrides {
            extruder: Some(OrcaInt(0)),
            ..Default::default()
        };
        let mut volume = ProjectVolume::new(
            object.source_model_path.clone(),
            volume_id,
            data.mesh,
            transform,
            (data.name, volume_type, overrides, Transform3d::IDENTITY),
        );
        volume.emboss_shape = Some(data.emboss_shape);
        object.volumes.push(volume);
        object
            .volumes
            .sort_by_key(|volume| volume_order(volume.volume_type));
        Ok(object
            .volumes
            .iter()
            .position(|volume| volume.id == volume_id)
            .expect("added volume survives sorting"))
    }

    pub(crate) fn add_svg_object(
        &mut self,
        volume_transform: Transform3d,
        instance_transform: Transform3d,
        data: SvgVolumeData,
        identify_id: u32,
    ) -> Result<usize, SliceError> {
        let object_id = self.allocate_object_id();
        let volume_id = self.allocate_volume_ids(1);
        let volume_overrides = RegionOptionOverrides {
            extruder: Some(OrcaInt(1)),
            ..Default::default()
        };
        let mut volume = ProjectVolume::new(
            String::new(),
            volume_id,
            data.mesh,
            volume_transform,
            (
                data.name.clone(),
                ProjectVolumeType::ModelPart,
                volume_overrides,
                Transform3d::IDENTITY,
            ),
        );
        volume.emboss_shape = Some(data.emboss_shape);
        let instance =
            ProjectInstance::new([object_id, 0, identify_id], true, true, instance_transform);
        let object = ProjectObject::new(
            String::new(),
            object_id,
            (
                data.name,
                String::new(),
                ObjectOptionOverrides::default(),
                RegionOptionOverrides {
                    extruder: Some(OrcaInt(1)),
                    ..Default::default()
                },
            ),
            vec![volume],
            vec![instance],
        );
        self.objects.push(object);
        if let Some(model) = self.models.first_mut() {
            model.object_ids.push(object_id);
        } else {
            self.models
                .push(ProjectModel::new(String::new(), vec![object_id]));
        }
        Ok(self.objects.len() - 1)
    }

    pub(crate) fn update_svg_volume(
        &mut self,
        object: usize,
        volume: usize,
        data: SvgVolumeData,
        transform: Transform3d,
    ) -> Result<(), SliceError> {
        let object_index = object;
        let object = self.objects.get_mut(object_index).ok_or_else(|| {
            SliceError::InvalidInput(format!("there is no object {object_index}"))
        })?;
        let target = object.volumes.get_mut(volume).ok_or_else(|| {
            SliceError::InvalidInput(format!(
                "there is no volume {volume} of object {object_index}"
            ))
        })?;
        let old = &target.mesh;
        let mut mesh = data.mesh;
        mesh.supported_facets = old.supported_facets.clone();
        mesh.mmu_segmentation_facets = old.mmu_segmentation_facets.clone();
        mesh.fuzzy_skin_facets = old.fuzzy_skin_facets.clone();
        mesh.seam_facets = old.seam_facets.clone();
        target.mesh = mesh;
        target.transform = transform;
        target.name = data.name;
        target.emboss_shape = Some(data.emboss_shape);
        target.text_configuration = None;
        target.reset_live_mesh_preparation();
        Ok(())
    }

    /// `ModelVolume::set_type` then `ObjectList::set_volume_type`'s stable volume order.
    pub(crate) fn set_svg_volume_type(
        &mut self,
        object: usize,
        volume: usize,
        new_type: ProjectVolumeType,
    ) -> Result<usize, SliceError> {
        if !matches!(
            new_type,
            ProjectVolumeType::ModelPart
                | ProjectVolumeType::NegativeVolume
                | ProjectVolumeType::ParameterModifier
        ) {
            return Err(SliceError::InvalidInput(
                "SVG volume must be a part, negative part or modifier".into(),
            ));
        }
        let object = self
            .objects
            .get_mut(object)
            .ok_or_else(|| SliceError::InvalidInput(format!("there is no object {object}")))?;
        let target = object
            .volumes
            .get(volume)
            .ok_or_else(|| SliceError::InvalidInput(format!("there is no volume {volume}")))?;
        if !target.is_svg() {
            return Err(SliceError::InvalidInput(
                "the selected volume is not an SVG volume".into(),
            ));
        }
        if target.volume_type == new_type {
            return Ok(volume);
        }
        if target.volume_type == ProjectVolumeType::ModelPart
            && new_type != ProjectVolumeType::ModelPart
            && object
                .volumes
                .iter()
                .filter(|candidate| candidate.volume_type == ProjectVolumeType::ModelPart)
                .count()
                == 1
        {
            return Err(SliceError::InvalidInput(
                "The type of the last solid object part cannot be changed.".into(),
            ));
        }
        let volume_id = target.id;
        object.volumes[volume].volume_type = new_type;
        object
            .volumes
            .sort_by_key(|candidate| volume_order(candidate.volume_type));
        Ok(object
            .volumes
            .iter()
            .position(|candidate| candidate.id == volume_id)
            .expect("SVG volume survives sorting"))
    }

    pub(crate) fn set_svg_file_path(
        &mut self,
        object: usize,
        volume: usize,
        path: String,
        path_in_3mf: String,
    ) -> Result<(), SliceError> {
        let svg = self.objects[object].volumes[volume]
            .emboss_shape
            .as_mut()
            .and_then(|shape| shape.svg_file.as_mut())
            .ok_or_else(|| {
                SliceError::InvalidInput("the selected volume is not an SVG volume".into())
            })?;
        svg.path = path;
        svg.path_in_3mf = path_in_3mf;
        Ok(())
    }

    pub(crate) fn bake_svg_volume(
        &mut self,
        object: usize,
        volume: usize,
    ) -> Result<bool, SliceError> {
        let volume = self.objects[object]
            .volumes
            .get_mut(volume)
            .ok_or_else(|| SliceError::InvalidInput(format!("there is no volume {volume}")))?;
        if !volume.is_svg() {
            return Ok(false);
        }
        volume.emboss_shape = None;
        Ok(true)
    }
}
