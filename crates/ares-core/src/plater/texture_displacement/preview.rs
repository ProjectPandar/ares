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

#[cfg(test)]
mod tests {
    use crate::PlaterSession;
    use crate::texture_displacement::{
        TextureDisplacementFacetsData, TextureDisplacementLayer, TextureDisplacementOptions,
        Transform3d,
    };
    use std::path::PathBuf;
    use std::process::Command;

    const FIXTURES: &[(&str, &[u8])] = &[
        (
            "one-part",
            include_bytes!(
                "../../../../../tests/parity/saved-texture-displacement/window-bake/one-part-input.3mf"
            ),
        ),
        (
            "two-parts",
            include_bytes!(
                "../../../../../tests/parity/saved-texture-displacement/window-bake/two-parts-input.3mf"
            ),
        ),
        (
            "new-mixed-filaments",
            include_bytes!(
                "../../../../../tests/parity/saved-texture-displacement/window-bake/new-mixed-filaments-input.3mf"
            ),
        ),
    ];

    fn push_u32(out: &mut Vec<u8>, value: u32) {
        out.extend_from_slice(&value.to_le_bytes());
    }
    fn push_i32(out: &mut Vec<u8>, value: i32) {
        out.extend_from_slice(&value.to_le_bytes());
    }
    fn push_f32(out: &mut Vec<u8>, value: f32) {
        out.extend_from_slice(&value.to_le_bytes());
    }
    fn push_matrix(out: &mut Vec<u8>, matrix: &Transform3d) {
        let v = matrix.to_column_major();
        for row in 0..4 {
            for column in 0..4 {
                out.extend_from_slice(&v[column * 4 + row].to_le_bytes());
            }
        }
    }
    fn write_layer(out: &mut Vec<u8>, layer: &TextureDisplacementLayer) {
        let png = layer.image_data.as_ref().expect("layer image");
        push_u32(out, png.len() as u32);
        out.extend_from_slice(png);
        push_i32(out, layer.slot);
        push_f32(out, layer.depth_mm);
        push_f32(out, layer.midlevel);
        push_u32(out, u32::from(layer.invert));
        push_f32(out, layer.tiling_scale);
        push_f32(out, layer.rotation_deg);
        push_f32(out, layer.offset[0]);
        push_f32(out, layer.offset[1]);
        push_u32(out, u32::from(layer.tile_enabled));
        push_u32(out, layer.tile_method as u32);
        push_u32(out, layer.projection_method as u32);
        for v in layer.view_project_right {
            push_f32(out, v);
        }
        for v in layer.view_project_up {
            push_f32(out, v);
        }
        push_u32(out, u32::from(layer.view_project_projective));
        for m in layer.view_project_matrix {
            push_f32(out, m);
        }
        push_u32(out, layer.blend_mode as u32);
        push_u32(out, u32::from(layer.color_enabled));
        push_f32(out, layer.smoothing);
        push_f32(out, layer.preview_adjust.brightness);
        push_f32(out, layer.preview_adjust.contrast);
        push_f32(out, layer.preview_adjust.sharpness);
        push_f32(out, layer.preview_adjust.blur);
        push_f32(out, layer.preview_adjust.hue_deg);
    }
    fn probe_input(
        mesh: &crate::texture_bake::IndexedTriangleSet,
        facets: &TextureDisplacementFacetsData,
        layers: &[TextureDisplacementLayer],
        options: &TextureDisplacementOptions,
        volume_to_world: &Transform3d,
        anchor: [f64; 3],
        resting_drop: f32,
    ) -> Vec<u8> {
        let mut out = Vec::new();
        push_u32(&mut out, mesh.vertices.len() as u32);
        for v in &mesh.vertices {
            for x in v {
                push_f32(&mut out, *x);
            }
        }
        push_u32(&mut out, mesh.indices.len() as u32);
        for t in &mesh.indices {
            for x in t {
                push_u32(&mut out, *x);
            }
        }
        for slot in &facets.slots {
            let entries: Vec<(u32, String)> = (0..mesh.indices.len())
                .filter_map(|t| slot.triangle_as_string(t).map(|s| (t as u32, s)))
                .collect();
            push_u32(&mut out, entries.len() as u32);
            for (triangle, text) in entries {
                push_u32(&mut out, triangle);
                push_u32(&mut out, text.len() as u32);
                out.extend_from_slice(text.as_bytes());
            }
        }
        push_u32(&mut out, layers.len() as u32);
        for layer in layers {
            write_layer(&mut out, layer);
        }
        push_u32(&mut out, u32::from(options.v2_regularize));
        push_u32(&mut out, u32::from(options.v2_relocate));
        push_u32(&mut out, u32::from(options.v2_flip_edges));
        push_f32(&mut out, options.v2_refine_mm);
        push_i32(&mut out, options.v2_max_triangles_k);
        push_f32(&mut out, resting_drop);
        push_matrix(&mut out, volume_to_world);
        push_u32(&mut out, 1);
        for v in anchor {
            out.extend_from_slice(&v.to_le_bytes());
        }
        out
    }

    #[test]
    fn window_preview_meshes_match_oracle() {
        let Some(probe) = std::env::var_os("ARES_TEXTURE_BAKE_BIN").map(PathBuf::from) else {
            return;
        };
        for &(case, input) in FIXTURES {
            let session = PlaterSession::load(input.to_vec()).unwrap();
            let object = session.project().objects()[0].id();
            let preview = session.preview_texture_displacement(object, None).unwrap();
            assert!(!preview.canceled, "{case}: preview canceled");
            assert_eq!(
                preview.parts.len(),
                if case == "two-parts" { 2 } else { 1 },
                "{case}"
            );
            for part in &preview.parts {
                let volume = session
                    .texture_displacement_bake_volume(object, part.volume_id)
                    .unwrap();
                let mut options = volume.options;
                if options.pipeline_v2 {
                    options.v2_max_triangles_k = 0;
                }
                let encoded = probe_input(
                    &volume.base_mesh,
                    &volume.facets,
                    &volume.layers,
                    &options,
                    &volume.volume_to_world,
                    volume.texture_anchor,
                    volume.resting_drop,
                );
                let dir = tempfile::Builder::new()
                    .prefix("window-preview-")
                    .tempdir()
                    .unwrap();
                let in_path = dir.path().join("in.raw");
                let out_path = dir.path().join("out.raw");
                std::fs::write(&in_path, encoded).unwrap();
                let output = Command::new(&probe)
                    .arg("s4_build")
                    .arg(&in_path)
                    .arg(&out_path)
                    .output()
                    .unwrap();
                assert!(output.status.success(), "{case}: probe failed {output:?}");
                let expected = std::fs::read(&out_path).unwrap();
                let vertex_count = u32::from_le_bytes(expected[0..4].try_into().unwrap()) as usize;
                let vertices_end = 4 + vertex_count * 12;
                let vertices: Vec<f32> = part.vertices.iter().flatten().copied().collect();
                let mut actual_vertices = Vec::new();
                push_u32(&mut actual_vertices, vertex_count as u32);
                for v in &vertices {
                    push_f32(&mut actual_vertices, *v);
                }
                assert_eq!(
                    actual_vertices,
                    expected[..vertices_end],
                    "{case}: preview part {} vertices differ",
                    part.volume_id
                );
                let index_count = u32::from_le_bytes(
                    expected[vertices_end..vertices_end + 4].try_into().unwrap(),
                ) as usize;
                let mut oracle_indices = Vec::with_capacity(index_count);
                for chunk in expected[vertices_end + 4..].chunks_exact(12) {
                    oracle_indices.push([
                        u32::from_le_bytes(chunk[0..4].try_into().unwrap()),
                        u32::from_le_bytes(chunk[4..8].try_into().unwrap()),
                        u32::from_le_bytes(chunk[8..12].try_into().unwrap()),
                    ]);
                }
                let mut actual_indices = part.indices.clone();
                if part.runs.is_empty() {
                    assert_eq!(
                        actual_indices, oracle_indices,
                        "{case}: preview part {} indices differ",
                        part.volume_id
                    );
                } else {
                    actual_indices.sort_unstable();
                    oracle_indices.sort_unstable();
                    assert_eq!(
                        actual_indices, oracle_indices,
                        "{case}: preview part {} triangles differ",
                        part.volume_id
                    );
                }
            }
        }
    }
}
