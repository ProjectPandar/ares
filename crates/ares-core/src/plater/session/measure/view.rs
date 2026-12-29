//! Measure tool snapshot facts (`GLGizmoMeasure.cpp` show_selection_ui).

#[path = "view_facts.rs"]
mod facts;
pub(super) use facts::*;

use serde_json::{Value, json};

use crate::measure::{
    SurfaceFeatureType, Vec3, can_set_xyz_distance, get_assembly_action, get_measurement,
};

use super::{AssemblyMode, MeasureMode, MeasureState};

pub(super) fn snapshot(state: &MeasureState) -> Value {
    let selection: Vec<Value> = state
        .selected
        .iter()
        .map(|item| {
            item.as_ref()
                .map_or(Value::Null, |s| feature_view(s, state))
        })
        .collect();
    let single_circle = state.selected[0]
        .as_ref()
        .filter(|s| !s.is_center && s.feature.get_type() == SurfaceFeatureType::Circle);
    let (mut dimension, buffered_distance, buffered_norm, _measurement) =
        dimension_value(state, single_circle);
    let assembly = state.mode == MeasureMode::OnlyAssembly;
    let mut rows = Vec::new();
    let mut selected_measure = None;
    if let [Some(first), Some(second)] = &state.selected {
        selected_measure = Some(get_measurement(&first.feature, &second.feature, true));
    }
    if let Some(measure) = &selected_measure {
        rows = if assembly {
            assembly_rows(measure, state)
        } else {
            measurement_rows(measure, state)
        };
    }
    let mut hit_volumes: Vec<super::VolumeKey> = Vec::new();
    for selection in state.selected.iter().flatten() {
        if let Some(key) = selection.volume
            && !hit_volumes.contains(&key)
        {
            hit_volumes.push(key);
        }
    }
    let same_model_object = hit_volumes.len() == 2 && hit_volumes[0].0 == hit_volumes[1].0;
    let can_xyz = selected_measure
        .as_ref()
        .zip(state.selected[0].as_ref())
        .zip(state.selected[1].as_ref())
        .is_some_and(|((_, first), second)| can_set_xyz_distance(&first.feature, &second.feature));
    let xyz_enabled = if assembly {
        [
            hit_volumes.len() == 2 && can_xyz,
            hit_volumes.len() == 2 && can_xyz,
            hit_volumes.len() == 2 && same_model_object && can_xyz,
        ]
    } else {
        [false, false, false]
    };
    let mut display_buffer = buffered_distance.clone();
    if assembly && let Some(measure) = &selected_measure {
        let vector = measure
            .distance_xyz
            .or_else(|| measure.distance_infinite.map(|d| d.to.minus(d.from)))
            .or_else(|| measure.distance_strict.map(|d| d.to.minus(d.from)))
            .unwrap_or(Vec3::ZERO);
        let scale = display_scale(state);
        display_buffer = Some(json!([
            vector.0[0] * scale,
            vector.0[1] * scale,
            vector.0[2] * scale
        ]));
    }
    let buffer_visible = if assembly {
        let norm = display_buffer
            .as_ref()
            .and_then(|v| v.as_array())
            .map(|a| {
                a.iter()
                    .filter_map(|x| x.as_f64())
                    .map(|x| x * x)
                    .sum::<f64>()
                    .sqrt()
            })
            .unwrap_or(0.0);
        norm > 0.01 && !(state.assembly_mode == AssemblyMode::FaceFace)
    } else {
        buffered_norm > 0.01
    };
    let has_distance = !dimension["distance"].is_null();
    let can_edit_scale = !assembly && has_distance && hit_volumes.len() == 1;
    if let Some(d) = dimension.get_mut("distance").filter(|d| !d.is_null()) {
        d["canEditScale"] = json!(can_edit_scale);
    }
    let action = selected_measure.as_ref().and_then(|_| {
        Some(get_assembly_action(
            &state.selected[0].as_ref()?.feature,
            &state.selected[1].as_ref()?.feature,
        ))
    });
    let scale = display_scale(state);
    let parallel_distance = action
        .as_ref()
        .map_or(0.0, |a| f64::from(a.parallel_distance) * scale);
    let (tip, captions) = match (state.mode, state.assembly_mode) {
        (MeasureMode::OnlyMeasure, _) => (
            "Click a vertex, edge, circle or plane. Shift+Click selects a point on it.".to_owned(),
            ["Selection 1", "Selection 2"],
        ),
        (MeasureMode::OnlyAssembly, AssemblyMode::FaceFace) => (
            "Select 2 faces on objects and\nmake objects assemble together.".to_owned(),
            ["Face 1 (Fixed)", "Face 2 (Moving)"],
        ),
        (MeasureMode::OnlyAssembly, AssemblyMode::PointPoint) => (
            "Select 2 points or circles on objects and\nspecify distance between them.".to_owned(),
            ["Point 1 (Fixed)", "Point 2 (Moving)"],
        ),
    };
    let mut warnings = Vec::new();
    if assembly {
        if hit_volumes.len() == 1 {
            warnings.push("Warning: please select two different meshes.".to_owned());
        }
        if state.wrong_feature {
            warnings.push(match state.assembly_mode {
                AssemblyMode::FaceFace => "Warning: please select Plane's feature.".to_owned(),
                AssemblyMode::PointPoint => {
                    "Warning: please select Point's or Circle's feature.".to_owned()
                }
            });
        }
        if hit_volumes.len() == 2 && !same_model_object {
            warnings.push("Warning: It is recommended to assemble objects first,\nbecause they are restricted to the bed\nand only parts can be lifted.".to_owned());
        }
    }
    json!({
        "selection": selection,
        "rows": rows,
        "canSetXyzDistance": if assembly { can_xyz } else { false },
        "xyzEnabled": xyz_enabled,
        "useInches": state.use_inches,
        "units": units(state),
        "dimension": dimension,
        "bufferedDistance": if buffer_visible { json!(display_buffer) } else { Value::Null },
        "canEditScale": can_edit_scale,
        "hitVolumes": hit_volumes.len(),
        "showResetTip": state.reset_tip && state.selected[0].is_some(),
        "tool": if assembly { "assemble" } else { "measure" },
        "assemblyMode": match state.assembly_mode { AssemblyMode::FaceFace => "face", AssemblyMode::PointPoint => "point" },
        "tip": tip,
        "captions": captions,
        "warnings": warnings,
        "sameModelObject": same_model_object,
        "parallelDistance": parallel_distance,
        "assemblyAction": action.as_ref().map(|a| json!({
            "canSetToParallel": a.can_set_to_parallel,
            "canSetToCenterCoincidence": a.can_set_to_center_coincidence,
            "hasParallelDistance": a.has_parallel_distance,
            "canAroundCenterOfFaces": a.can_around_center_of_faces,
        })),
    })
}
