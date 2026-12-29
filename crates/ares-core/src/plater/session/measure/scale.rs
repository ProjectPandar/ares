//! Measure "Edit to scale": `GLGizmoMeasure.cpp:1320-1349` through the
//! existing world-relative scale path, updating the kept selections.

use std::collections::BTreeSet;

use crate::measure::{SurfaceFeature, SurfaceFeatureType, Vec3};
use crate::plater::eigen::{scale_transform, translation_transform};
use crate::plater::selection::{SyncRotationType, synchronize_unselected_instances};
use crate::{Point3d, Project, SliceError, Transform3d};

use super::super::PlaterSession;
use super::VolumeKey;
use super::fingerprint::project_fingerprint;

fn selected_pivot(project: &Project, keys: &BTreeSet<VolumeKey>) -> Option<[f64; 3]> {
    let mut points = Vec::new();
    for &key in keys {
        let volume = project.objects().get(key.0)?.volumes().get(key.2)?;
        let world = project.objects()[key.0]
            .instances()
            .get(key.1)?
            .transform()
            .then(volume.transform());
        for vertex in volume.mesh().vertices() {
            let p = world.transform_point(*vertex);
            points.push(Point3d::new(p.x, p.y, p.z));
        }
    }
    if points.is_empty() {
        return None;
    }
    let mut min = [f64::MAX; 3];
    let mut max = [f64::MIN; 3];
    for p in points {
        for (axis, value) in [p.x, p.y, p.z].into_iter().enumerate() {
            min[axis] = min[axis].min(value);
            max[axis] = max[axis].max(value);
        }
    }
    Some(std::array::from_fn(|axis| 0.5 * (min[axis] + max[axis])))
}

fn transform_feature(feature: &mut SurfaceFeature, delta: Transform3d) {
    match feature.get_type() {
        SurfaceFeatureType::Point => {
            feature.pt1 = point(delta, feature.pt1);
        }
        SurfaceFeatureType::Edge => {
            feature.pt1 = point(delta, feature.pt1);
            feature.pt2 = point(delta, feature.pt2);
            if let Some(extra) = feature.pt3 {
                feature.pt3 = Some(point(delta, extra));
            }
        }
        SurfaceFeatureType::Circle => {
            feature.pt1 = point(delta, feature.pt1);
            feature.pt2 = normal(delta, feature.pt2);
        }
        SurfaceFeatureType::Plane => {
            feature.pt1 = normal(delta, feature.pt1);
            feature.pt2 = point(delta, feature.pt2);
        }
        SurfaceFeatureType::Undef => {}
    }
}

fn point(tran: Transform3d, v: Vec3) -> Vec3 {
    let p = tran.transform_point(Point3d::new(v.0[0], v.0[1], v.0[2]));
    Vec3::new(p.x, p.y, p.z)
}

fn normal(tran: Transform3d, v: Vec3) -> Vec3 {
    let cm = tran.without_translation().to_column_major();
    Vec3::new(
        cm[0] * v.0[0] + cm[4] * v.0[1] + cm[8] * v.0[2],
        cm[1] * v.0[0] + cm[5] * v.0[1] + cm[9] * v.0[2],
        cm[2] * v.0[0] + cm[6] * v.0[1] + cm[10] * v.0[2],
    )
    .normalized()
}

fn transform_selection(selection: &mut super::Selection, delta: Transform3d, ratio: f64) {
    transform_feature(&mut selection.source, delta);
    if selection.source.kind == SurfaceFeatureType::Circle {
        selection.source.value *= ratio;
    }
    if selection.is_center {
        selection.feature = SurfaceFeature::point(
            super::select::feature_offset(&selection.source).unwrap_or(Vec3::ZERO),
        );
    } else {
        transform_feature(&mut selection.feature, delta);
        if selection.feature.kind == SurfaceFeatureType::Circle {
            selection.feature.value *= ratio;
        }
    }
    if let Some(outline) = &mut selection.outline {
        for border in outline {
            for p in border {
                *p = point(delta, *p);
            }
        }
    }
}

impl PlaterSession {
    /// Scale the selected volumes by `ratio` about their joint bounding-box centre,
    /// one canvas scale step; `MeasureState` keeps and transforms its selections.
    pub fn measure_scale(&mut self, ratio: f64) -> Result<String, SliceError> {
        if !ratio.is_finite() || ratio <= 0.0 {
            return Err(SliceError::InvalidInput(
                "scale ratio must be finite and positive".into(),
            ));
        }
        let keys: BTreeSet<VolumeKey> = self.measure.allowed.iter().flatten().copied().collect();
        if keys.is_empty() {
            return Ok(self.measure_snapshot().to_string());
        }
        let pivot = selected_pivot(&self.project, &keys)
            .ok_or_else(|| SliceError::InvalidInput("measured volume no longer exists".into()))?;
        let instances: BTreeSet<(usize, usize)> = keys.iter().map(|&(o, i, _)| (o, i)).collect();
        let before: Vec<(VolumeKey, Transform3d)> = keys
            .iter()
            .filter_map(|&key| {
                let volume = self.project.objects().get(key.0)?.volumes().get(key.2)?;
                let world = self.project.objects()[key.0]
                    .instances()
                    .get(key.1)?
                    .transform()
                    .then(volume.transform());
                Some((key, world))
            })
            .collect();
        let min_zs = self.min_zs();
        let trafo = translation_transform(pivot)
            .then(scale_transform([ratio, ratio, ratio]))
            .then(translation_transform(pivot.map(|value| -value)));
        let mut old_transforms = Vec::new();
        for &(object, instance) in &instances {
            let old = self.project.objects()[object].instances()[instance].transform();
            self.project
                .set_instance_transform(object, instance, trafo.then(old));
            old_transforms.push(((object, instance), old));
        }
        synchronize_unselected_instances(
            &mut self.project,
            &old_transforms,
            SyncRotationType::General,
        );
        let objects: BTreeSet<usize> = instances.iter().map(|&(o, _)| o).collect();
        self.finish_transform(&objects, min_zs);
        for selection in self.measure.selected.iter_mut().flatten() {
            let delta = selection.volume.and_then(|key| {
                let (_, old_world) = before.iter().find(|(k, _)| *k == key)?;
                let object = &self.project.objects()[key.0];
                let volume = &object.volumes()[key.2];
                let new_world = object.instances()[key.1]
                    .transform()
                    .then(volume.transform());
                Some(new_world.then(old_world.try_inverse_affine()?))
            });
            if let Some(delta) = delta {
                transform_selection(selection, delta, ratio);
            }
        }
        self.measure.caches.clear();
        self.measure.fingerprint = project_fingerprint(&self.project);
        Ok(self.measure_snapshot().to_string())
    }
}
