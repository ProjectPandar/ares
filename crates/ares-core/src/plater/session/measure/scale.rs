//! Measure "Edit to scale": `GLGizmoMeasure.cpp:1320-1349` through the
//! existing world-relative scale path, updating the kept selections.

use std::collections::BTreeSet;

use crate::measure::{SurfaceFeature, SurfaceFeatureType, Vec3};
use crate::plater::SelectionKey;
use crate::{Point3d, SliceError, Transform3d};

use super::super::PlaterSession;
use super::VolumeKey;
use super::fingerprint::project_fingerprint;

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
    if let Some(overlay) = &mut selection.overlay {
        for border in &mut overlay.outline {
            for p in border {
                *p = point(delta, *p);
            }
        }
        for tri in &mut overlay.triangles {
            for p in tri {
                *p = point(delta, *p);
            }
        }
    }
}

impl PlaterSession {
    pub(super) fn update_selected_features_after(
        &mut self,
        before: &[(VolumeKey, Transform3d)],
        ratio: f64,
    ) {
        let frame = self.measure.frame;
        for selection in self.measure.selected.iter_mut().flatten() {
            let delta = selection.volume.and_then(|key| {
                let (_, old_world) = before.iter().find(|(k, _)| *k == key)?;
                let object = &self.project.objects()[key.0];
                let volume = &object.volumes()[key.2];
                let new_world = crate::plater::selection::instance_frame(
                    &self.project,
                    SelectionKey {
                        object: key.0,
                        volume: key.2,
                        instance: key.1,
                    },
                    frame,
                )
                .then(volume.transform());
                Some(new_world.then(old_world.try_inverse_affine()?))
            });
            if let Some(delta) = delta {
                transform_selection(selection, delta, ratio);
            }
        }
    }
}

impl PlaterSession {
    /// Measure Edit to scale: `selection.scale(ratio * Ones, world|relative|joint)`
    /// (`GLGizmoMeasure.cpp:1321-1345`) through the shared selection scale path,
    /// keeping the picks and transforming their features by the final world delta.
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
        let before: Vec<(VolumeKey, Transform3d)> = keys
            .iter()
            .filter_map(|&key| {
                let volume = self.project.objects().get(key.0)?.volumes().get(key.2)?;
                let world = self
                    .measured_instance(key.0, key.1)
                    .then(volume.transform());
                Some((key, world))
            })
            .collect();
        if before.len() != keys.len() {
            return Err(SliceError::InvalidInput(
                "measured volume no longer exists".into(),
            ));
        }
        let mut min_zs = self.min_zs();
        for (_, min_z) in &mut min_zs {
            *min_z = crate::plater::selection::SINKING_Z_THRESHOLD;
        }
        let selection_keys: Vec<SelectionKey> = keys
            .iter()
            .map(|&(object, instance, volume)| SelectionKey {
                object,
                volume,
                instance,
            })
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect();
        crate::plater::selection::scale_relative(
            &mut self.project,
            self.measure.selection_mode,
            &selection_keys,
            [ratio; 3],
            self.measure.frame,
        )?;
        let objects: BTreeSet<usize> = keys.iter().map(|&(object, _, _)| object).collect();
        if self.measure.selection_mode == crate::plater::SelectionMode::Volume {
            for &object in &objects {
                self.finish_parts_edit(object);
            }
        }
        self.finish_transform(&objects, min_zs);
        let frame = self.measure.frame;
        for selection in self.measure.selected.iter_mut().flatten() {
            let delta = selection.volume.and_then(|key| {
                let (_, old_world) = before.iter().find(|(k, _)| *k == key)?;
                let object = &self.project.objects()[key.0];
                let volume = &object.volumes()[key.2];
                let new_world = crate::plater::selection::instance_frame(
                    &self.project,
                    SelectionKey {
                        object: key.0,
                        volume: key.2,
                        instance: key.1,
                    },
                    frame,
                )
                .then(volume.transform());
                Some(new_world.then(old_world.try_inverse_affine()?))
            });
            if let Some(delta) = delta {
                transform_selection(selection, delta, ratio);
            }
        }
        self.measure.caches.clear();
        self.measure.fingerprint = project_fingerprint(&self.project, self.measure.frame);
        Ok(self.measure_snapshot().to_string())
    }
}
