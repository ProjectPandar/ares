//! Selected feature items, centre offsets and the upstream Item equality
//! (`Measure.hpp:70-87`, `GLGizmoMeasure.hpp:110-146`, `GLGizmoMeasure.cpp:245-400`).

use crate::measure::{SurfaceFeature, SurfaceFeatureType, Vec3, get_orthogonal};

use super::{MeasureState, Selection, VolumeKey};

impl PartialEq for Selection {
    fn eq(&self, other: &Self) -> bool {
        self.is_center == other.is_center
            && self.source == other.source
            && self.feature == other.feature
    }
}

pub(super) fn is_feature_with_center(feature: &SurfaceFeature) -> bool {
    feature.get_type() == SurfaceFeatureType::Circle
        || (feature.get_type() == SurfaceFeatureType::Edge && feature.get_extra_point().is_some())
}

pub(super) fn feature_offset(feature: &SurfaceFeature) -> Option<Vec3> {
    match feature.get_type() {
        SurfaceFeatureType::Circle => Some(feature.get_circle().0),
        SurfaceFeatureType::Edge => Some(feature.get_extra_point().unwrap_or_else(|| {
            let (a, b) = feature.get_edge();
            a.plus(b).scale(0.5)
        })),
        SurfaceFeatureType::Point => Some(feature.get_point()),
        _ => None,
    }
}

pub(super) fn item_at(
    feature: SurfaceFeature,
    volume: Option<VolumeKey>,
    overlay: Option<super::PlaneOverlay>,
    point_selection: bool,
) -> Selection {
    if point_selection {
        let snapped = closest_point(&feature, feature.get_point());
        Selection {
            is_center: false,
            source: feature,
            feature: SurfaceFeature::point(snapped),
            volume,
            overlay: None,
        }
    } else {
        Selection {
            is_center: false,
            source: feature.clone(),
            feature,
            volume,
            overlay,
        }
    }
}

pub(super) fn item_point_on(
    feature: SurfaceFeature,
    point: Vec3,
    volume: Option<VolumeKey>,
) -> Selection {
    let snapped = closest_point(&feature, point);
    Selection {
        is_center: false,
        source: feature,
        feature: SurfaceFeature::point(snapped),
        volume,
        overlay: None,
    }
}

pub(super) fn closest_point(feature: &SurfaceFeature, point: Vec3) -> Vec3 {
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
                get_orthogonal(n, true)
            };
            center.plus(radial.scale(radius))
        }
        SurfaceFeatureType::Plane => {
            let (_idx, normal, origin) = feature.get_plane();
            let n = normal.normalized();
            point.minus(n.scale(point.minus(origin).dot(n)))
        }
        _ => feature.get_point(),
    }
}

impl MeasureState {
    /// `SelectedFeatures::Item` detect_current_item for a hovered selection sphere.
    pub(super) fn center_item(&self, slot: usize) -> Option<Selection> {
        let current = self.selected.get(slot)?.as_ref()?;
        if current.is_center {
            Some(Selection {
                is_center: true,
                source: current.source.clone(),
                feature: SurfaceFeature::point(feature_offset(&current.source)?),
                volume: current.volume,
                overlay: None,
            })
        } else if is_feature_with_center(&current.feature) {
            Some(Selection {
                is_center: true,
                source: current.feature.clone(),
                feature: SurfaceFeature::point(feature_offset(&current.feature)?),
                volume: current.volume,
                overlay: None,
            })
        } else {
            Some(current.clone())
        }
    }

    /// `GLGizmoMeasure::on_mouse` LeftDown selection rules (:322-399).
    pub(super) fn apply_item(&mut self, item: Selection) {
        if self.selected[0].is_none() {
            self.selected[0] = Some(item);
            return;
        }
        let first_same = self.selected[0].as_ref() == Some(&item);
        if first_same {
            if self.selected[1].is_some() {
                self.selected[0] = self.selected[1].take();
                self.reset_tip = true;
            } else {
                self.selected[0] = None;
                self.reset_tip = false;
            }
            return;
        }
        let mut processed = false;
        if item.is_center {
            if self.selected[0]
                .as_ref()
                .is_some_and(|s| s.feature == item.source)
            {
                self.selected[0] = Some(item.clone());
                processed = true;
            } else if self.selected[1]
                .as_ref()
                .is_some_and(|s| s.feature == item.source)
            {
                self.selected[1] = Some(item.clone());
                processed = true;
            }
        } else if is_feature_with_center(&item.feature) {
            if self.selected[0]
                .as_ref()
                .is_some_and(|s| s.is_center && s.source == item.feature)
            {
                self.selected[0] = Some(item.clone());
                processed = true;
            } else if self.selected[1]
                .as_ref()
                .is_some_and(|s| s.is_center && s.source == item.feature)
            {
                self.selected[1] = Some(item.clone());
                processed = true;
            }
        }
        if processed {
            return;
        }
        if self.selected[1].as_ref() == Some(&item) {
            self.selected[1] = None;
        } else {
            self.selected[1] = Some(item);
        }
    }
}
