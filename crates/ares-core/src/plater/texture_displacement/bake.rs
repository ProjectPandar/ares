//! Texture-displacement bake job in the session (`TextureDisplacementBakeJob.cpp`, `GLGizmoTextureDisplacement.cpp:6647-6686`).

use super::super::PlaterSession;
use super::super::physical_slots::FilamentSlotEdit;
use crate::texture_displacement::{
    TextureBakeStats, Transform3d, texture_displacement_volume_to_world,
};
use crate::{Point3d, ProjectMesh, SliceError};

mod helpers;
use helpers::{
    clear_baked_texture_masks, copy_rebuilt_paint, dominant_filament, mark_used, merge_baked_colors,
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
                out[index] = slot_index as i32;
                continue;
            }
            if slots.len() >= 32 {
                out[index] = dominant_filament(entry);
                continue;
            }
            let updated =
                self.edit_filament_slots(FilamentSlotEdit::AddMixed { components, ratios })?;
            out[index] = updated.slots.len() as i32 - 1;
        }
        Ok(out)
    }

    /// Bake every painted part of `object` (`GLGizmoTextureDisplacement::bake`); all or nothing on cancel.
    pub fn bake_texture_displacement(
        &mut self,
        object: u32,
        mut progress: Option<&mut dyn FnMut(i32) -> bool>,
    ) -> Result<TextureBakeOutcome, SliceError> {
        let (layers, options) = self.project.texture_layers_and_options(object)?;
        let computed = self.compute_texture_parts(object, &options, &mut progress)?;
        if computed.parts.is_empty() && !computed.canceled {
            return Err(SliceError::InvalidInput(
                "Nothing is painted, there is nothing to bake.".into(),
            ));
        }
        let canceled = computed.canceled;
        let results = computed.parts;
        let palette = computed.palette;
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
