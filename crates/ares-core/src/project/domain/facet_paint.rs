//! Facet-painting brush edits per channel (`GLGizmoPainterBase` subclasses at
//! v2.5.0 `40ecc66f7`): one press's `update_model_object` and "Erase all".

use super::{PaintChannel, Project, ProjectVolume, ProjectVolumeType};
use crate::{
    SliceError,
    plater::PaintEdits,
    project::facets_annotation::{FacetSelector, FacetsAnnotation},
};

impl ProjectVolume {
    /// `ModelVolume::is_*_painted` (`Model.hpp:1153-1156`).
    pub fn is_painted(&self, channel: PaintChannel) -> bool {
        !self.mesh.paint_annotation(channel).mapping.is_empty()
    }

    /// `ModelVolume::is_mm_painted_everywhere` (Model.cpp:3180-3186).
    pub(crate) fn is_mm_painted_everywhere(&self) -> bool {
        let paint = self.mesh.paint_annotation(PaintChannel::Color);
        paint.mapping.len() == self.mesh.triangles().len() && !paint.used_states()[0]
    }

    /// The channel painting's `ObjectWithTimestamp::timestamp`.
    pub fn paint_timestamp(&self, channel: PaintChannel) -> u64 {
        self.mesh.paint_annotation(channel).timestamp()
    }

    /// `ModelVolume::is_mm_painted` (Model.hpp:1155).
    pub fn is_mm_painted(&self) -> bool {
        self.is_painted(PaintChannel::Color)
    }
    pub fn mmu_segmentation_timestamp(&self) -> u64 {
        self.paint_timestamp(PaintChannel::Color)
    }
}

impl Project {
    /// One press on mesh triangle `triangle` of model part `volume` at `hit` in the part's mesh coordinates:
    /// `bucket_fill_select_triangles` (propagating with a `fill` angle), `seed_fill_apply_on_triangles(state)`
    /// and `FacetsAnnotation::set` on `channel`. A changed painting is recorded in the edits a reload replays.
    pub(crate) fn paint_facets(
        &mut self,
        (object, volume, triangle): (u32, u32, usize),
        channel: PaintChannel,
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
        let annotation = part.mesh.paint_annotation(channel);
        let mut selector =
            FacetSelector::deserialize_limited(&part.mesh, annotation, channel.max_state())?;
        selector.paint((triangle, hit), (fill, state));
        let paint = part.mesh.paint_annotation_mut(channel);
        if paint.set(selector.serialize()) {
            paint_edits.insert((object, volume, channel), paint.clone());
        }
        Ok(())
    }

    /// "Erase all": every model part's selector reset on `channel`, then `update_model_object` `set`s each
    /// part's painting; a changed painting is recorded.
    pub(crate) fn erase_paint(
        &mut self,
        id: u32,
        channel: PaintChannel,
        paint_edits: &mut PaintEdits,
    ) {
        let Some(object) = self.objects.iter_mut().find(|object| object.id == id) else {
            return;
        };
        for volume in object
            .volumes
            .iter_mut()
            .filter(|volume| volume.volume_type == ProjectVolumeType::ModelPart)
        {
            // A reset `TriangleSelector` serializes to an empty painting.
            let paint = volume.mesh.paint_annotation_mut(channel);
            if paint.set(FacetsAnnotation::default()) {
                paint_edits.insert((id, volume.id, channel), paint.clone());
            }
        }
    }
}
