//! The shared texture-displacement mesh run of Bake and the Normal preview
//! (`GLGizmoTextureDisplacement::queue_preview_job`, `TextureDisplacementPreviewJob.cpp`).

use super::super::PlaterSession;
use crate::SliceError;
use crate::texture_displacement::{
    BuildTextureDisplacementRequest, TextureBakeStats, TextureColorRequest,
    TextureDisplacementFacetsData, TextureDisplacementLayer, TextureDisplacementOptions,
    analyze_texture_detail, build_texture_displacement, height_texture_has_color, make_palette,
    make_palette_quantizer, texture_color_palette,
};
use std::cell::Cell;

pub(super) struct ComputedPart {
    pub part_id: u32,
    pub base_vertices: Vec<[f32; 3]>,
    pub base_triangles: Vec<[u32; 3]>,
    pub mesh: crate::texture_bake::IndexedTriangleSet,
    pub triangle_color: Vec<u8>,
    pub stats: TextureBakeStats,
}

pub(super) struct ComputedTexture {
    pub parts: Vec<ComputedPart>,
    pub palette: Vec<crate::texture_displacement::PrintableColor>,
    pub canceled: bool,
}

fn clear_lscm(layers: &mut [TextureDisplacementLayer]) {
    for layer in layers {
        layer.lscm_seam_edges.clear();
        layer.islands.clear();
        layer.island_groups.clear();
        layer.lscm_uv_overrides.clear();
    }
}

impl PlaterSession {
    fn texture_palette(
        &self,
        layers: &[TextureDisplacementLayer],
        options: &TextureDisplacementOptions,
    ) -> (
        Vec<crate::texture_displacement::PrintableColor>,
        Vec<crate::texture_displacement::PrintableColor>,
    ) {
        let slots = self.filament_slots().slots;
        let mut filaments = Vec::new();
        for slot in &slots {
            if slot.is_mixed {
                continue;
            }
            let Some(hex) = slot.colour.strip_prefix('#') else {
                continue;
            };
            if hex.len() < 6 {
                continue;
            }
            let channel = |i: usize| {
                u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16)
                    .ok()
                    .map(|v| v as f32 * (1.0 / 255.0))
            };
            if let (Some(r), Some(g), Some(b)) = (channel(0), channel(1), channel(2)) {
                filaments.push([r, g, b]);
            }
        }
        let any_color = layers
            .iter()
            .any(|layer| layer.color_enabled && !layer.empty() && height_texture_has_color(layer));
        if !any_color || filaments.is_empty() {
            return (Vec::new(), Vec::new());
        }
        let free_slots = (32i32 - slots.len() as i32).max(0);
        let palette = texture_color_palette(
            &filaments,
            layers,
            options.color_mix_enabled,
            options.color_mix_count,
            free_slots,
        );
        let pure = make_palette(&filaments, &[]);
        (palette, pure)
    }

    /// The Fast shader's printable palette and whether the active layer is flat-colour only
    /// (`GLGizmoTextureDisplacement::cached_palette` / `analyze_texture_detail`).
    pub fn texture_fast_palette(
        &self,
        object: u32,
    ) -> Result<(Vec<crate::texture_displacement::PrintableColor>, bool), SliceError> {
        let (layers, options) = self.project.texture_layers_and_options(object)?;
        let (palette, _) = self.texture_palette(&layers, &options);
        let pure_only = layers
            .iter()
            .find(|layer| layer.slot == options.active_slot)
            .is_some_and(|layer| !layer.empty() && analyze_texture_detail(layer).flat_colors);
        Ok((palette, pure_only))
    }

    /// One run for every painted part: Bake writes the result back, the Normal preview only shows it.
    pub(super) fn compute_texture_parts(
        &self,
        object: u32,
        options: &TextureDisplacementOptions,
        progress: &mut Option<&mut dyn FnMut(i32) -> bool>,
    ) -> Result<ComputedTexture, SliceError> {
        let painted = self.project.texture_painted_parts(object)?;
        if painted.is_empty() {
            return Ok(ComputedTexture {
                parts: Vec::new(),
                palette: Vec::new(),
                canceled: false,
            });
        }
        let all_parts = self.project.texture_object_parts(object)?;
        let owner = all_parts[0];
        let (layers, _) = self.project.texture_layers_and_options(object)?;
        let anchor = self.texture_volume_to_world(object, owner)?.translation();
        let mut bottoms = Vec::new();
        for &part in &all_parts {
            let entry = self.project.texture_part(object, part)?;
            let transform = self.texture_volume_to_world(object, part)?;
            let bbox = entry
                .mesh()
                .transformed_bounding_box(transform)
                .map(|(min, _)| min[2])
                .unwrap_or(0.0);
            bottoms.push((part, bbox));
        }
        let object_bottom = bottoms
            .iter()
            .map(|&(_, bottom)| bottom)
            .fold(f64::INFINITY, f64::min);
        let (palette, palette_pure) = self.texture_palette(&layers, options);
        let quantizer = make_palette_quantizer(&palette);
        let pure_quantizer = make_palette_quantizer(&palette_pure);
        let quantize = |rgb: [f32; 3]| quantizer.as_ref().map_or(-1, |q| q.quantize(rgb));
        let quantize_pure = |rgb: [f32; 3]| pure_quantizer.as_ref().map_or(-1, |q| q.quantize(rgb));
        let count = painted.len();
        let mut results = Vec::with_capacity(count);
        let mut canceled = false;
        for (index, &part) in painted.iter().enumerate() {
            let volume = self.project.texture_part(object, part)?;
            let base_mesh = crate::texture_bake::IndexedTriangleSet {
                vertices: volume
                    .mesh()
                    .vertices()
                    .iter()
                    .map(|p| [p.x as f32, p.y as f32, p.z as f32])
                    .collect(),
                indices: volume.mesh().triangles().to_vec(),
            };
            let facets = TextureDisplacementFacetsData {
                slots: volume.mesh().texture_displacement_facets.clone(),
            };
            let mut part_layers = layers.clone();
            if part != owner {
                clear_lscm(&mut part_layers);
            }
            let transform = self.texture_volume_to_world(object, part)?;
            let drop = bottoms
                .iter()
                .find(|&&(id, _)| id == part)
                .map_or(0.0, |&(_, bottom)| (bottom - object_bottom) as f32);
            let mut triangle_color = Vec::new();
            let mut stats = TextureBakeStats::default();
            let want_color = !palette.is_empty();
            let step_cancel = Cell::new(false);
            let mut callback = |percent: i32| -> bool {
                let overall = ((index * 100 + percent.max(0) as usize) / count) as i32;
                let keep = progress.as_deref_mut().is_none_or(|f| f(overall));
                step_cancel.set(step_cancel.get() || !keep);
                keep
            };
            let mut request = BuildTextureDisplacementRequest {
                mesh: &base_mesh,
                layers: &part_layers,
                facets: &facets,
                options,
                volume_to_world: &transform,
                resting_drop: drop,
                anchor: if all_parts.len() < 2 {
                    None
                } else {
                    Some(anchor)
                },
                color: want_color.then(|| TextureColorRequest {
                    quantize: &quantize,
                    quantize_pure: (!palette_pure.is_empty())
                        .then_some(&quantize_pure as &dyn Fn([f32; 3]) -> i32),
                    despeckle_passes: options.color_despeckle,
                    min_color_region_mm2: 0.5,
                    out_triangle: Some(&mut triangle_color),
                }),
                stats: Some(&mut stats),
                progress: Some(&mut callback),
            };
            let result = build_texture_displacement(&mut request);
            if step_cancel.get() {
                canceled = true;
                break;
            }
            results.push(ComputedPart {
                part_id: part,
                base_vertices: base_mesh.vertices,
                base_triangles: base_mesh.indices,
                mesh: result,
                triangle_color,
                stats,
            });
        }
        Ok(ComputedTexture {
            parts: results,
            palette,
            canceled,
        })
    }
}
