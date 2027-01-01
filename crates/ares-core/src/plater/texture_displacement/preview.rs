//! The Normal preview's mesh result: the shared run, returned without touching the project
//! (`GLGizmoTextureDisplacement::queue_preview_job`, `TextureDisplacementPreviewJob.cpp`).

use super::super::PlaterSession;
use crate::SliceError;

#[derive(Clone, Debug)]
pub struct TexturePreviewPart {
    pub volume_id: u32,
    pub vertices: Vec<[f32; 3]>,
    pub indices: Vec<[u32; 3]>,
    /// Palette entry per triangle (index + 1; 0 means no colour from the texture).
    pub triangle_color: Vec<u8>,
}

#[derive(Clone, Debug, Default)]
pub struct TexturePreviewOutcome {
    pub parts: Vec<TexturePreviewPart>,
    pub palette: Vec<[f32; 3]>,
    pub canceled: bool,
}

impl PlaterSession {
    /// The displaced meshes of every painted part, never written back to the model.
    pub fn preview_texture_displacement(
        &self,
        object: u32,
        progress: Option<&mut dyn FnMut(i32) -> bool>,
    ) -> Result<TexturePreviewOutcome, SliceError> {
        let mut progress = progress;
        let computed = self.compute_texture_parts(object, &mut progress)?;
        let palette = computed.palette.iter().map(|entry| entry.rgb).collect();
        let parts = computed
            .parts
            .into_iter()
            .filter(|part| !part.mesh.indices.is_empty())
            .map(|part| TexturePreviewPart {
                volume_id: part.part_id,
                vertices: part.mesh.vertices,
                indices: part.mesh.indices,
                triangle_color: part.triangle_color,
            })
            .collect();
        Ok(TexturePreviewOutcome {
            parts,
            palette,
            canceled: computed.canceled,
        })
    }
}
