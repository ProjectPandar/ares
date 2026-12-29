//! Measure tool session state: selected features and per-picked-volume partition
//! caches (`GLGizmoMeasure` / `Measure::Measuring`).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use serde_json::{Value, json};

use crate::measure::{Measuring, SurfaceFeature, SurfaceFeatureType, Vec3};
use crate::{Point3d, SliceError, Transform3d};

use crate::plater::SelectionScaleMode;

use super::PlaterSession;

mod assembly_actions;
mod fingerprint;
mod scale;
mod select;
#[cfg(test)]
mod tests;
mod view;

pub(super) const MM_TO_IN: f64 = 0.0393700787;

pub(super) type VolumeKey = (usize, usize, usize);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MeasureMode {
    #[default]
    OnlyMeasure,
    OnlyAssembly,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AssemblyMode {
    #[default]
    FaceFace,
    PointPoint,
}
pub(super) type Outline = Vec<Vec<Vec3>>;

#[derive(Clone, Debug)]
pub(super) struct PlaneOverlay {
    pub(super) outline: Outline,
    pub(super) triangles: Vec<[Vec3; 3]>,
}

#[derive(Default)]
pub(crate) struct MeasureState {
    pub(super) caches: BTreeMap<VolumeKey, VolumeCache>,
    pub(super) selected: [Option<Selection>; 2],
    pub(super) use_inches: bool,
    pub(super) selection_mode: SelectionScaleMode,
    pub(super) mode: MeasureMode,
    pub(super) assembly_mode: AssemblyMode,
    pub(super) wrong_feature: bool,
    pub(super) allowed: Option<BTreeSet<VolumeKey>>,
    pub(super) fingerprint: u64,
    pub(super) reset_tip: bool,
}

pub(super) struct VolumeCache {
    pub(super) measuring: Measuring<'static>,
    pub(super) base: Transform3d,
    pub(super) world: Transform3d,
}

#[derive(Clone)]
pub(super) struct Selection {
    pub(super) is_center: bool,
    pub(super) source: SurfaceFeature,
    pub(super) feature: SurfaceFeature,
    pub(super) volume: Option<VolumeKey>,
    pub(super) overlay: Option<PlaneOverlay>,
}

impl MeasureState {
    fn clear_features(&mut self) {
        self.selected = [None, None];
        self.reset_tip = false;
        self.wrong_feature = false;
    }

    fn clear_all(&mut self) {
        self.clear_features();
        self.caches.clear();
    }

    fn sync(&mut self, project: &crate::Project) {
        let fingerprint = fingerprint::project_fingerprint(project);
        if fingerprint != self.fingerprint {
            self.clear_all();
            self.fingerprint = fingerprint;
        }
    }
}

fn parse_selection(
    project: &crate::Project,
    values: &[u32],
) -> Result<BTreeSet<VolumeKey>, SliceError> {
    if !values.len().is_multiple_of(3) {
        return Err(SliceError::InvalidInput(
            "measure selection must be object/instance/volume triples".into(),
        ));
    }
    let mut set = BTreeSet::new();
    for &[object, instance, volume] in values.as_chunks::<3>().0 {
        let key = (object as usize, instance as usize, volume as usize);
        let valid = project
            .objects()
            .get(key.0)
            .and_then(|o| o.instances().get(key.1).map(|_| o))
            .and_then(|o| o.volumes().get(key.2))
            .is_some();
        if !valid {
            return Err(SliceError::InvalidInput(format!(
                "measure selection {}/{}/{} does not exist",
                key.0, key.1, key.2
            )));
        }
        set.insert(key);
    }
    Ok(set)
}

impl PlaterSession {
    pub(super) fn measure_snapshot(&self) -> Value {
        view::snapshot(&self.measure)
    }

    fn measure_cache(&mut self, key: VolumeKey) -> Result<&mut VolumeCache, SliceError> {
        if !self.measure.caches.contains_key(&key) {
            let cache = build_cache(&self.project, key)?;
            self.measure.caches.insert(key, cache);
        }
        Ok(self.measure.caches.get_mut(&key).unwrap())
    }

    fn measure_allows(&self, key: VolumeKey) -> bool {
        self.measure
            .allowed
            .as_ref()
            .is_some_and(|allowed| allowed.contains(&key))
    }

    pub fn measure_open(
        &mut self,
        selected: &[u32],
        use_inches: bool,
        mode: SelectionScaleMode,
    ) -> Result<String, SliceError> {
        let allowed = parse_selection(&self.project, selected)?;
        self.measure.clear_all();
        self.measure.allowed = Some(allowed);
        self.measure.use_inches = use_inches;
        self.measure.selection_mode = mode;
        self.measure.mode = MeasureMode::OnlyMeasure;
        self.measure.assembly_mode = AssemblyMode::FaceFace;
        self.measure.fingerprint = fingerprint::project_fingerprint(&self.project);
        Ok(self.measure_snapshot().to_string())
    }

    pub fn measure_set_selection(
        &mut self,
        selected: &[u32],
        mode: SelectionScaleMode,
    ) -> Result<String, SliceError> {
        let allowed = parse_selection(&self.project, selected)?;
        self.measure.caches.retain(|key, _| allowed.contains(key));
        self.measure.allowed = Some(allowed);
        self.measure.selection_mode = mode;
        Ok(self.measure_snapshot().to_string())
    }

    pub fn assemble_open(
        &mut self,
        selected: &[u32],
        use_inches: bool,
        mode: SelectionScaleMode,
    ) -> Result<String, SliceError> {
        let allowed = parse_selection(&self.project, selected)?;
        self.measure.clear_all();
        self.measure.allowed = Some(allowed);
        self.measure.use_inches = use_inches;
        self.measure.selection_mode = mode;
        self.measure.mode = MeasureMode::OnlyAssembly;
        self.measure.assembly_mode = AssemblyMode::FaceFace;
        self.measure.fingerprint = fingerprint::project_fingerprint(&self.project);
        Ok(self.measure_snapshot().to_string())
    }

    pub fn assemble_set_selection(
        &mut self,
        selected: &[u32],
        mode: SelectionScaleMode,
    ) -> Result<String, SliceError> {
        let allowed = parse_selection(&self.project, selected)?;
        self.measure.caches.retain(|key, _| allowed.contains(key));
        self.measure.allowed = Some(allowed);
        self.measure.selection_mode = mode;
        Ok(self.measure_snapshot().to_string())
    }

    pub fn assemble_set_mode(&mut self, mode: AssemblyMode) -> String {
        self.measure.sync(&self.project);
        self.measure.assembly_mode = mode;
        self.measure.clear_features();
        self.measure_snapshot().to_string()
    }

    pub fn measure_close(&mut self) {
        self.measure.clear_all();
        self.measure.allowed = None;
        self.measure.reset_tip = false;
    }

    pub fn measure_state(&mut self) -> String {
        self.measure.sync(&self.project);
        self.measure_snapshot().to_string()
    }

    pub fn measure_set_inches(&mut self, use_inches: bool) -> String {
        self.measure.sync(&self.project);
        self.measure.use_inches = use_inches;
        self.measure_snapshot().to_string()
    }

    pub fn measure_pick(
        &mut self,
        key: VolumeKey,
        face: usize,
        point: Vec3,
        point_selection: bool,
    ) -> Result<String, SliceError> {
        self.measure.sync(&self.project);
        if !self.measure_allows(key) {
            return Ok(self.measure_snapshot().to_string());
        }
        let only_plane = self.measure.mode == MeasureMode::OnlyAssembly
            && self.measure.assembly_mode == AssemblyMode::FaceFace;
        let (feature, overlay) = {
            let cache = self.measure_cache(key)?;
            feature_at(cache, face, point, only_plane)?
        };
        let Some(feature) = feature else {
            return Ok(self.measure_snapshot().to_string());
        };
        let selection = if point_selection {
            select::item_point_on(feature, point, Some(key))
        } else {
            select::item_at(feature, Some(key), overlay, false)
        };
        if !assembly_actions::pick_allowed(
            self.measure.mode,
            self.measure.assembly_mode,
            &selection,
        ) {
            self.measure.wrong_feature = true;
            return Ok(self.measure_snapshot().to_string());
        }
        self.measure.reset_tip = false;
        self.measure.wrong_feature = false;
        self.measure.apply_item(selection);
        Ok(self.measure_snapshot().to_string())
    }

    pub fn measure_pick_center(&mut self, slot: usize) -> String {
        self.measure.sync(&self.project);
        if let Some(item) = self.measure.center_item(slot) {
            self.measure.reset_tip = false;
            self.measure.apply_item(item);
        }
        self.measure_snapshot().to_string()
    }

    pub fn measure_hover(
        &mut self,
        key: VolumeKey,
        face: usize,
        point: Vec3,
    ) -> Result<String, SliceError> {
        self.measure.sync(&self.project);
        if !self.measure_allows(key) {
            return Ok("null".to_owned());
        }
        let only_plane = self.measure.mode == MeasureMode::OnlyAssembly
            && self.measure.assembly_mode == AssemblyMode::FaceFace;
        let (feature, _) = {
            let cache = self.measure_cache(key)?;
            feature_at(cache, face, point, only_plane)?
        };
        let Some(feature) = feature else {
            return Ok("null".to_owned());
        };
        if !assembly_actions::hover_allowed(self.measure.mode, self.measure.assembly_mode, &feature)
        {
            return Ok("null".to_owned());
        }
        Ok(view::feature_value(&feature, &feature, &self.measure).to_string())
    }

    pub fn measure_reset(&mut self, which: usize) -> String {
        self.measure.sync(&self.project);
        match which {
            1 => {
                if self.measure.selected[1].is_some() {
                    self.measure.selected[0] = self.measure.selected[1].take();
                    self.measure.reset_tip = true;
                } else {
                    self.measure.selected[0] = None;
                    self.measure.reset_tip = false;
                }
            }
            2 => self.measure.selected[1] = None,
            _ => self.measure.clear_features(),
        }
        self.measure_snapshot().to_string()
    }

    pub fn measure_escape(&mut self) -> String {
        self.measure.sync(&self.project);
        let handled = if self.measure.selected[1].is_some() {
            self.measure.selected[1] = None;
            true
        } else if self.measure.selected[0].is_some() {
            self.measure.selected[0] = None;
            true
        } else {
            false
        };
        self.measure.reset_tip = false;
        json!({"handled": handled, "state": self.measure_snapshot()}).to_string()
    }
}

fn build_cache(project: &crate::Project, key: VolumeKey) -> Result<VolumeCache, SliceError> {
    let object = project
        .objects()
        .get(key.0)
        .ok_or_else(|| SliceError::InvalidInput(format!("no object {}", key.0)))?;
    let instance = object.instances().get(key.1).ok_or_else(|| {
        SliceError::InvalidInput(format!("no instance {} of object {}", key.1, key.0))
    })?;
    let volume = object.volumes().get(key.2).ok_or_else(|| {
        SliceError::InvalidInput(format!("no volume {} of object {}", key.2, key.0))
    })?;
    let world = instance.transform().then(volume.transform());
    let base = world.without_translation();
    let determinant = world.linear_determinant();
    let mesh = volume.mesh();
    let vertices: Vec<Point3d> = mesh
        .vertices()
        .iter()
        .map(|&vertex| {
            let p = base.transform_point(vertex);
            Point3d::new(
                f64::from(p.x as f32),
                f64::from(p.y as f32),
                f64::from(p.z as f32),
            )
        })
        .collect();
    let mut triangles = mesh.triangles().to_vec();
    if determinant < 0.0 {
        for tri in &mut triangles {
            tri.swap(1, 2);
        }
    }
    Ok(VolumeCache {
        measuring: Measuring::new_owned(vertices, triangles),
        base,
        world,
    })
}

fn feature_at(
    cache: &mut VolumeCache,
    face: usize,
    world_point: Vec3,
    only_select_plane: bool,
) -> Result<(Option<SurfaceFeature>, Option<PlaneOverlay>), SliceError> {
    let world_inv = cache
        .world
        .try_inverse_affine()
        .ok_or_else(|| SliceError::InvalidInput("measure world transform is singular".into()))?;
    let base_inv = cache
        .base
        .try_inverse_affine()
        .ok_or_else(|| SliceError::InvalidInput("measure base transform is singular".into()))?;
    let local_world = world_inv.transform_point(Point3d::new(
        world_point.0[0],
        world_point.0[1],
        world_point.0[2],
    ));
    let point = cache.base.transform_point(local_world);
    let point = Vec3::new(point.x, point.y, point.z);
    let feature_tran = cache.world.then(base_inv);
    let Some(mut feature) =
        cache
            .measuring
            .get_feature(face, point, feature_tran, only_select_plane)
    else {
        return Ok((None, None));
    };
    let mut overlay: Option<PlaneOverlay> = None;
    if feature.get_type() == SurfaceFeatureType::Plane {
        let plane_idx = feature.get_plane().0 as usize;
        let world_features: Vec<SurfaceFeature> = cache
            .measuring
            .get_plane_features(plane_idx)
            .iter()
            .cloned()
            .map(|mut local| {
                local.translate_transform(feature_tran);
                local
            })
            .collect();
        feature.world_tran = feature_tran;
        feature.world_plane_features = Some(Arc::new(world_features));
        let to_world = |v: Vec3| {
            let p = feature_tran.transform_point(Point3d::new(v.0[0], v.0[1], v.0[2]));
            Vec3::new(p.x, p.y, p.z)
        };
        let outline = cache
            .measuring
            .plane_borders(plane_idx)
            .iter()
            .map(|border| border.iter().map(|&v| to_world(v)).collect())
            .collect();
        let vertices = cache.measuring.vertices();
        let triangles = cache
            .measuring
            .get_plane_triangle_indices(plane_idx)
            .iter()
            .map(|&tri_index| {
                cache.measuring.triangles()[tri_index as usize].map(|index| {
                    to_world(Vec3::new(
                        vertices[index as usize].x,
                        vertices[index as usize].y,
                        vertices[index as usize].z,
                    ))
                })
            })
            .collect();
        overlay = Some(PlaneOverlay { outline, triangles });
    }
    Ok((Some(feature), overlay))
}
