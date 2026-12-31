//! Color and support/fuzzy/seam painting brushes (`GLGizmoPainterBase.cpp` on `TriangleSelector.cpp` at v2.5.5
//! `3c88cf76`) and the painted leaves a viewport draws (`GLVolume::simple_render`, `3DScene.cpp:708-790`).

use super::PlaterSession;
use crate::{PaintChannel, SliceError, project::facets_annotation::FacetSelector};
use std::collections::BTreeMap;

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

/// One ray hit from a sampled screen position (`ProjectedMousePosition`, `GLGizmoPainterBase.hpp:282-287`).
#[derive(Clone, Copy, Debug)]
pub struct PaintSample {
    pub volume: u32,
    pub triangle: usize,
    pub hit: [f32; 3],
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

/// The facet data a paint step returns for drawing (`GLGizmoPainterBase::render` uses the live selector before its
/// annotation is written on release).
pub struct PaintStep {
    pub volume: u32,
    pub facets: PaintedFacets,
}

/// One model part's live `TriangleSelector`, its source annotation timestamp and mesh triangle count
/// (`GLGizmoPainterBase::m_triangle_selectors` kept while the tool is open).
pub(super) struct LiveSelector {
    pub(super) selector: FacetSelector,
    timestamp: u64,
    triangles: usize,
}

/// Live selectors per `(object id, volume id, channel)`, kept while the painting tool is open.
pub(super) type PaintSelectors = BTreeMap<(u32, u32, PaintChannel), LiveSelector>;

fn facets_from_selector(selector: &FacetSelector, max_state: u8, timestamp: u64) -> PaintedFacets {
    let (counts, positions) = selector.painted_facets(max_state);
    PaintedFacets {
        timestamp,
        counts,
        positions,
    }
}

impl PlaterSession {
    fn paint_part_info(
        &self,
        (object, volume): (u32, u32),
        channel: PaintChannel,
    ) -> Result<(u64, usize), SliceError> {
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
            .filter(|part| part.volume_type() == crate::ProjectVolumeType::ModelPart)
            .ok_or_else(|| SliceError::InvalidInput("No such model part".into()))?;
        Ok((part.paint_timestamp(channel), part.mesh().triangles().len()))
    }

    fn ensure_live_selector(
        &mut self,
        (object, volume): (u32, u32),
        channel: PaintChannel,
    ) -> Result<u64, SliceError> {
        let (timestamp, triangles) = self.paint_part_info((object, volume), channel)?;
        let key = (object, volume, channel);
        let stale = self
            .paint_selectors
            .get(&key)
            .is_none_or(|live| live.timestamp != timestamp || live.triangles != triangles);
        if stale {
            let selector = self.project.paint_selector((object, volume), channel)?;
            self.paint_selectors.insert(
                key,
                LiveSelector {
                    selector,
                    timestamp,
                    triangles,
                },
            );
        }
        Ok(timestamp)
    }

    fn live_facets(
        &self,
        (object, volume): (u32, u32),
        channel: PaintChannel,
    ) -> Result<PaintedFacets, SliceError> {
        let (timestamp, _) = self.paint_part_info((object, volume), channel)?;
        if let Some(live) = self.paint_selectors.get(&(object, volume, channel)) {
            return Ok(facets_from_selector(
                &live.selector,
                channel.max_state(),
                timestamp,
            ));
        }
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
        if !part.is_painted(channel) {
            return Ok(PaintedFacets {
                timestamp,
                counts: vec![0; usize::from(max_state) + 1],
                positions: Vec::new(),
            });
        }
        let mesh = part.mesh();
        let selector =
            FacetSelector::deserialize_limited(mesh, mesh.paint_annotation(channel), max_state)?;
        Ok(facets_from_selector(&selector, max_state, timestamp))
    }

    /// Opens the painting tool for object `object` on `channel`: loads one live selector per model part, as
    /// `GLGizmoPainterBase::update_from_model_object` does when the gizmo opens, so presses do not deserialise.
    pub fn begin_paint_tool(
        &mut self,
        object: u32,
        channel: PaintChannel,
    ) -> Result<(), SliceError> {
        let volumes: Vec<u32> = self
            .project
            .objects()
            .iter()
            .find(|candidate| candidate.id() == object)
            .ok_or_else(|| SliceError::InvalidInput("No such object".into()))?
            .volumes()
            .iter()
            .filter(|volume| volume.volume_type() == crate::ProjectVolumeType::ModelPart)
            .map(|volume| volume.id())
            .collect();
        for volume in volumes {
            self.ensure_live_selector((object, volume), channel)?;
        }
        Ok(())
    }

    /// A left press on model part `volume` of `object` (`GLGizmoPainterBase.cpp:905-925`): mesh triangle
    /// `triangle` at `hit` gets `state` on `channel`, 0 erasing (Shift). Paints the live selector and returns its
    /// leaves for drawing; call `release_paint` on pointer release to write the annotation and record the edit.
    pub fn paint_facets(
        &mut self,
        target: (u32, u32),
        channel: PaintChannel,
        (triangle, hit): (usize, [f32; 3]),
        (tool, state): (PaintTool, u8),
    ) -> Result<PaintedFacets, SliceError> {
        if state > channel.max_state() {
            return Err(SliceError::InvalidInput(
                "Paint state is out of range".into(),
            ));
        }
        let timestamp = self.ensure_live_selector(target, channel)?;
        let fill = (tool == PaintTool::Fill).then_some(SMART_FILL_ANGLE);
        let key = (target.0, target.1, channel);
        let selector = &mut self.paint_selectors.get_mut(&key).unwrap().selector;
        self.project.paint_facets_selector(
            (target.0, target.1, triangle),
            (hit, fill, state),
            selector,
        )?;
        Ok(facets_from_selector(
            selector,
            channel.max_state(),
            timestamp,
        ))
    }

    /// "Erase all" (`GLGizmoMmuSegmentation.cpp:666-683`) on object `object` for `channel`.
    pub fn erase_paint(&mut self, object: u32, channel: PaintChannel) {
        self.paint_selectors
            .retain(|&(id, _, key_channel), _| id != object || key_channel != channel);
        self.project
            .erase_paint(object, channel, &mut self.paint_edits);
    }

    /// A Circle/Sphere/SmartFill press on model part `volume` of `object` in the active `instance`.
    pub fn paint_brush_facets(
        &mut self,
        target: (u32, u32),
        channel: PaintChannel,
        press: PaintBrushPress,
    ) -> Result<PaintedFacets, SliceError> {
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
        let timestamp = self.ensure_live_selector(target, channel)?;
        let key = (target.0, target.1, channel);
        let selector = &mut self.paint_selectors.get_mut(&key).unwrap().selector;
        self.project.paint_brush_selector(target, press, selector)?;
        Ok(facets_from_selector(
            selector,
            channel.max_state(),
            timestamp,
        ))
    }

    /// A drag step projected from sampled ray hits (`GLGizmoPainterBase::get_projected_mouse_positions`): groups
    /// and simplifies the hits in the core, then paints one capsule per neighbouring pair (or one press for a
    /// single hit). Paints only the live selectors and returns the last touched part's leaves.
    pub fn paint_brush_stroke(
        &mut self,
        (object, instance): (u32, usize),
        channel: PaintChannel,
        base: PaintBrushPress,
        samples: &[PaintSample],
    ) -> Result<PaintStep, SliceError> {
        if samples.is_empty() {
            return Err(SliceError::InvalidInput(
                "Paint stroke has no samples".into(),
            ));
        }
        if base.state > channel.max_state() {
            return Err(SliceError::InvalidInput(
                "Paint state is out of range".into(),
            ));
        }
        if base.radius <= 0.0 {
            return Err(SliceError::InvalidInput(
                "Brush radius must be positive".into(),
            ));
        }
        if !matches!(
            base.tool,
            PaintTool::Circle | PaintTool::Sphere | PaintTool::SmartFill
        ) {
            let sample = samples[0];
            let facets = self.paint_facets(
                (object, sample.volume),
                channel,
                (sample.triangle, sample.hit),
                (base.tool, base.state),
            )?;
            return Ok(PaintStep {
                volume: sample.volume,
                facets,
            });
        }
        let first = samples[0];
        if base.tool == PaintTool::SmartFill || samples.len() == 1 {
            let press = PaintBrushPress {
                triangle: first.triangle,
                hit: first.hit,
                previous: None,
                ..base
            };
            let facets = self.paint_brush_facets((object, first.volume), channel, press)?;
            return Ok(PaintStep {
                volume: first.volume,
                facets,
            });
        }
        let segments = super::paint_stroke::project_samples(
            &self.project,
            object,
            instance,
            samples,
            base.radius,
        )?;
        let mut last = None;
        for segment in segments {
            let press = PaintBrushPress {
                instance,
                triangle: segment.triangle,
                hit: segment.hit,
                previous: segment.previous,
                ..base
            };
            let timestamp = self.ensure_live_selector((object, segment.volume), channel)?;
            let key = (object, segment.volume, channel);
            let selector = &mut self.paint_selectors.get_mut(&key).unwrap().selector;
            self.project
                .paint_brush_selector((object, segment.volume), press, selector)?;
            last = Some((segment.volume, timestamp));
        }
        let (volume, timestamp) =
            last.ok_or_else(|| SliceError::InvalidInput("Paint stroke has no segments".into()))?;
        let live = self
            .paint_selectors
            .get(&(object, volume, channel))
            .expect("live selector inserted");
        Ok(PaintStep {
            volume,
            facets: facets_from_selector(&live.selector, channel.max_state(), timestamp),
        })
    }

    /// Gap Fill Apply (`GLGizmoPainterBase.cpp:408-417`): groups every model part's leaves into patches and
    /// recolours fragments below `gap_area` with their smallest neighbour state, then serialises each changed part
    /// once (`update_model_object`). The live selectors stay alive while the Gap Fill tool is open.
    pub fn gap_fill(
        &mut self,
        object: u32,
        channel: PaintChannel,
        gap_area: f32,
    ) -> Result<(), SliceError> {
        let volumes: Vec<u32> = self
            .project
            .objects()
            .iter()
            .find(|candidate| candidate.id() == object)
            .ok_or_else(|| SliceError::InvalidInput("No such object".into()))?
            .volumes()
            .iter()
            .filter(|volume| volume.volume_type() == crate::ProjectVolumeType::ModelPart)
            .map(|volume| volume.id())
            .collect();
        for volume in volumes {
            self.ensure_live_selector((object, volume), channel)?;
            let key = (object, volume, channel);
            self.paint_selectors
                .get_mut(&key)
                .unwrap()
                .selector
                .gap_fill(gap_area);
            let live = self.paint_selectors.remove(&key).unwrap();
            let result = self.project.commit_paint_selector(
                (object, volume),
                channel,
                &live.selector,
                &mut self.paint_edits,
            );
            let mut live = live;
            if result.is_ok() {
                let (timestamp, triangles) = self.paint_part_info((object, volume), channel)?;
                live.timestamp = timestamp;
                live.triangles = triangles;
            }
            self.paint_selectors.insert(key, live);
            result?;
        }
        Ok(())
    }

    /// Stroke end (`GLGizmoPainterBase::update_model_object`): serialises the live selector on
    /// `(object, volume, channel)` into the part's annotation and records a changed painting; the selector stays
    /// alive while the tool remains open. No selector loaded means no-op.
    pub fn release_paint(
        &mut self,
        object: u32,
        volume: u32,
        channel: PaintChannel,
    ) -> Result<(), SliceError> {
        let key = (object, volume, channel);
        let Some(live) = self.paint_selectors.remove(&key) else {
            return Ok(());
        };
        let mut live = live;
        let result = self.project.commit_paint_selector(
            (object, volume),
            channel,
            &live.selector,
            &mut self.paint_edits,
        );
        if result.is_ok() {
            let (timestamp, triangles) = self.paint_part_info((object, volume), channel)?;
            live.timestamp = timestamp;
            live.triangles = triangles;
            self.paint_selectors.insert(key, live);
        }
        result
    }

    /// Drops the live selectors of object `object` on `channel` when its painting tool closes
    /// (`GLGizmoPainterBase::on_shutdown` / gizmo switch).
    pub fn close_paint_tool(&mut self, object: u32, channel: PaintChannel) {
        self.paint_selectors
            .retain(|&(id, _, key_channel), _| id != object || key_channel != channel);
    }

    /// The painted leaves of volume `volume` of `object` on `channel`, none for an empty painting, which draws
    /// the volume's own mesh (`GLVolume::simple_render`, 3DScene.cpp:725-726).
    pub fn painted_facets(
        &self,
        object: u32,
        volume: u32,
        channel: PaintChannel,
    ) -> Result<PaintedFacets, SliceError> {
        self.live_facets((object, volume), channel)
    }
}
