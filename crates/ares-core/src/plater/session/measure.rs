//! Measure tool session state: selected features and per-picked-volume partition
//! caches (`GLGizmoMeasure` / `Measure::Measuring`).

use std::collections::BTreeMap;
use std::sync::Arc;

use serde_json::{Value, json};

use crate::measure::{
    Measuring, SurfaceFeature, SurfaceFeatureType, Vec3, can_set_xyz_distance, get_measurement,
};
use crate::{Point3d, SliceError, Transform3d};

use super::PlaterSession;

mod view;

pub(super) const MM_TO_IN: f64 = 0.0393700787;

type VolumeKey = (usize, usize, usize);

#[derive(Default)]
pub(crate) struct MeasureState {
    caches: BTreeMap<VolumeKey, VolumeCache>,
    pub(super) selected: [Option<Selection>; 2],
    pub(super) use_inches: bool,
}

struct VolumeCache {
    measuring: Measuring<'static>,
    base: Transform3d,
    world: Transform3d,
}

pub(super) struct Selection {
    pub(super) source: SurfaceFeature,
    pub(super) feature: SurfaceFeature,
}

impl MeasureState {
    fn clear_features(&mut self) {
        self.selected = [None, None];
    }

    fn clear_all(&mut self) {
        self.clear_features();
        self.caches.clear();
    }
}

impl PlaterSession {
    fn measure_snapshot(&self) -> Value {
        let state = &self.measure;
        let selection: Vec<Value> = state
            .selected
            .iter()
            .map(|item| {
                item.as_ref()
                    .map_or(Value::Null, |s| view::feature_view(s, state))
            })
            .collect();
        let mut rows = Vec::new();
        let mut can_xyz = false;
        if let [Some(first), Some(second)] = &state.selected {
            let measure = get_measurement(&first.feature, &second.feature, true);
            rows = view::measurement_rows(&measure, state);
            can_xyz = can_set_xyz_distance(&first.feature, &second.feature);
        }
        json!({
            "selection": selection,
            "rows": rows,
            "canSetXyzDistance": can_xyz,
            "useInches": state.use_inches,
            "units": view::units(state),
        })
    }

    fn measure_cache(&mut self, key: VolumeKey) -> Result<&mut VolumeCache, SliceError> {
        if !self.measure.caches.contains_key(&key) {
            let cache = build_cache(&self.project, key)?;
            self.measure.caches.insert(key, cache);
        }
        Ok(self.measure.caches.get_mut(&key).unwrap())
    }

    pub fn measure_open(&mut self) -> String {
        self.measure.clear_all();
        self.measure_snapshot().to_string()
    }

    pub fn measure_close(&mut self) {
        self.measure.clear_all();
    }

    pub fn measure_state(&self) -> String {
        self.measure_snapshot().to_string()
    }

    pub fn measure_set_inches(&mut self, use_inches: bool) -> String {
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
        let feature = {
            let cache = self.measure_cache(key)?;
            feature_at(cache, face, point, false)?
        };
        let Some(feature) = feature else {
            return Ok(self.measure_snapshot().to_string());
        };
        let selection = if point_selection {
            let snapped = closest_point(&feature, point);
            Selection {
                source: feature,
                feature: SurfaceFeature::point(snapped),
            }
        } else {
            Selection {
                feature: feature.clone(),
                source: feature,
            }
        };
        self.select(selection);
        Ok(self.measure_snapshot().to_string())
    }

    fn select(&mut self, item: Selection) {
        if self.measure.selected[0].is_none() {
            self.measure.selected[0] = Some(item);
            return;
        }
        if self.measure.selected[1].is_none() {
            if same_feature(
                &self.measure.selected[0].as_ref().unwrap().feature,
                &item.feature,
            ) {
                self.measure.clear_features();
            } else {
                self.measure.selected[1] = Some(item);
            }
            return;
        }
        if same_feature(
            &self.measure.selected[1].as_ref().unwrap().feature,
            &item.feature,
        ) {
            self.measure.selected[1] = None;
        } else if same_feature(
            &self.measure.selected[0].as_ref().unwrap().feature,
            &item.feature,
        ) {
            self.measure.selected[0] = self.measure.selected[1].take();
        } else {
            self.measure.selected[1] = Some(item);
        }
    }

    pub fn measure_hover(
        &mut self,
        key: VolumeKey,
        face: usize,
        point: Vec3,
    ) -> Result<String, SliceError> {
        let feature = {
            let cache = self.measure_cache(key)?;
            feature_at(cache, face, point, false)?
        };
        let Some(feature) = feature else {
            return Ok("null".to_owned());
        };
        Ok(view::feature_value(&feature, &feature, &self.measure).to_string())
    }

    pub fn measure_reset(&mut self, which: usize) -> String {
        match which {
            1 => {
                if self.measure.selected[1].is_some() {
                    self.measure.selected[0] = self.measure.selected[1].take();
                } else {
                    self.measure.selected[0] = None;
                }
            }
            2 => self.measure.selected[1] = None,
            _ => self.measure.clear_features(),
        }
        self.measure_snapshot().to_string()
    }

    pub fn measure_escape(&mut self) -> String {
        let handled = if self.measure.selected[1].is_some() {
            self.measure.selected[1] = None;
            true
        } else if self.measure.selected[0].is_some() {
            self.measure.selected[0] = None;
            true
        } else {
            false
        };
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
) -> Result<Option<SurfaceFeature>, SliceError> {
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
        return Ok(None);
    };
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
    }
    Ok(Some(feature))
}

fn closest_point(feature: &SurfaceFeature, point: Vec3) -> Vec3 {
    match feature.get_type() {
        SurfaceFeatureType::Edge => {
            let (start, end) = feature.get_edge();
            let dir = end.minus(start);
            let t = (point.minus(start).dot(dir) / dir.squared_norm()).clamp(0.0, 1.0);
            start.plus(dir.scale(t))
        }
        SurfaceFeatureType::Circle => {
            let (center, radius, normal) = feature.get_circle();
            let n = normal.normalized();
            let diff = point.minus(center);
            let planar = diff.minus(n.scale(diff.dot(n)));
            let radial = if planar.squared_norm() > 0.0 {
                planar.normalized()
            } else {
                crate::measure::get_orthogonal(n, true)
            };
            center.plus(radial.scale(radius))
        }
        SurfaceFeatureType::Plane => {
            let (_idx, normal, origin) = feature.get_plane();
            let n = normal.normalized();
            origin.plus(n.scale(point.minus(origin).dot(n)))
        }
        _ => feature.get_point(),
    }
}

fn same_feature(a: &SurfaceFeature, b: &SurfaceFeature) -> bool {
    a.get_type() == b.get_type()
        && match a.get_type() {
            SurfaceFeatureType::Point => a.get_point() == b.get_point(),
            SurfaceFeatureType::Edge => a.get_edge() == b.get_edge(),
            SurfaceFeatureType::Circle => {
                let (ac, ar, an) = a.get_circle();
                let (bc, br, bn) = b.get_circle();
                ac == bc && ar == br && an == bn
            }
            SurfaceFeatureType::Plane => {
                let (ai, an, ao) = a.get_plane();
                let (bi, bn, bo) = b.get_plane();
                ai == bi && an == bn && ao == bo
            }
            SurfaceFeatureType::Undef => true,
        }
}
