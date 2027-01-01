//! Texture-displacement layer actions on the project (`GLGizmoTextureDisplacement.cpp:4285-4399,
//! 5191-5295, 5425-5446, 7511`).

use super::object_id::ObjectIdCounter;
use super::{Project, ProjectObject, ProjectVolume, ProjectVolumeType};
use crate::SliceError;
use crate::project::texture_displacement::TextureDisplacement;
use crate::texture_displacement::LayerImage;
use crate::texture_displacement::{
    FacetsAnnotation, TextureDisplacementLayer, TextureDisplacementOptions,
};

impl Project {
    fn texture_volume_indices(&self, object_id: u32) -> Result<(usize, usize), SliceError> {
        let object_index = self
            .objects
            .iter()
            .position(|object| object.id() == object_id)
            .ok_or_else(|| SliceError::InvalidInput("No such object".into()))?;
        let volume_index = self.objects[object_index]
            .volumes
            .iter()
            .position(|volume| volume.volume_type() == ProjectVolumeType::ModelPart)
            .ok_or_else(|| SliceError::InvalidInput("No such model part".into()))?;
        Ok((object_index, volume_index))
    }

    fn texture_volume_mut(&mut self, object_id: u32) -> Result<&mut ProjectVolume, SliceError> {
        let (object_index, volume_index) = self.texture_volume_indices(object_id)?;
        Ok(&mut self.objects[object_index].volumes[volume_index])
    }

    fn native_texture_volume_id(&self, object_id: u32) -> Result<u32, SliceError> {
        let (object_index, volume_index) = self.texture_volume_indices(object_id)?;
        let ordinal: usize = self.objects[..object_index]
            .iter()
            .map(|object| object.volumes.len())
            .sum::<usize>()
            + volume_index;
        Ok(ObjectIdCounter::loaded_volume_id(&self.objects, ordinal))
    }

    pub(crate) fn texture_layers_and_options(
        &self,
        object_id: u32,
    ) -> Result<(Vec<TextureDisplacementLayer>, TextureDisplacementOptions), SliceError> {
        let (object_index, volume_index) = self.texture_volume_indices(object_id)?;
        let volume = &self.objects[object_index].volumes[volume_index];
        match volume.texture_displacement() {
            Some(texture) => Ok((texture.layers(), texture.options())),
            None => Ok((Vec::new(), TextureDisplacementOptions::default())),
        }
    }

    fn save_texture_layers(
        &mut self,
        object_id: u32,
        options: &TextureDisplacementOptions,
        layers: &[TextureDisplacementLayer],
    ) -> Result<(), SliceError> {
        let native_id = self.native_texture_volume_id(object_id)?;
        let volume = self.texture_volume_mut(object_id)?;
        if let Some(texture) = volume.texture_displacement_mut() {
            texture.replace(options, layers);
        } else {
            *volume.texture_displacement_mut() =
                Some(TextureDisplacement::new_typed(options, layers, native_id));
        }
        Ok(())
    }

    pub(crate) fn add_texture_layer(
        &mut self,
        object_id: u32,
        default_texture: Option<(String, String, Vec<u8>)>,
    ) -> Result<Option<&'static str>, SliceError> {
        let (mut layers, mut options) = self.texture_layers_and_options(object_id)?;
        let mut used = [false; 8];
        for layer in &layers {
            if (0..8).contains(&layer.slot) {
                used[layer.slot as usize] = true;
            }
        }
        let Some(free_slot) = used.iter().position(|&used| !used) else {
            return Err(SliceError::InvalidInput(
                "Maximum number of texture displacement layers reached.".into(),
            ));
        };
        let mut layer = TextureDisplacementLayer {
            slot: free_slot as i32,
            ..Default::default()
        };
        if let Some((name, path, image_data)) = default_texture {
            layer.name = name;
            layer.path = path;
            layer.image_data = Some(LayerImage::new(image_data));
        }
        layers.push(layer);
        options.active_slot = free_slot as i32;
        self.save_texture_layers(object_id, &options, &layers)?;
        Ok(Some("Add texture displacement layer"))
    }

    pub(crate) fn set_texture_layer_texture(
        &mut self,
        object_id: u32,
        slot: i32,
        (name, path, image_data): (String, String, Vec<u8>),
    ) -> Result<Option<&'static str>, SliceError> {
        let (mut layers, options) = self.texture_layers_and_options(object_id)?;
        let layer = layers
            .iter_mut()
            .find(|layer| layer.slot == slot)
            .ok_or_else(|| SliceError::InvalidInput("No such texture displacement layer".into()))?;
        layer.name = name;
        layer.path = path;
        layer.image_data = Some(LayerImage::new(image_data));
        self.save_texture_layers(object_id, &options, &layers)?;
        Ok(Some("Change texture displacement texture"))
    }

    pub(crate) fn remove_texture_layer(
        &mut self,
        object_id: u32,
        slot: i32,
    ) -> Result<Option<&'static str>, SliceError> {
        let (mut layers, mut options) = self.texture_layers_and_options(object_id)?;
        layers.retain(|layer| layer.slot != slot);
        if options.active_slot == slot {
            let mut remaining: Vec<i32> = layers.iter().map(|layer| layer.slot).collect();
            remaining.sort_unstable();
            let next = remaining
                .get(remaining.partition_point(|&value| value < slot))
                .or_else(|| remaining.last())
                .copied();
            if let Some(next) = next {
                options.active_slot = next;
            }
        }
        let (object_index, _) = self.texture_volume_indices(object_id)?;
        if (0..8).contains(&slot) {
            clear_texture_slot(&mut self.objects[object_index].volumes, slot as usize);
        }
        self.save_texture_layers(object_id, &options, &layers)?;
        Ok(Some("Remove texture displacement layer"))
    }

    fn swap_texture_slots(&mut self, object_id: u32, a: i32, b: i32) -> Result<(), SliceError> {
        let (mut layers, mut options) = self.texture_layers_and_options(object_id)?;
        if options.active_slot == a {
            options.active_slot = b;
        } else if options.active_slot == b {
            options.active_slot = a;
        }
        for layer in &mut layers {
            if layer.slot == a {
                layer.slot = b;
            } else if layer.slot == b {
                layer.slot = a;
            }
        }
        let (object_index, _) = self.texture_volume_indices(object_id)?;
        for volume in &mut self.objects[object_index].volumes {
            if volume.volume_type() == ProjectVolumeType::ModelPart {
                let facets = &mut volume.mesh_mut().texture_displacement_facets;
                let (ai, bi) = (a as usize, b as usize);
                let tmp = facets[ai].clone();
                facets[ai] = facets[bi].clone();
                facets[bi] = tmp;
            }
        }
        self.save_texture_layers(object_id, &options, &layers)
    }

    pub(crate) fn move_texture_layer(
        &mut self,
        object_id: u32,
        slot: i32,
        to_index: i32,
    ) -> Result<Option<&'static str>, SliceError> {
        let (layers, _) = self.texture_layers_and_options(object_id)?;
        let mut slots: Vec<i32> = layers.iter().map(|layer| layer.slot).collect();
        slots.sort_unstable();
        let Some(from) = slots.iter().position(|&value| value == slot) else {
            return Ok(None);
        };
        let to = if to_index > from as i32 {
            to_index - 1
        } else {
            to_index
        }
        .clamp(0, slots.len() as i32 - 1) as usize;
        if to == from {
            return Ok(None);
        }
        let step = if to > from { 1 } else { -1 };
        let mut index = from;
        while index != to {
            let next = (index as i32 + step) as usize;
            self.swap_texture_slots(object_id, slots[index], slots[next])?;
            index = next;
        }
        Ok(Some("Reorder texture displacement layers"))
    }

    pub(crate) fn set_texture_layer_settings(
        &mut self,
        object_id: u32,
        layer: TextureDisplacementLayer,
    ) -> Result<Option<&'static str>, SliceError> {
        let (mut layers, options) = self.texture_layers_and_options(object_id)?;
        let target = layers
            .iter_mut()
            .find(|existing| existing.slot == layer.slot)
            .ok_or_else(|| SliceError::InvalidInput("No such texture displacement layer".into()))?;
        *target = layer;
        self.save_texture_layers(object_id, &options, &layers)?;
        Ok(None)
    }

    pub(crate) fn set_texture_options(
        &mut self,
        object_id: u32,
        options: TextureDisplacementOptions,
    ) -> Result<Option<&'static str>, SliceError> {
        let (layers, _) = self.texture_layers_and_options(object_id)?;
        self.save_texture_layers(object_id, &options, &layers)?;
        Ok(None)
    }

    pub(crate) fn select_whole_model_texture(
        &mut self,
        object_id: u32,
        slot: u8,
    ) -> Result<Option<&'static str>, SliceError> {
        if slot >= 8 {
            return Err(SliceError::InvalidInput(
                "Texture slot is out of range".into(),
            ));
        }
        let (object_index, _) = self.texture_volume_indices(object_id)?;
        for volume in &mut self.objects[object_index].volumes {
            if volume.volume_type() == ProjectVolumeType::ModelPart {
                let count = volume.mesh().triangles().len();
                let states = vec![1u8; count];
                volume.mesh_mut().texture_displacement_facets[slot as usize] =
                    FacetsAnnotation::from_states(&states);
            }
        }
        Ok(Some("Select whole model for texture displacement"))
    }

    pub(crate) fn erase_whole_model_texture(
        &mut self,
        object_id: u32,
        slot: u8,
    ) -> Result<Option<&'static str>, SliceError> {
        if slot >= 8 {
            return Err(SliceError::InvalidInput(
                "Texture slot is out of range".into(),
            ));
        }
        let (object_index, _) = self.texture_volume_indices(object_id)?;
        for volume in &mut self.objects[object_index].volumes {
            if volume.volume_type() == ProjectVolumeType::ModelPart {
                volume.mesh_mut().texture_displacement_facets[slot as usize] =
                    FacetsAnnotation::default();
            }
        }
        Ok(Some("Reset texture displacement selection"))
    }

    pub(crate) fn texture_painted_parts(&self, object_id: u32) -> Result<Vec<u32>, SliceError> {
        let object_index = self
            .objects
            .iter()
            .position(|object| object.id() == object_id)
            .ok_or_else(|| SliceError::InvalidInput("No such object".into()))?;
        Ok(self.objects[object_index]
            .volumes
            .iter()
            .filter(|volume| {
                volume.volume_type() == ProjectVolumeType::ModelPart
                    && volume
                        .mesh()
                        .texture_displacement_facets
                        .iter()
                        .any(|annotation| !annotation.mapping.is_empty())
            })
            .map(|volume| volume.id())
            .collect())
    }

    pub(crate) fn texture_object_parts(&self, object_id: u32) -> Result<Vec<u32>, SliceError> {
        let object_index = self
            .objects
            .iter()
            .position(|object| object.id() == object_id)
            .ok_or_else(|| SliceError::InvalidInput("No such object".into()))?;
        Ok(self.objects[object_index]
            .volumes
            .iter()
            .filter(|volume| volume.volume_type() == ProjectVolumeType::ModelPart)
            .map(|volume| volume.id())
            .collect())
    }

    pub(crate) fn texture_part(
        &self,
        object_id: u32,
        part_id: u32,
    ) -> Result<&ProjectVolume, SliceError> {
        self.objects
            .iter()
            .find(|object| object.id() == object_id)
            .and_then(|object| object.volumes.iter().find(|volume| volume.id() == part_id))
            .ok_or_else(|| SliceError::InvalidInput("No such model part".into()))
    }

    pub(crate) fn texture_part_mut(
        &mut self,
        object_id: u32,
        part_id: u32,
    ) -> Result<&mut ProjectVolume, SliceError> {
        self.objects
            .iter_mut()
            .find(|object| object.id() == object_id)
            .and_then(|object| {
                object
                    .volumes
                    .iter_mut()
                    .find(|volume| volume.id() == part_id)
            })
            .ok_or_else(|| SliceError::InvalidInput("No such model part".into()))
    }

    pub(crate) fn texture_object(&self, object_id: u32) -> Result<&ProjectObject, SliceError> {
        self.objects
            .iter()
            .find(|object| object.id() == object_id)
            .ok_or_else(|| SliceError::InvalidInput("No such object".into()))
    }
}

fn clear_texture_slot(volumes: &mut [ProjectVolume], slot: usize) {
    for volume in volumes
        .iter_mut()
        .filter(|volume| volume.volume_type() == ProjectVolumeType::ModelPart)
    {
        volume.mesh_mut().texture_displacement_facets[slot] = FacetsAnnotation::default();
    }
}

impl crate::project::Project {
    pub(crate) fn capture_texture_view_projection(
        &mut self,
        target: crate::TextureTarget,
        world_right: [f32; 3],
        world_up: [f32; 3],
        set_method: bool,
    ) -> Result<(), SliceError> {
        let object_id = target.object;
        let (mut layers, options) = self.texture_layers_and_options(object_id)?;
        let layer = layers
            .iter_mut()
            .find(|layer| layer.slot == i32::from(target.slot))
            .ok_or_else(|| SliceError::InvalidInput("No such texture displacement layer".into()))?;
        let owner = self.texture_object_parts(object_id)?[0];
        let entry = self.texture_object(object_id)?;
        let volume = entry
            .volumes()
            .iter()
            .find(|volume| volume.id() == owner)
            .ok_or_else(|| SliceError::InvalidInput("No such model part".into()))?;
        let instance = entry
            .instances()
            .get(target.instance)
            .ok_or_else(|| SliceError::InvalidInput("No such instance".into()))?;
        let transform = crate::texture_displacement::texture_displacement_volume_to_world(
            &volume.transform(),
            Some(&instance.transform()),
        );
        let inverse = transform.try_inverse_affine();
        let local = |axis: [f32; 3], fallback: [f32; 3]| -> [f32; 3] {
            let Some(inverse) = inverse else {
                return fallback;
            };
            let v = inverse.transform_vector([
                f64::from(axis[0]),
                f64::from(axis[1]),
                f64::from(axis[2]),
            ]);
            let norm = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
            if norm > 1e-9 {
                [
                    (v[0] / norm) as f32,
                    (v[1] / norm) as f32,
                    (v[2] / norm) as f32,
                ]
            } else {
                fallback
            }
        };
        layer.view_project_right = local(world_right, [1.0, 0.0, 0.0]);
        layer.view_project_up = local(world_up, [0.0, 1.0, 0.0]);
        if set_method {
            layer.projection_method =
                crate::texture_displacement::TextureProjectionMethod::ViewProjected;
        }
        self.save_texture_layers(object_id, &options, &layers)
    }
}
