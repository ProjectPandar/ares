//! Color Painting's brush (`GLGizmoMmuSegmentation.cpp` on `GLGizmoPainterBase.cpp` at v2.5.0 `40ecc66f7`) and the
//! painted colours a viewport draws (`GLVolume::simple_render`, `3DScene.cpp:708-790`).

use super::PlaterSession;
use crate::{SliceError, project::facets_annotation::FacetSelector};

/// `EnforcerBlockerType::ExtruderMax`.
const EXTRUDER_MAX: u8 = 16;
/// `m_smart_fill_angle` (`GLGizmoPainterBase.hpp:299`) with edge detection on (`GLGizmoMmuSegmentation.hpp:126`).
const SMART_FILL_ANGLE: f32 = 30.;

/// The Color Painting tools a press runs (`GLGizmoMmuSegmentation.cpp:582-622`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaintTool {
    /// `ToolType::BRUSH` with `CursorType::POINTER`: the triangle under the cursor.
    Triangle,
    /// `ToolType::BUCKET_FILL`: the connected triangles of the start state within the smart fill angle.
    Fill,
}

/// A model part's painted leaves by state (`TriangleSelector::get_facets`, `TriangleSelector.cpp:1514-1538`).
pub struct PaintedFacets {
    /// The painting's timestamp these facets were built from.
    pub timestamp: u64,
    /// The leaf count of each state 0 to 16, in that order.
    pub counts: [u32; EXTRUDER_MAX as usize + 1],
    /// Three xyz corners per leaf in the part's mesh coordinates, by state.
    pub positions: Vec<f32>,
}

impl PlaterSession {
    /// A left press on model part `volume` of `object` (`GLGizmoPainterBase.cpp:905-925`, `:1026-1036`): mesh
    /// triangle `triangle` at `hit` in the part's mesh coordinates gets `state`, 0 erasing (Shift).
    pub fn paint_facets(
        &mut self,
        (object, volume): (u32, u32),
        (triangle, hit): (usize, [f32; 3]),
        (tool, state): (PaintTool, u8),
    ) -> Result<(), SliceError> {
        if state > EXTRUDER_MAX {
            return Err(SliceError::InvalidInput(
                "Paint state is out of range".into(),
            ));
        }
        let fill = (tool == PaintTool::Fill).then_some(SMART_FILL_ANGLE);
        self.project.paint_facets(
            (object, volume, triangle),
            (hit, fill, state),
            &mut self.paint_edits,
        )
    }

    /// "Erase all" (`GLGizmoMmuSegmentation.cpp:666-683`) on object `object`.
    pub fn erase_paint(&mut self, object: u32) {
        self.project.erase_paint(object, &mut self.paint_edits);
    }

    /// The painted leaves of volume `volume` of `object`, none for an empty painting, which draws the volume's own
    /// mesh (`GLVolume::simple_render`, 3DScene.cpp:725-726).
    pub fn painted_facets(&self, object: u32, volume: u32) -> Result<PaintedFacets, SliceError> {
        let part = self
            .project
            .objects()
            .iter()
            .find(|candidate| candidate.id() == object)
            .and_then(|object| {
                object
                    .volumes()
                    .iter()
                    .find(|candidate| candidate.id() == volume)
            })
            .ok_or_else(|| SliceError::InvalidInput("No such volume".into()))?;
        let mut facets = PaintedFacets {
            timestamp: part.mmu_segmentation_timestamp(),
            counts: [0; EXTRUDER_MAX as usize + 1],
            positions: Vec::new(),
        };
        if !part.is_mm_painted() {
            return Ok(facets);
        }
        let mesh = part.mesh();
        let selector = FacetSelector::deserialize(mesh, &mesh.mmu_segmentation_facets)?;
        for (state, count) in (0..=EXTRUDER_MAX).zip(&mut facets.counts) {
            let leaves = selector.ordinary_facets(state);
            *count = leaves.triangles.len() as u32;
            facets.positions.extend(
                leaves
                    .triangles
                    .iter()
                    .flatten()
                    .flat_map(|&vertex| leaves.vertices[vertex as usize]),
            );
        }
        Ok(facets)
    }
}
