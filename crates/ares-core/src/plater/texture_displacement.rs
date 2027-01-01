//! Texture-displacement tool session: layer actions and texture-slot painting
//! (`GLGizmoTextureDisplacement.cpp:660-666, 4285-4399, 5191-5295, 5425-5446, 7511`).

use super::PlaterSession;
use crate::SliceError;

mod bake;
pub use bake::TextureBakeOutcome;
mod compute;
mod preview;
pub use preview::{TexturePreviewOutcome, TexturePreviewPart, TexturePreviewRun};
mod paint;
mod queries;
pub use queries::TextureDisplacementBakeVolume;

#[derive(Clone, Debug)]
pub struct TextureLibraryEntry {
    pub name: String,
    pub path: String,
    pub image_data: Vec<u8>,
}

impl PlaterSession {
    pub fn texture_paint_snapshot_name(erasing: bool) -> &'static str {
        if erasing {
            "Erase texture displacement paint"
        } else {
            "Paint texture displacement"
        }
    }

    pub fn add_texture_layer(
        &mut self,
        object: u32,
        default_texture: Option<TextureLibraryEntry>,
    ) -> Result<Option<&'static str>, SliceError> {
        self.project.add_texture_layer(
            object,
            default_texture.map(|entry| (entry.name, entry.path, entry.image_data)),
        )
    }

    pub fn set_layer_texture(
        &mut self,
        object: u32,
        slot: i32,
        entry: TextureLibraryEntry,
    ) -> Result<Option<&'static str>, SliceError> {
        self.project.set_texture_layer_texture(
            object,
            slot,
            (entry.name, entry.path, entry.image_data),
        )
    }

    pub fn import_custom_texture(
        &mut self,
        object: u32,
        slot: i32,
        image: (String, String, Vec<u8>),
    ) -> Result<Option<&'static str>, SliceError> {
        self.project.set_texture_layer_texture(object, slot, image)
    }

    pub fn capture_texture_view_projection(
        &mut self,
        object: u32,
        instance: usize,
        slot: i32,
        world_right: [f32; 3],
        world_up: [f32; 3],
        set_method: bool,
    ) -> Result<(), SliceError> {
        self.project.capture_texture_view_projection(
            object,
            instance,
            slot,
            world_right,
            world_up,
            set_method,
        )
    }

    pub fn select_texture_visible_faces(
        &mut self,
        object: u32,
        instance: usize,
        slot: u8,
        eye: [f64; 3],
        forward: [f64; 3],
        ortho: bool,
    ) -> Result<(), SliceError> {
        let visible = self
            .project
            .select_texture_visible_faces(object, instance, slot, eye, forward, ortho)?;
        if visible == 0 {
            return Err(SliceError::InvalidInput(
                "Nothing is visible from this angle - turn the model to face the part you want to project onto.".into(),
            ));
        }
        Ok(())
    }

    pub fn remove_texture_layer(
        &mut self,
        object: u32,
        slot: i32,
    ) -> Result<Option<&'static str>, SliceError> {
        self.texture_paint_selectors
            .retain(|&(id, _, selector_slot), _| id != object || selector_slot as i32 != slot);
        self.project.remove_texture_layer(object, slot)
    }

    pub fn move_texture_layer(
        &mut self,
        object: u32,
        slot: i32,
        to_index: i32,
    ) -> Result<Option<&'static str>, SliceError> {
        let result = self.project.move_texture_layer(object, slot, to_index)?;
        if result.is_some() {
            self.texture_paint_selectors
                .retain(|&(id, _, _), _| id != object);
        }
        Ok(result)
    }

    pub fn set_texture_layer_settings(
        &mut self,
        object: u32,
        layer: crate::texture_displacement::TextureDisplacementLayer,
    ) -> Result<Option<&'static str>, SliceError> {
        self.project.set_texture_layer_settings(object, layer)
    }

    pub fn set_texture_options(
        &mut self,
        object: u32,
        options: crate::texture_displacement::TextureDisplacementOptions,
    ) -> Result<Option<&'static str>, SliceError> {
        self.project.set_texture_options(object, options)
    }

    pub fn select_whole_model_texture(
        &mut self,
        object: u32,
        slot: u8,
    ) -> Result<Option<&'static str>, SliceError> {
        self.texture_paint_selectors
            .retain(|&(id, _, selector_slot), _| id != object || selector_slot != slot);
        self.project.select_whole_model_texture(object, slot)
    }

    pub fn erase_whole_model_texture(
        &mut self,
        object: u32,
        slot: u8,
    ) -> Result<Option<&'static str>, SliceError> {
        self.texture_paint_selectors
            .retain(|&(id, _, selector_slot), _| id != object || selector_slot != slot);
        self.project.erase_whole_model_texture(object, slot)
    }

    pub fn close_texture_paint(&mut self, object: u32, slot: u8) {
        self.texture_paint_selectors
            .retain(|&(id, _, selector_slot), _| id != object || selector_slot != slot);
    }

    pub fn texture_layers_and_options(
        &self,
        object: u32,
    ) -> Result<
        (
            Vec<crate::texture_displacement::TextureDisplacementLayer>,
            crate::texture_displacement::TextureDisplacementOptions,
        ),
        SliceError,
    > {
        self.project.texture_layers_and_options(object)
    }
}
