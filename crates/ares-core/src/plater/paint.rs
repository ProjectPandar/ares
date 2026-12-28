//! Color Painting's brush (`GLGizmoMmuSegmentation.cpp` on `GLGizmoPainterBase.cpp` at v2.5.0 `40ecc66f7`) and the
//! painted colours a viewport draws (`GLVolume::simple_render`, `3DScene.cpp:708-790`), addressed by paint channel.

use super::PlaterSession;
use crate::{PaintChannel, SliceError, project::facets_annotation::FacetSelector};

/// `m_smart_fill_angle` (`GLGizmoPainterBase.hpp:299`) with edge detection on (`GLGizmoMmuSegmentation.hpp:126`).
const SMART_FILL_ANGLE: f32 = 30.;

/// The painting tools a press runs (`GLGizmoMmuSegmentation.cpp:582-622`, `GLGizmoFdmSupports.cpp:287-306`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaintTool {
    /// `ToolType::BRUSH` with `CursorType::POINTER`: the triangle under the cursor.
    Triangle,
    /// `ToolType::BUCKET_FILL`: the connected triangles of the start state within the smart fill angle.
    Fill,
    /// `ToolType::BRUSH` with `CursorType::CIRCLE`.
    Circle,
    /// `ToolType::BRUSH` with `CursorType::SPHERE`.
    Sphere,
    /// `ToolType::SMART_FILL`: state-independent angle-connected faces.
    SmartFill,
}

/// One brush press from the viewport (`GLGizmoPainterBase::gizmo_event`).
#[derive(Clone, Copy, Debug)]
pub struct PaintBrushPress {
    pub instance: usize,
    pub triangle: usize,
    pub hit: [f32; 3],
    pub previous: Option<(usize, [f32; 3])>,
    pub camera: [f32; 3],
    pub tool: PaintTool,
    pub radius: f32,
    pub smart_fill_angle: f32,
    pub overhang_threshold_deg: Option<f32>,
    pub up_direction: Option<[f32; 3]>,
    pub state: u8,
}

/// A model part's painted leaves by state (`TriangleSelector::get_facets`, `TriangleSelector.cpp:1514-1538`).
pub struct PaintedFacets {
    /// The painting's timestamp these facets were built from.
    pub timestamp: u64,
    /// The leaf count of each state 0 to the channel's maximum (`PaintChannel::max_state`).
    pub counts: Vec<u32>,
    /// Three xyz corners per leaf in the part's mesh coordinates, by state.
    pub positions: Vec<f32>,
}

impl PlaterSession {
    /// A left press on model part `volume` of `object` (`GLGizmoPainterBase.cpp:905-925`, `:1026-1036`): mesh
    /// triangle `triangle` at `hit` in the part's mesh coordinates gets `state` on `channel`, 0 erasing (Shift).
    pub fn paint_facets(
        &mut self,
        (object, volume): (u32, u32),
        channel: PaintChannel,
        (triangle, hit): (usize, [f32; 3]),
        (tool, state): (PaintTool, u8),
    ) -> Result<(), SliceError> {
        if state > channel.max_state() {
            return Err(SliceError::InvalidInput(
                "Paint state is out of range".into(),
            ));
        }
        let fill = (tool == PaintTool::Fill).then_some(SMART_FILL_ANGLE);
        self.project.paint_facets(
            (object, volume, triangle),
            channel,
            (hit, fill, state),
            &mut self.paint_edits,
        )
    }

    /// "Erase all" (`GLGizmoMmuSegmentation.cpp:666-683`) on object `object` for `channel`.
    pub fn erase_paint(&mut self, object: u32, channel: PaintChannel) {
        self.project
            .erase_paint(object, channel, &mut self.paint_edits);
    }

    /// A Circle/Sphere/SmartFill press on model part `volume` of `object` in the active `instance`.
    pub fn paint_brush_facets(
        &mut self,
        (object, volume): (u32, u32),
        channel: PaintChannel,
        press: PaintBrushPress,
    ) -> Result<(), SliceError> {
        if press.state > channel.max_state() {
            return Err(SliceError::InvalidInput(
                "Paint state is out of range".into(),
            ));
        }
        if press.radius <= 0.0 {
            return Err(SliceError::InvalidInput(
                "Brush radius must be positive".into(),
            ));
        }
        self.project
            .paint_brush_facets((object, volume), channel, press, &mut self.paint_edits)
    }

    /// The painted leaves of volume `volume` of `object` on `channel`, none for an empty painting, which draws
    /// the volume's own mesh (`GLVolume::simple_render`, 3DScene.cpp:725-726).
    pub fn painted_facets(
        &self,
        object: u32,
        volume: u32,
        channel: PaintChannel,
    ) -> Result<PaintedFacets, SliceError> {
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
        let max_state = channel.max_state();
        let mut facets = PaintedFacets {
            timestamp: part.paint_timestamp(channel),
            counts: vec![0; usize::from(max_state) + 1],
            positions: Vec::new(),
        };
        if !part.is_painted(channel) {
            return Ok(facets);
        }
        let mesh = part.mesh();
        let selector =
            FacetSelector::deserialize_limited(mesh, mesh.paint_annotation(channel), max_state)?;
        for (state, count) in (0..=max_state).zip(&mut facets.counts) {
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
