//! Brush presses, projected drag strokes and release (`GLGizmoPainterBase::gizmo_event`,
//! `GLGizmoPainterBase::update_model_object`).

use super::{
    PaintBrushPress, PaintChannel, PaintSample, PaintStep, PaintTool, PlaterSession, SliceError,
    facets_from_selector,
};
use crate::project::facets_annotation::FacetSelector;
use crate::{Project, Transform3d};
use std::collections::BTreeMap;

/// `m_smart_fill_angle` (`GLGizmoPainterBase.hpp:299`) with edge detection on (`GLGizmoMmuSegmentation.hpp:126`).
pub(super) const SMART_FILL_ANGLE: f32 = 30.;

fn paint_seed_points(
    project: &Project,
    selector: &mut FacetSelector,
    (object, volume): (u32, u32),
    (fill, state): (Option<f32>, u8),
    points: &[([f32; 3], usize)],
) -> Result<(), SliceError> {
    for &(hit, triangle) in points {
        project.paint_facets_selector((object, volume, triangle), (hit, fill, state), selector)?;
    }
    Ok(())
}

fn paint_smart_points(
    project: &Project,
    selector: &mut FacetSelector,
    (object, volume): (u32, u32),
    base: &PaintBrushPress,
    points: &[([f32; 3], usize)],
) -> Result<(), SliceError> {
    for &(hit, triangle) in points {
        let press = PaintBrushPress {
            triangle,
            hit,
            previous: None,
            ..*base
        };
        project.paint_brush_selector((object, volume), press, selector)?;
    }
    Ok(())
}

fn paint_circle_points(
    project: &Project,
    selector: &mut FacetSelector,
    (object, volume): (u32, u32),
    base: &PaintBrushPress,
    points: &[([f32; 3], usize)],
) -> Result<(), SliceError> {
    if let [(hit, triangle)] = points {
        let press = PaintBrushPress {
            triangle: *triangle,
            hit: *hit,
            previous: None,
            ..*base
        };
        return project.paint_brush_selector((object, volume), press, selector);
    }
    for pair in points.windows(2) {
        let press = PaintBrushPress {
            triangle: pair[1].1,
            hit: pair[1].0,
            previous: Some((pair[0].1, pair[0].0)),
            ..*base
        };
        project.paint_brush_selector((object, volume), press, selector)?;
    }
    Ok(())
}

struct WorldPart {
    id: u32,
    vertices: Vec<[f32; 3]>,
    triangles: Vec<[u32; 3]>,
    trafo: Transform3d,
}

fn facet_in_slab(part: &WorldPart, z_bot: f32, z_top: f32) -> Option<usize> {
    for (index, &[a, b, c]) in part.triangles.iter().enumerate() {
        let z = [a, b, c].map(|vertex| part.vertices[vertex as usize][2]);
        let below = z[0] < z_bot && z[1] < z_bot && z[2] < z_bot;
        let above = z[0] > z_top && z[1] > z_top && z[2] > z_top;
        if !below && !above {
            return Some(index);
        }
    }
    None
}

impl PlaterSession {
    /// A Circle/Sphere/SmartFill press on model part `volume` of `object` in the active `instance`.
    pub fn paint_brush_facets(
        &mut self,
        target: (u32, u32),
        channel: PaintChannel,
        press: PaintBrushPress,
    ) -> Result<super::PaintedFacets, SliceError> {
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

    /// A drag step projected from sampled ray hits (`GLGizmoPainterBase.cpp:547-660,882-965`): groups
    /// and simplifies the hits in the core, then paints every group/position into its part's live
    /// selector and returns the leaves of all touched parts.
    pub fn paint_brush_stroke(
        &mut self,
        (object, instance): (u32, usize),
        channel: PaintChannel,
        base: PaintBrushPress,
        samples: &[PaintSample],
    ) -> Result<Vec<PaintStep>, SliceError> {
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
            PaintTool::Circle
                | PaintTool::Sphere
                | PaintTool::Triangle
                | PaintTool::Fill
                | PaintTool::SmartFill
                | PaintTool::HeightRange
        ) {
            unreachable!("all PaintTool variants are handled");
        }
        let groups = super::super::paint_stroke::project_groups(
            &self.project,
            object,
            instance,
            samples,
            base.radius,
        )?;
        let mut timestamps = BTreeMap::new();
        for group in groups {
            let timestamp = self.ensure_live_selector((object, group.volume), channel)?;
            timestamps.insert(group.volume, timestamp);
            let key = (object, group.volume, channel);
            let selector = &mut self.paint_selectors.get_mut(&key).unwrap().selector;
            let result = match base.tool {
                PaintTool::HeightRange => Err(SliceError::InvalidInput(
                    "Height Range is a single press".into(),
                )),
                PaintTool::Triangle | PaintTool::Fill => paint_seed_points(
                    &self.project,
                    selector,
                    (object, group.volume),
                    (
                        (base.tool == PaintTool::Fill).then_some(base.smart_fill_angle),
                        base.state,
                    ),
                    &group.points,
                ),
                PaintTool::SmartFill => paint_smart_points(
                    &self.project,
                    selector,
                    (object, group.volume),
                    &base,
                    &group.points,
                ),
                PaintTool::Circle | PaintTool::Sphere => paint_circle_points(
                    &self.project,
                    selector,
                    (object, group.volume),
                    &base,
                    &group.points,
                ),
            };
            result?;
        }
        let mut steps = Vec::with_capacity(timestamps.len());
        for (volume, timestamp) in timestamps {
            let key = (object, volume, channel);
            let live = self
                .paint_selectors
                .get(&key)
                .expect("live selector inserted");
            steps.push(PaintStep {
                volume,
                facets: facets_from_selector(&live.selector, channel.max_state(), timestamp),
            });
        }
        Ok(steps)
    }

    /// Height Range press (`GLGizmoPainterBase.cpp:666-730`, `:840-870`): a world-Z slab starting at
    /// the hit's world height covers the hit part and the first overlapping facet of every other part.
    pub fn paint_height_range(
        &mut self,
        (object, instance): (u32, usize),
        channel: PaintChannel,
        (hit_volume, triangle, hit): (u32, usize, [f32; 3]),
        (height, state): (f32, u8),
    ) -> Result<Vec<PaintStep>, SliceError> {
        if state > channel.max_state() {
            return Err(SliceError::InvalidInput(
                "Paint state is out of range".into(),
            ));
        }
        if height <= 0.0 {
            return Err(SliceError::InvalidInput(
                "Height range must be positive".into(),
            ));
        }
        let model = self
            .project
            .objects()
            .iter()
            .find(|candidate| candidate.id() == object)
            .ok_or_else(|| SliceError::InvalidInput("No such object".into()))?;
        let instance_transform = model
            .instances()
            .get(instance)
            .ok_or_else(|| SliceError::InvalidInput("No such instance".into()))?
            .transform();
        let parts: Vec<WorldPart> = model
            .volumes()
            .iter()
            .filter(|part| part.volume_type() == crate::ProjectVolumeType::ModelPart)
            .map(|part| {
                let trafo = instance_transform.then(part.transform());
                let vertices = part
                    .mesh()
                    .vertices()
                    .iter()
                    .map(|vertex| {
                        let world = trafo
                            .transform_point(crate::Point3d::new(vertex.x, vertex.y, vertex.z));
                        [world.x as f32, world.y as f32, world.z as f32]
                    })
                    .collect();
                WorldPart {
                    id: part.id(),
                    vertices,
                    triangles: part.mesh().triangles().to_vec(),
                    trafo,
                }
            })
            .collect();
        let hit_part = parts
            .iter()
            .find(|part| part.id == hit_volume)
            .ok_or_else(|| SliceError::InvalidInput("No such model part".into()))?;
        let hit_world = hit_part.trafo.transform_point(crate::Point3d::new(
            f64::from(hit[0]),
            f64::from(hit[1]),
            f64::from(hit[2]),
        ));
        let z_bot = hit_world.z as f32;
        let z_top = z_bot + height;
        let mut timestamps = BTreeMap::new();
        for part in &parts {
            let facet = if part.id == hit_volume {
                Some(triangle)
            } else {
                facet_in_slab(part, z_bot, z_top)
            };
            let Some(facet) = facet else { continue };
            let timestamp = self.ensure_live_selector((object, part.id), channel)?;
            let key = (object, part.id, channel);
            let selector = &mut self.paint_selectors.get_mut(&key).unwrap().selector;
            selector.paint_height_range(facet, (z_bot, height), part.trafo, state);
            timestamps.insert(part.id, timestamp);
        }
        let mut steps = Vec::with_capacity(timestamps.len());
        for (volume, timestamp) in timestamps {
            let live = self
                .paint_selectors
                .get(&(object, volume, channel))
                .expect("live selector inserted");
            steps.push(PaintStep {
                volume,
                facets: facets_from_selector(&live.selector, channel.max_state(), timestamp),
            });
        }
        Ok(steps)
    }

    /// Stroke end (`GLGizmoPainterBase::update_model_object`, `GLGizmoFdmSupports.cpp:599-620`):
    /// serialises every changed live selector of `object` on `channel` as one edit and keeps the live
    /// selectors alive while the tool remains open. No selector loaded means no-op.
    pub fn release_paint(&mut self, object: u32, channel: PaintChannel) -> Result<(), SliceError> {
        let keys: Vec<(u32, u32, PaintChannel)> = self
            .paint_selectors
            .keys()
            .filter(|&&(id, _, key_channel)| id == object && key_channel == channel)
            .copied()
            .collect();
        for key in keys {
            let Some(mut live) = self.paint_selectors.remove(&key) else {
                continue;
            };
            let result = self.project.commit_paint_selector(
                (object, key.1),
                channel,
                &live.selector,
                &mut self.paint_edits,
            );
            if result.is_ok() {
                let (timestamp, triangles) = self.paint_part_info((object, key.1), channel)?;
                live.timestamp = timestamp;
                live.triangles = triangles;
            }
            self.paint_selectors.insert(key, live);
            result?;
        }
        Ok(())
    }
}
