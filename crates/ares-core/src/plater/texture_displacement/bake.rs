//! Texture-displacement bake job in the session (`TextureDisplacementBakeJob.cpp`, `GLGizmoTextureDisplacement.cpp:6647-6686`).

use super::super::PlaterSession;
use super::super::physical_slots::FilamentSlotEdit;
use crate::texture_displacement::{
    BuildTextureDisplacementRequest, TextureBakeStats, TextureColorRequest,
    TextureDisplacementFacetsData, TextureDisplacementLayer, TextureDisplacementOptions,
    Transform3d, build_texture_displacement, height_texture_has_color, make_palette,
    make_palette_quantizer, texture_color_palette, texture_displacement_bake_frame,
    texture_displacement_volume_to_world,
};
use crate::{Point3d, ProjectMesh, SliceError};
use std::cell::Cell;

mod helpers;
use helpers::{
    clear_baked_texture_masks, clear_lscm, copy_rebuilt_paint, dominant_filament, mark_used,
    merge_baked_colors,
};

#[derive(Clone, Debug, Default)]
pub struct TextureBakeOutcome {
    pub undo_name: &'static str,
    pub committed_parts: usize,
    pub canceled: bool,
    pub stats: Vec<TextureBakeStats>,
    pub refined: usize,
    pub budget: usize,
    pub budget_limited: bool,
}

struct PartResult {
    part_id: u32,
    base_vertices: Vec<[f32; 3]>,
    base_triangles: Vec<[u32; 3]>,
    mesh: crate::texture_bake::IndexedTriangleSet,
    triangle_color: Vec<u8>,
    stats: TextureBakeStats,
}

impl PlaterSession {
    pub(super) fn texture_volume_to_world(
        &self,
        object: u32,
        part: u32,
    ) -> Result<Transform3d, SliceError> {
        let entry = self.project.texture_object(object)?;
        let volume = entry
            .volumes()
            .iter()
            .find(|volume| volume.id() == part)
            .ok_or_else(|| SliceError::InvalidInput("No such model part".into()))?;
        let instance = entry
            .instances()
            .first()
            .ok_or_else(|| SliceError::InvalidInput("No such instance".into()))?
            .transform();
        Ok(texture_displacement_volume_to_world(
            &volume.transform(),
            Some(&instance),
        ))
    }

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

    fn ensure_mixed_slot(
        &mut self,
        palette: &[crate::texture_displacement::PrintableColor],
        used: &[u8],
    ) -> Result<Vec<i32>, SliceError> {
        let mut out = vec![-1i32; palette.len()];
        let slots = self.filament_slots().slots;
        for (index, entry) in palette.iter().enumerate() {
            if !entry.is_mix() {
                out[index] = entry.a;
                continue;
            }
            if !used.get(index + 1).is_some_and(|&value| value != 0) {
                continue;
            }
            let components = [entry.a + 1, entry.b + 1];
            let ratios = [entry.a_percent(), 100 - entry.a_percent()];
            if let Some((slot_index, _)) = slots.iter().enumerate().find(|(_, slot)| {
                slot.is_mixed
                    && !slot.mixed_gradient
                    && slot.components == components
                    && slot.percentages == ratios
            }) {
                out[index] = slot_index as i32 + 1;
                continue;
            }
            if slots.len() >= 32 {
                out[index] = dominant_filament(entry);
                continue;
            }
            let updated =
                self.edit_filament_slots(FilamentSlotEdit::AddMixed { components, ratios })?;
            let added = updated.slots.len() as i32;
            out[index] = added;
        }
        Ok(out)
    }

    /// Bake every painted part of `object` (`GLGizmoTextureDisplacement::bake`); all or nothing on cancel.
    pub fn bake_texture_displacement(
        &mut self,
        object: u32,
        progress: Option<&mut dyn FnMut(i32) -> bool>,
    ) -> Result<TextureBakeOutcome, SliceError> {
        let painted = self.project.texture_painted_parts(object)?;
        if painted.is_empty() {
            return Err(SliceError::InvalidInput(
                "Nothing is painted, there is nothing to bake.".into(),
            ));
        }
        let all_parts = self.project.texture_object_parts(object)?;
        let owner = all_parts[0];
        let (layers, options) = self.project.texture_layers_and_options(object)?;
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
        let (palette, palette_pure) = self.texture_palette(&layers, &options);
        let quantizer = make_palette_quantizer(&palette);
        let pure_quantizer = make_palette_quantizer(&palette_pure);
        let quantize = |rgb: [f32; 3]| quantizer.as_ref().map_or(-1, |q| q.quantize(rgb));
        let quantize_pure = |rgb: [f32; 3]| pure_quantizer.as_ref().map_or(-1, |q| q.quantize(rgb));
        let count = painted.len();
        let mut results = Vec::with_capacity(count);
        let mut canceled = false;
        let mut progress = progress;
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
            let frame = if all_parts.len() < 2 {
                Transform3d::IDENTITY
            } else {
                texture_displacement_bake_frame(&transform, Some(anchor))
            };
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
                options: &options,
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
            let _ = frame;
            let result = build_texture_displacement(&mut request);
            if step_cancel.get() {
                canceled = true;
                break;
            }
            results.push(PartResult {
                part_id: part,
                base_vertices: base_mesh.vertices,
                base_triangles: base_mesh.indices,
                mesh: result,
                triangle_color,
                stats,
            });
        }
        if canceled {
            return Ok(TextureBakeOutcome {
                undo_name: "Bake texture displacement",
                canceled: true,
                ..Default::default()
            });
        }
        let moved: Vec<usize> = results
            .iter()
            .enumerate()
            .filter(|(_, result)| {
                let base = &result.base_vertices;
                let out = &result.mesh.vertices;
                result.mesh.indices.len() != result.base_triangles.len()
                    || out.len() != base.len()
                    || out.iter().zip(base).any(|(a, b)| {
                        (a[0] - b[0])
                            .abs()
                            .max((a[1] - b[1]).abs())
                            .max((a[2] - b[2]).abs())
                            >= 1e-5
                    })
            })
            .map(|(index, _)| index)
            .collect();
        if moved.is_empty() {
            return Err(SliceError::InvalidInput(
                "The bake produced no displacement, so nothing was changed and the paint was kept. Check that the painted layer has a texture and a non-zero depth.".into(),
            ));
        }
        let mut used = vec![0u8; palette.len() + 1];
        for &index in &moved {
            mark_used(&mut used, &results[index].triangle_color);
        }
        let filament_of = if palette.is_empty() {
            Vec::new()
        } else {
            self.ensure_mixed_slot(&palette, &used)?
        };
        let mut stats = Vec::new();
        let mut refined = 0usize;
        let mut budget = 0usize;
        let mut budget_limited = false;
        for &index in &moved {
            let result = &results[index];
            let entry = self.project.texture_part_mut(object, result.part_id)?;
            let mut new_mesh = ProjectMesh::new(
                result
                    .mesh
                    .vertices
                    .iter()
                    .map(|v| Point3d::new(f64::from(v[0]), f64::from(v[1]), f64::from(v[2])))
                    .collect(),
                result.mesh.indices.clone(),
                Vec::new(),
            );
            let topology_changed =
                options.pipeline_v2 || result.mesh.indices.len() != result.base_triangles.len();
            if !topology_changed {
                new_mesh.supported_facets = entry.mesh().supported_facets.clone();
                new_mesh.seam_facets = entry.mesh().seam_facets.clone();
                new_mesh.mmu_segmentation_facets = entry.mesh().mmu_segmentation_facets.clone();
                new_mesh.fuzzy_skin_facets = entry.mesh().fuzzy_skin_facets.clone();
            } else {
                copy_rebuilt_paint(entry, result, &mut new_mesh);
            }
            if !result.triangle_color.is_empty()
                && result.triangle_color.len() == result.mesh.indices.len()
            {
                merge_baked_colors(&mut new_mesh, &result.triangle_color, &filament_of);
            }
            clear_baked_texture_masks(&mut new_mesh, &layers, topology_changed);
            entry.set_baked_mesh(new_mesh);
            stats.push(result.stats);
            if result.stats.budget_limited {
                refined += result.stats.triangles_refined;
                budget += result.stats.triangles_budget;
                budget_limited = true;
            }
        }
        if let Some(progress) = progress {
            progress(100);
        }
        Ok(TextureBakeOutcome {
            undo_name: "Bake texture displacement",
            committed_parts: moved.len(),
            canceled: false,
            stats,
            refined,
            budget,
            budget_limited,
        })
    }
}
