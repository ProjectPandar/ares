//! Texture-slot painting on the live facet selectors.

use super::super::paint::{
    LiveSelector, PaintBrushPress, PaintSample, PaintStep, PaintTool, PaintedFacets,
    facets_from_selector,
};
use super::PlaterSession;
use crate::SliceError;
use std::collections::BTreeMap;

type PaintTextureGroup<'a> = (u32, u32, PaintBrushPress, &'a [([f32; 3], usize)]);

fn paint_texture_group(
    project: &crate::Project,
    selector: &mut crate::project::facets_annotation::FacetSelector,
    (object, volume, base, points): PaintTextureGroup<'_>,
) -> Result<(), SliceError> {
    match base.tool {
        PaintTool::HeightRange => Err(SliceError::InvalidInput(
            "Height Range is a single press".into(),
        )),
        PaintTool::Triangle | PaintTool::Fill => {
            let fill = (base.tool == PaintTool::Fill).then_some(base.smart_fill_angle);
            for &(hit, triangle) in points {
                project.paint_texture_facets_selector(
                    (object, volume, triangle),
                    (hit, fill, base.state),
                    selector,
                )?;
            }
            Ok(())
        }
        PaintTool::SmartFill => {
            for &(hit, triangle) in points {
                let press = PaintBrushPress {
                    triangle,
                    hit,
                    previous: None,
                    ..base
                };
                project.paint_texture_brush_selector((object, volume), press, selector)?;
            }
            Ok(())
        }
        PaintTool::Circle | PaintTool::Sphere => {
            if let [(hit, triangle)] = points {
                let press = PaintBrushPress {
                    triangle: *triangle,
                    hit: *hit,
                    previous: None,
                    ..base
                };
                return project.paint_texture_brush_selector((object, volume), press, selector);
            }
            for pair in points.windows(2) {
                let press = PaintBrushPress {
                    triangle: pair[1].1,
                    hit: pair[1].0,
                    previous: Some((pair[0].1, pair[0].0)),
                    ..base
                };
                project.paint_texture_brush_selector((object, volume), press, selector)?;
            }
            Ok(())
        }
    }
}

impl PlaterSession {
    fn texture_part_info(
        &self,
        (object, volume): (u32, u32),
        slot: u8,
    ) -> Result<(u64, usize), SliceError> {
        let part = self.project.texture_part(object, volume)?;
        if slot >= 8 {
            return Err(SliceError::InvalidInput(
                "Texture slot is out of range".into(),
            ));
        }
        Ok((
            part.mesh().texture_displacement_facets[slot as usize].timestamp(),
            part.mesh().triangles().len(),
        ))
    }

    fn ensure_texture_selector(
        &mut self,
        (object, volume): (u32, u32),
        slot: u8,
    ) -> Result<u64, SliceError> {
        let (timestamp, triangles) = self.texture_part_info((object, volume), slot)?;
        let key = (object, volume, slot);
        let stale = self
            .texture_paint_selectors
            .get(&key)
            .is_none_or(|live| live.timestamp != timestamp || live.triangles != triangles);
        if stale {
            let selector = self
                .project
                .texture_paint_selector((object, volume), slot)?;
            self.texture_paint_selectors.insert(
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

    pub fn begin_texture_paint(&mut self, object: u32, slot: u8) -> Result<(), SliceError> {
        if slot >= 8 {
            return Err(SliceError::InvalidInput(
                "Texture slot is out of range".into(),
            ));
        }
        let parts = self.project.texture_object_parts(object)?;
        for part in parts {
            self.ensure_texture_selector((object, part), slot)?;
        }
        Ok(())
    }

    pub fn texture_painted_facets(
        &self,
        (object, volume): (u32, u32),
        slot: u8,
    ) -> Result<PaintedFacets, SliceError> {
        let (timestamp, triangles) = self.texture_part_info((object, volume), slot)?;
        if let Some(live) = self.texture_paint_selectors.get(&(object, volume, slot)) {
            return Ok(facets_from_selector(&live.selector, 1, timestamp));
        }
        let part = self.project.texture_part(object, volume)?;
        let annotation = &part.mesh().texture_displacement_facets[slot as usize];
        if annotation.mapping.is_empty() {
            return Ok(PaintedFacets {
                timestamp,
                counts: vec![0, 0],
                positions: Vec::new(),
            });
        }
        let selector = self
            .project
            .texture_paint_selector((object, volume), slot)?;
        let _ = triangles;
        Ok(facets_from_selector(&selector, 1, timestamp))
    }

    pub fn paint_texture_facets(
        &mut self,
        target: (u32, u32),
        slot: u8,
        (triangle, hit): (usize, [f32; 3]),
        (tool, state): (PaintTool, u8),
    ) -> Result<PaintedFacets, SliceError> {
        if slot >= 8 {
            return Err(SliceError::InvalidInput(
                "Texture slot is out of range".into(),
            ));
        }
        if state > 1 {
            return Err(SliceError::InvalidInput(
                "Paint state is out of range".into(),
            ));
        }
        let fill = (tool == PaintTool::Fill).then_some(30.0);
        self.paint_texture_facets_angle(target, slot, (triangle, hit), (tool, state, fill))
    }

    pub fn paint_texture_facets_angle(
        &mut self,
        target: (u32, u32),
        slot: u8,
        (triangle, hit): (usize, [f32; 3]),
        (tool, state, fill): (PaintTool, u8, Option<f32>),
    ) -> Result<PaintedFacets, SliceError> {
        if state > 1 {
            return Err(SliceError::InvalidInput(
                "Paint state is out of range".into(),
            ));
        }
        let timestamp = self.ensure_texture_selector(target, slot)?;
        let fill = (tool == PaintTool::Fill).then(|| fill.unwrap_or(30.0));
        let key = (target.0, target.1, slot);
        let selector = &mut self.texture_paint_selectors.get_mut(&key).unwrap().selector;
        self.project.paint_texture_facets_selector(
            (target.0, target.1, triangle),
            (hit, fill, state),
            selector,
        )?;
        Ok(facets_from_selector(selector, 1, timestamp))
    }

    pub fn paint_texture_brush_facets(
        &mut self,
        target: (u32, u32),
        slot: u8,
        press: PaintBrushPress,
    ) -> Result<PaintedFacets, SliceError> {
        if slot >= 8 || press.state > 1 {
            return Err(SliceError::InvalidInput(
                "Paint state is out of range".into(),
            ));
        }
        if press.radius <= 0.0 {
            return Err(SliceError::InvalidInput(
                "Brush radius must be positive".into(),
            ));
        }
        let timestamp = self.ensure_texture_selector(target, slot)?;
        let selector = &mut self
            .texture_paint_selectors
            .get_mut(&(target.0, target.1, slot))
            .unwrap()
            .selector;
        self.project
            .paint_texture_brush_selector(target, press, selector)?;
        Ok(facets_from_selector(selector, 1, timestamp))
    }

    pub fn paint_texture_brush_stroke(
        &mut self,
        (object, instance): (u32, usize),
        slot: u8,
        base: PaintBrushPress,
        samples: &[PaintSample],
    ) -> Result<Vec<PaintStep>, SliceError> {
        if samples.is_empty() {
            return Err(SliceError::InvalidInput(
                "Paint stroke has no samples".into(),
            ));
        }
        if slot >= 8 || base.state > 1 {
            return Err(SliceError::InvalidInput(
                "Paint state is out of range".into(),
            ));
        }
        if base.radius <= 0.0 {
            return Err(SliceError::InvalidInput(
                "Brush radius must be positive".into(),
            ));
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
            let timestamp = self.ensure_texture_selector((object, group.volume), slot)?;
            timestamps.insert(group.volume, timestamp);
            let selector = &mut self
                .texture_paint_selectors
                .get_mut(&(object, group.volume, slot))
                .unwrap()
                .selector;
            paint_texture_group(
                &self.project,
                selector,
                (object, group.volume, base, &group.points),
            )?;
        }
        let mut steps = Vec::with_capacity(timestamps.len());
        for (volume, timestamp) in timestamps {
            let live = self
                .texture_paint_selectors
                .get(&(object, volume, slot))
                .unwrap();
            steps.push(PaintStep {
                volume,
                facets: facets_from_selector(&live.selector, 1, timestamp),
            });
        }
        Ok(steps)
    }

    pub fn release_texture_paint(&mut self, object: u32, slot: u8) -> Result<(), SliceError> {
        let keys: Vec<(u32, u32, u8)> = self
            .texture_paint_selectors
            .keys()
            .filter(|&&(id, _, selector_slot)| id == object && selector_slot == slot)
            .copied()
            .collect();
        for key in keys {
            let Some(mut live) = self.texture_paint_selectors.remove(&key) else {
                continue;
            };
            let changed =
                self.project
                    .commit_texture_paint_selector((object, key.1), slot, &live.selector);
            if changed.is_ok() {
                let (timestamp, triangles) = self.texture_part_info((object, key.1), slot)?;
                live.timestamp = timestamp;
                live.triangles = triangles;
            }
            self.texture_paint_selectors.insert(key, live);
            changed?;
        }
        Ok(())
    }
}
