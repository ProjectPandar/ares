//! Feature kind gates and matrix helpers for Assembly actions
//! (`GLGizmoMeasure.cpp:2530-2756`).

use crate::Transform3d;
use crate::measure::{SurfaceFeature, SurfaceFeatureType};

use super::{AssemblyMode, MeasureMode, MeasureState, Selection, VolumeKey};

pub(super) const EPSILON: f64 = 1e-4;

pub(super) fn pick_allowed(mode: MeasureMode, assembly: AssemblyMode, item: &Selection) -> bool {
    if mode == MeasureMode::OnlyMeasure {
        return true;
    }
    match assembly {
        AssemblyMode::FaceFace => item.feature.get_type() == SurfaceFeatureType::Plane,
        AssemblyMode::PointPoint => matches!(
            item.feature.get_type(),
            SurfaceFeatureType::Point | SurfaceFeatureType::Circle
        ),
    }
}

pub(super) fn hover_allowed(
    mode: MeasureMode,
    assembly: AssemblyMode,
    feature: &SurfaceFeature,
) -> bool {
    if mode == MeasureMode::OnlyMeasure {
        return true;
    }
    match assembly {
        AssemblyMode::FaceFace => feature.get_type() == SurfaceFeatureType::Plane,
        AssemblyMode::PointPoint => matches!(
            feature.get_type(),
            SurfaceFeatureType::Point
                | SurfaceFeatureType::Circle
                | SurfaceFeatureType::Plane
                | SurfaceFeatureType::Edge
        ),
    }
}

pub(super) fn hit_volumes(state: &MeasureState) -> Vec<VolumeKey> {
    let mut volumes = Vec::new();
    for selection in state.selected.iter().flatten() {
        if let Some(key) = selection.volume
            && !volumes.contains(&key)
        {
            volumes.push(key);
        }
    }
    volumes
}

pub(super) fn same_model_object(state: &MeasureState) -> bool {
    let volumes = hit_volumes(state);
    volumes.len() == 2 && volumes[0].0 == volumes[1].0
}

pub(super) fn linear_matrix(matrix: [[f64; 4]; 4]) -> [[f64; 3]; 3] {
    std::array::from_fn(|r| std::array::from_fn(|c| matrix[r][c]))
}

pub(super) fn multiply3(a: [[f64; 3]; 3], b: [[f64; 3]; 3]) -> [[f64; 3]; 3] {
    std::array::from_fn(|i| {
        std::array::from_fn(|j| a[i][0] * b[0][j] + a[i][1] * b[1][j] + a[i][2] * b[2][j])
    })
}

pub(super) fn translation(transform: Transform3d) -> [f64; 3] {
    let m = transform.as_matrix();
    [m[0][3], m[1][3], m[2][3]]
}
