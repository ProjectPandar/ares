//! Text emboss volume lifecycle in the model (`EmbossJob.cpp:294-415,1063-1200`,
//! `Model.cpp:1389-1413,1470-1495,1909-1932,2141-2158,2806-2827`).

use crate::OrcaInt;
use crate::SliceError;
use crate::options::{ObjectOptionOverrides, RegionOptionOverrides};

use super::super::model_settings::{EmbossShape, TextConfiguration};
use super::{
    Project, ProjectInstance, ProjectMesh, ProjectModel, ProjectObject, ProjectVolume,
    ProjectVolumeType, Transform3d,
};

/// Stored text data written into a text volume (`EmbossJob.cpp:294-310,341-415`).
pub(crate) struct TextVolumeData {
    pub(crate) mesh: ProjectMesh,
    pub(crate) name: String,
    pub(crate) emboss_shape: EmbossShape,
    pub(crate) text_configuration: TextConfiguration,
}

fn volume_order(volume_type: ProjectVolumeType) -> u8 {
    // `ModelVolumeType` order (`Model.hpp:355-362`): stable sort by type.
    match volume_type {
        ProjectVolumeType::ModelPart => 0,
        ProjectVolumeType::NegativeVolume => 1,
        ProjectVolumeType::ParameterModifier => 2,
        ProjectVolumeType::SupportBlocker => 3,
        ProjectVolumeType::SupportEnforcer => 4,
    }
}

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
        volume.text_configuration = Some(data.text_configuration);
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

    pub(crate) fn add_text_object(
        &mut self,
        volume_transform: Transform3d,
        instance_transform: Transform3d,
        data: TextVolumeData,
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
        // `ModelVolume::set_mesh` keeps all four painting annotations (`EmbossJob.cpp:456-459`).
        let old = &volume.mesh;
        let mut mesh = data.mesh;
        mesh.supported_facets = old.supported_facets.clone();
        mesh.mmu_segmentation_facets = old.mmu_segmentation_facets.clone();
        mesh.fuzzy_skin_facets = old.fuzzy_skin_facets.clone();
        mesh.seam_facets = old.seam_facets.clone();
        volume.mesh = mesh;
        volume.name = data.name;
        volume.emboss_shape = Some(data.emboss_shape);
        volume.text_configuration = Some(data.text_configuration);
        volume.reset_live_mesh_preparation();
        Ok(())
    }

    /// `ModelVolume::set_type` then `ObjectList::set_volume_type`'s stable volume order.
    pub(crate) fn set_text_volume_type(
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
                "text volume must be a part, negative part or modifier".into(),
            ));
        }
        let object_index = object;
        let object = self.objects.get_mut(object_index).ok_or_else(|| {
            SliceError::InvalidInput(format!("there is no object {object_index}"))
        })?;
        let target = object.volumes.get(volume).ok_or_else(|| {
            SliceError::InvalidInput(format!(
                "there is no volume {volume} of object {object_index}"
            ))
        })?;
        if !target.is_text() {
            return Err(SliceError::InvalidInput(
                "the selected volume is not a text volume".into(),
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
            .expect("text volume survives sorting"))
    }

    /// `ModelObject::delete_volume(idx)` (`Model.cpp:1470-1495`) and
    /// `ObjectList::del_subobject_from_object` (`GUI_ObjectList.cpp:3070-3092`):
    /// when one volume remains its config moves to the object and is cleared;
    /// the remaining transform is folded into the instances.
    pub(crate) fn delete_volume(&mut self, object: usize, volume: usize) -> Result<(), SliceError> {
        let object_index = object;
        let object = self.objects.get_mut(object_index).ok_or_else(|| {
            SliceError::InvalidInput(format!("there is no object {object_index}"))
        })?;
        if volume >= object.volumes.len() {
            return Err(SliceError::InvalidInput(format!(
                "there is no volume {volume} of object {object_index}"
            )));
        }
        object.volumes.remove(volume);
        if object.volumes.len() != 1 {
            return Ok(());
        }
        let (region, other) = {
            let remaining = &mut object.volumes[0];
            let region = remaining.region_overrides.serialized_options()?;
            let other = std::mem::take(&mut remaining.other_options);
            remaining.region_overrides = RegionOptionOverrides::default();
            (region, other)
        };
        for (key, value) in region {
            object.set_option(&key, Some(&value))?;
        }
        for entry in other {
            if object.set_option(&entry.key, Some(&entry.value)).is_err() {
                object.config_edits.insert(entry.key, Some(entry.value));
            }
        }
        let remaining = &mut object.volumes[0];
        let transform = remaining.transform;
        for instance in object
            .instances
            .iter_mut()
            .chain(object.import_instances.iter_mut())
        {
            instance.transform = instance.transform.then(transform);
        }
        remaining.transform = Transform3d::IDENTITY;
        remaining.reset_live_mesh_preparation();
        Ok(())
    }
}
