//! Text emboss volume lifecycle in the model (`EmbossJob.cpp:294-415,1063-1200`,
//! `Model.cpp:1389-1413,1470-1495,2806-2827`).

use crate::SliceError;
use crate::options::{ObjectOptionOverrides, RegionOptionOverrides};

use super::super::model_settings::{EmbossShape, TextConfiguration};
use super::{
    Project, ProjectInstance, ProjectMesh, ProjectModel, ProjectObject, ProjectVolume,
    ProjectVolumeType, Transform3d,
};

impl ProjectVolume {
    pub fn emboss_shape(&self) -> Option<&EmbossShape> {
        self.emboss_shape.as_ref()
    }

    pub fn text_configuration(&self) -> Option<&TextConfiguration> {
        self.text_configuration.as_ref()
    }

    pub fn is_text(&self) -> bool {
        self.emboss_shape.is_some() && self.text_configuration.is_some()
    }
}

/// Stored text data written into a text volume (`EmbossJob.cpp:294-310,341-415`).
pub(crate) struct TextVolumeData {
    pub(crate) mesh: ProjectMesh,
    pub(crate) name: String,
    pub(crate) emboss_shape: EmbossShape,
    pub(crate) text_configuration: TextConfiguration,
}

impl Project {
    pub(crate) fn add_text_volume(
        &mut self,
        object: usize,
        volume_type: ProjectVolumeType,
        transform: Transform3d,
        data: TextVolumeData,
    ) -> Result<usize, SliceError> {
        if !matches!(
            volume_type,
            ProjectVolumeType::ModelPart
                | ProjectVolumeType::NegativeVolume
                | ProjectVolumeType::ParameterModifier
        ) {
            return Err(SliceError::InvalidInput(
                "text volume must be a part, negative part or modifier".into(),
            ));
        }
        let volume_id = self.allocate_volume_ids(1);
        let object = self
            .objects
            .get_mut(object)
            .ok_or_else(|| SliceError::InvalidInput(format!("there is no object {object}")))?;
        let overrides = RegionOptionOverrides {
            extruder: Some(crate::OrcaInt(1)),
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
        volume.text_configuration = Some(data.text_configuration);
        object.volumes.push(volume);
        Ok(object.volumes.len() - 1)
    }

    pub(crate) fn add_text_object(
        &mut self,
        volume_transform: Transform3d,
        instance_transform: Transform3d,
        data: TextVolumeData,
        identify_id: u32,
    ) -> Result<usize, SliceError> {
        let object_id = self.allocate_object_id();
        let volume_id = self.allocate_volume_ids(1);
        let overrides = RegionOptionOverrides {
            extruder: Some(crate::OrcaInt(1)),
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
                overrides,
                Transform3d::IDENTITY,
            ),
        );
        volume.emboss_shape = Some(data.emboss_shape);
        volume.text_configuration = Some(data.text_configuration);
        let instance =
            ProjectInstance::new([object_id, 0, identify_id], true, true, instance_transform);
        let object = ProjectObject::new(
            String::new(),
            object_id,
            (
                data.name,
                String::new(),
                ObjectOptionOverrides::default(),
                RegionOptionOverrides::default(),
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

    pub(crate) fn update_text_volume(
        &mut self,
        object: usize,
        volume: usize,
        data: TextVolumeData,
    ) -> Result<(), SliceError> {
        let object_index = object;
        let object = self.objects.get_mut(object_index).ok_or_else(|| {
            SliceError::InvalidInput(format!("there is no object {object_index}"))
        })?;
        let volume = object.volumes.get_mut(volume).ok_or_else(|| {
            SliceError::InvalidInput(format!(
                "there is no volume {volume} of object {object_index}"
            ))
        })?;
        if let Some(fix) = volume
            .emboss_shape
            .as_ref()
            .and_then(|shape| shape.fix_3mf_tr)
        {
            let inverse = fix.try_inverse_affine().ok_or_else(|| {
                SliceError::InvalidInput("emboss 3mf transform is not invertible".into())
            })?;
            volume.transform = volume.transform.then(inverse);
        }
        volume.mesh = data.mesh;
        volume.name = data.name;
        volume.emboss_shape = Some(data.emboss_shape);
        volume.text_configuration = Some(data.text_configuration);
        volume.reset_live_mesh_preparation();
        Ok(())
    }

    pub(crate) fn delete_text_volume(
        &mut self,
        object: usize,
        volume: usize,
    ) -> Result<bool, SliceError> {
        let item = self
            .objects
            .get_mut(object)
            .ok_or_else(|| SliceError::InvalidInput(format!("there is no object {object}")))?;
        if volume >= item.volumes.len() {
            return Err(SliceError::InvalidInput(format!(
                "there is no volume {volume} of object {object}"
            )));
        }
        item.volumes.remove(volume);
        if item.volumes.is_empty() {
            self.objects.remove(object);
            return Ok(true);
        }
        if item.volumes.len() == 1 {
            let remaining = &mut item.volumes[0];
            let transform = remaining.transform;
            for instance in item
                .instances
                .iter_mut()
                .chain(item.import_instances.iter_mut())
            {
                instance.transform = instance.transform.then(transform);
            }
            remaining.transform = Transform3d::IDENTITY;
            remaining.reset_live_mesh_preparation();
        }
        Ok(false)
    }
}
