//! The Normal preview's mesh result: the shared run, returned without touching the project
//! (`GLGizmoTextureDisplacement::queue_preview_job`, `TextureDisplacementPreviewJob.cpp`).

use super::super::PlaterSession;
use crate::SliceError;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TexturePreviewRun {
    /// Palette entry: 0 is the unpainted neutral colour, `entry` uses palette[entry - 1].
    pub entry: u32,
    /// First triangle of this run in the sorted index buffer.
    pub start: u32,
    /// Triangle count of this run.
    pub count: u32,
}

#[derive(Clone, Debug)]
pub struct TexturePreviewPart {
    pub volume_id: u32,
    pub vertices: Vec<[f32; 3]>,
    /// Triangles sorted by palette entry, with the runs in the same order.
    pub indices: Vec<[u32; 3]>,
    pub runs: Vec<TexturePreviewRun>,
}

/// `GLGizmoTextureDisplacement::group_preview_by_color` (`:2470-2498`): triangles grouped by
/// palette entry 0 (neutral) then 1..=palette, preserving each group's original order.
fn group_by_color(
    indices: &mut Vec<[u32; 3]>,
    color: &[u8],
    palette_len: usize,
) -> Vec<TexturePreviewRun> {
    if color.len() != indices.len() || palette_len == 0 {
        return Vec::new();
    }
    let mut sorted = Vec::with_capacity(indices.len());
    let mut runs = Vec::new();
    for want in 0..=palette_len {
        let first = sorted.len();
        for (index, &entry) in color.iter().enumerate() {
            if usize::from(entry) == want {
                sorted.push(indices[index]);
            }
        }
        if sorted.len() > first {
            runs.push(TexturePreviewRun {
                entry: want as u32,
                start: first as u32,
                count: (sorted.len() - first) as u32,
            });
        }
    }
    *indices = sorted;
    runs
}

#[derive(Clone, Debug, Default)]
pub struct TexturePreviewOutcome {
    pub parts: Vec<TexturePreviewPart>,
    pub palette: Vec<[f32; 3]>,
    pub canceled: bool,
}

impl PlaterSession {
    /// The displaced meshes of every painted part, never written back to the model.
    /// The preview runs the bake's full resolution: `v2_max_triangles_k = 0` for v2
    /// (`GLGizmoTextureDisplacement.cpp:2525-2527`).
    pub fn preview_texture_displacement(
        &self,
        object: u32,
        progress: Option<&mut dyn FnMut(i32) -> bool>,
    ) -> Result<TexturePreviewOutcome, SliceError> {
        let (_, mut options) = self.project.texture_layers_and_options(object)?;
        if options.pipeline_v2 {
            options.v2_max_triangles_k = 0;
        }
        let mut progress = progress;
        let computed = self.compute_texture_parts(object, &options, &mut progress)?;
        let palette: Vec<[f32; 3]> = computed.palette.iter().map(|entry| entry.rgb).collect();
        let palette_len = palette.len();
        let parts = computed
            .parts
            .into_iter()
            .filter(|part| !part.mesh.indices.is_empty())
            .map(|part| {
                let mut indices = part.mesh.indices;
                let runs = group_by_color(&mut indices, &part.triangle_color, palette_len);
                TexturePreviewPart {
                    volume_id: part.part_id,
                    vertices: part.mesh.vertices,
                    indices,
                    runs,
                }
            })
            .collect();
        Ok(TexturePreviewOutcome {
            parts,
            palette,
            canceled: computed.canceled,
        })
    }
}
