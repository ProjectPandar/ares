//! Color Painting's brush on the model (`GLGizmoMmuSegmentation.cpp` at v2.5.0 `40ecc66f7`): a press's
//! `update_model_object` (`:699-721`) and "Erase all" (`:666-683`).

use super::{Project, ProjectVolume, ProjectVolumeType};
use crate::{
    SliceError,
    plater::PaintEdits,
    project::facets_annotation::{FacetSelector, FacetsAnnotation},
};

impl ProjectVolume {
    /// `ModelVolume::is_mm_painted` (Model.hpp:1155).
    pub fn is_mm_painted(&self) -> bool {
        !self.mesh.mmu_segmentation_facets.mapping.is_empty()
    }

    /// `ModelVolume::is_mm_painted_everywhere` (Model.cpp:3180-3186).
    pub(crate) fn is_mm_painted_everywhere(&self) -> bool {
        self.mesh.mmu_segmentation_facets.mapping.len() == self.mesh.triangles().len()
            && !self.mesh.mmu_segmentation_facets.used_states()[0]
    }

    /// The painting's `ObjectWithTimestamp::timestamp`: it changes with the painting.
    pub fn mmu_segmentation_timestamp(&self) -> u64 {
        self.mesh.mmu_segmentation_facets.timestamp()
    }
}

impl Project {
    /// One press on mesh triangle `triangle` of model part `volume` at `hit` in the part's mesh coordinates:
    /// `bucket_fill_select_triangles` (propagating with a `fill` angle), `seed_fill_apply_on_triangles(state)`
    /// and `FacetsAnnotation::set`. A changed painting is recorded in the edits a reload replays.
    pub(crate) fn paint_facets(
        &mut self,
        (object, volume, triangle): (u32, u32, usize),
        (hit, fill, state): ([f32; 3], Option<f32>, u8),
        paint_edits: &mut PaintEdits,
    ) -> Result<(), SliceError> {
        let part = self
            .objects
            .iter_mut()
            .find(|candidate| candidate.id == object)
            .and_then(|object| {
                object
                    .volumes
                    .iter_mut()
                    .find(|candidate| candidate.id == volume)
            })
            .filter(|part| part.volume_type == ProjectVolumeType::ModelPart)
            .ok_or_else(|| SliceError::InvalidInput("No such model part".into()))?;
        if triangle >= part.mesh.triangles().len() {
            return Err(SliceError::InvalidInput("No such mesh triangle".into()));
        }
        let mut selector =
            FacetSelector::deserialize(&part.mesh, &part.mesh.mmu_segmentation_facets)?;
        selector.paint((triangle, hit), (fill, state));
        let paint = &mut part.mesh.mmu_segmentation_facets;
        if paint.set(selector.serialize()) {
            paint_edits.insert((object, volume), paint.clone());
        }
        Ok(())
    }

    /// "Erase all": every model part's selector reset, then `update_model_object` (`:699-721`) `set`s each part's
    /// painting; a changed painting is recorded.
    pub(crate) fn erase_paint(&mut self, id: u32, paint_edits: &mut PaintEdits) {
        let Some(object) = self.objects.iter_mut().find(|object| object.id == id) else {
            return;
        };
        for volume in object
            .volumes
            .iter_mut()
            .filter(|volume| volume.volume_type == ProjectVolumeType::ModelPart)
        {
            // A reset `TriangleSelector` serializes to an empty painting.
            let paint = &mut volume.mesh.mmu_segmentation_facets;
            if paint.set(FacetsAnnotation::default()) {
                paint_edits.insert((id, volume.id), paint.clone());
            }
        }
    }
}
