//! Measure tool display rows, feature view and dimension labels
//! (`GLGizmoMeasure.cpp` show_selection_ui / show_distance_xyz_ui / render_dimensioning).

use serde_json::{Value, json};

use crate::measure::{
    MeasurementResult, SurfaceFeature, SurfaceFeatureType, Vec3, can_set_xyz_distance,
    get_assembly_action, get_measurement, get_orthogonal, types::EPSILON,
};

use super::select::{feature_offset, is_feature_with_center};
use super::{AssemblyMode, MM_TO_IN, MeasureMode, MeasureState, Selection};

pub(super) fn units(state: &MeasureState) -> &'static str {
    if state.use_inches { " in" } else { " mm" }
}

fn display_scale(state: &MeasureState) -> f64 {
    if state.use_inches { MM_TO_IN } else { 1.0 }
}

fn format_units(value_mm: f64, inches: bool) -> String {
    let value = if inches {
        value_mm * MM_TO_IN
    } else {
        value_mm
    };
    format!("{value:.3}")
}

fn vec3_value(v: Vec3) -> Value {
    json!([v.0[0], v.0[1], v.0[2]])
}

fn feature_label(
    feature: &SurfaceFeature,
    source: &SurfaceFeature,
    state: &MeasureState,
    is_center: bool,
) -> String {
    if is_center {
        return match source.get_type() {
            SurfaceFeatureType::Edge => "Center of edge".to_owned(),
            SurfaceFeatureType::Circle => "Center of circle".to_owned(),
            _ => "No feature".to_owned(),
        };
    }
    let kind = source.get_type();
    let feature_kind = feature.get_type();
    let mut label = match (kind, feature_kind) {
        (SurfaceFeatureType::Point, _) => "Vertex".to_owned(),
        (SurfaceFeatureType::Edge, SurfaceFeatureType::Point) => "Point on edge".to_owned(),
        (SurfaceFeatureType::Circle, SurfaceFeatureType::Point) => "Point on circle".to_owned(),
        (SurfaceFeatureType::Plane, SurfaceFeatureType::Point) => "Point on plane".to_owned(),
        (SurfaceFeatureType::Edge, _) => "Edge".to_owned(),
        (SurfaceFeatureType::Circle, _) => "Circle".to_owned(),
        (SurfaceFeatureType::Plane, _) => "Plane".to_owned(),
        _ => "No feature".to_owned(),
    };
    if feature_kind == SurfaceFeatureType::Circle {
        let (center, radius, normal) = feature.get_circle();
        let point = center.plus(get_orthogonal(normal, true).scale(radius));
        let radius = point.minus(center).norm();
        label.push_str(&format!(
            " (Diameter: {}{})",
            format_units(2.0 * radius, state.use_inches),
            units(state)
        ));
    } else if feature_kind == SurfaceFeatureType::Edge {
        let (start, end) = feature.get_edge();
        label.push_str(&format!(
            " (Length: {}{})",
            format_units(end.minus(start).norm(), state.use_inches),
            units(state)
        ));
    }
    label
}

pub(super) fn feature_value(
    feature: &SurfaceFeature,
    source: &SurfaceFeature,
    state: &MeasureState,
) -> Value {
    feature_value_with(feature, source, state, false)
}

fn feature_value_with(
    feature: &SurfaceFeature,
    source: &SurfaceFeature,
    state: &MeasureState,
    is_center: bool,
) -> Value {
    let center = if is_center {
        Some(feature.get_point())
    } else if is_feature_with_center(feature) {
        feature_offset(feature)
    } else {
        None
    };
    let mut out = json!({
        "type": feature.get_type() as i32,
        "sourceType": source.get_type() as i32,
        "label": feature_label(feature, source, state, is_center),
        "isCenter": is_center,
        "p1": null, "p2": null, "p3": null, "normal": null, "radius": null,
        "center": center.map(vec3_value),
    });
    match feature.get_type() {
        SurfaceFeatureType::Point => out["p1"] = vec3_value(feature.get_point()),
        SurfaceFeatureType::Edge => {
            let (a, b) = feature.get_edge();
            out["p1"] = vec3_value(a);
            out["p2"] = vec3_value(b);
            if let Some(extra) = feature.get_extra_point() {
                out["p3"] = vec3_value(extra);
            }
        }
        SurfaceFeatureType::Circle => {
            let (c, r, n) = feature.get_circle();
            out["p1"] = vec3_value(c);
            out["normal"] = vec3_value(n);
            out["radius"] = json!(r);
        }
        SurfaceFeatureType::Plane => {
            let (_idx, n, origin) = feature.get_plane();
            out["p1"] = vec3_value(origin);
            out["normal"] = vec3_value(n);
        }
        SurfaceFeatureType::Undef => {}
    }
    out
}

pub(super) fn feature_view(selection: &Selection, state: &MeasureState) -> Value {
    let mut out = feature_value_with(
        &selection.feature,
        &selection.source,
        state,
        selection.is_center,
    );
    if selection.is_center {
        out["sourceFeature"] =
            feature_value_with(&selection.source, &selection.source, state, false);
    } else {
        out["sourceFeature"] = Value::Null;
    }
    if let Some(overlay) = &selection.overlay {
        out["outline"] = json!(
            overlay
                .outline
                .iter()
                .map(|border| border.iter().map(|v| vec3_value(*v)).collect::<Vec<_>>())
                .collect::<Vec<_>>()
        );
        out["triangles"] = json!(
            overlay
                .triangles
                .iter()
                .map(|tri| tri.iter().map(|v| vec3_value(*v)).collect::<Vec<_>>())
                .collect::<Vec<_>>()
        );
    } else {
        out["outline"] = Value::Null;
        out["triangles"] = Value::Null;
    }
    out
}

pub(super) fn measurement_rows(measure: &MeasurementResult, state: &MeasureState) -> Vec<Value> {
    let mut rows = Vec::new();
    if let Some(angle) = measure.angle {
        let degrees = angle.angle * (180.0 / std::f64::consts::PI);
        rows.push(json!({"label": "Angle", "value": format!("{degrees:.3}°")}));
    }
    let show_strict = measure.distance_strict.is_some_and(|strict| {
        measure
            .distance_infinite
            .is_none_or(|infinite| (strict.dist - infinite.dist).abs() > EPSILON)
    });
    if let Some(distance) = measure.distance_infinite {
        let label = if show_strict {
            "Perpendicular distance"
        } else {
            "Distance"
        };
        rows.push(json!({
            "label": label,
            "value": format!("{}{}", format_units(distance.dist, state.use_inches), units(state)),
        }));
    }
    if show_strict && let Some(distance) = measure.distance_strict {
        rows.push(json!({
            "label": "Direct distance",
            "value": format!("{}{}", format_units(distance.dist, state.use_inches), units(state)),
        }));
    }
    if let Some(xyz) = measure.distance_xyz
        && xyz.norm() > EPSILON
    {
        let scale = display_scale(state);
        rows.push(json!({
            "label": "Distance XYZ",
            "value": format!(
                "X: {:.3}, Y: {:.3}, Z: {:.3}",
                xyz.0[0] * scale, xyz.0[1] * scale, xyz.0[2] * scale
            ),
        }));
    }
    rows
}

fn assembly_rows(measure: &MeasurementResult, state: &MeasureState) -> Vec<Value> {
    let mut rows = Vec::new();
    if state.assembly_mode != AssemblyMode::PointPoint {
        return rows;
    }
    let show_strict = measure.distance_strict.is_some_and(|strict| {
        measure
            .distance_infinite
            .is_none_or(|infinite| (strict.dist - infinite.dist).abs() > EPSILON)
    });
    if show_strict && let Some(distance) = measure.distance_strict {
        rows.push(json!({
            "label": "Direct distance",
            "value": format!("{}{}", format_units(distance.dist, state.use_inches), units(state)),
        }));
    }
    rows
}

fn distance_dimension(distance: &crate::measure::DistAndPoints, state: &MeasureState) -> Value {
    let value = distance.dist * display_scale(state);
    json!({
        "from": vec3_value(distance.from),
        "to": vec3_value(distance.to),
        "value": value,
        "label": format!("{}{}", format_units(distance.dist, state.use_inches), units(state)),
        "isInches": state.use_inches,
    })
}

fn dimension_value(
    state: &MeasureState,
    single_circle: Option<&Selection>,
) -> (Value, Option<Value>, f64, Option<MeasurementResult>) {
    let mut distance = Value::Null;
    let mut angle = Value::Null;
    let mut xyz = Value::Null;
    let mut buffered = [0.0; 3];
    let mut measurement = None;
    if let [Some(first), Some(second)] = &state.selected {
        let m = get_measurement(&first.feature, &second.feature, true);
        if let Some(d) = m.distance_infinite.or(m.distance_strict) {
            distance = distance_dimension(&d, state);
        }
        if let Some(a) = m.angle {
            let degrees = a.angle * (180.0 / std::f64::consts::PI);
            angle = json!({
                "center": vec3_value(a.center),
                "e1": [vec3_value(a.e1.0), vec3_value(a.e1.1)],
                "e2": [vec3_value(a.e2.0), vec3_value(a.e2.1)],
                "radius": a.radius,
                "radians": a.angle,
                "coplanar": a.coplanar,
                "label": format!("{degrees:.3}°"),
            });
        }
        if let Some(vector) = m.distance_xyz {
            let scale = display_scale(state);
            buffered = [
                vector.0[0] * scale,
                vector.0[1] * scale,
                vector.0[2] * scale,
            ];
            xyz = vec3_value(vector);
        }
        measurement = Some(m);
    } else if let Some(selection) = single_circle {
        let (center, _radius, _normal) = selection.feature.get_circle();
        let point = SurfaceFeature::point(center);
        let m = get_measurement(&selection.feature, &point, false);
        if let Some(d) = m.distance_strict.or(m.distance_infinite) {
            distance = distance_dimension(&d, state);
        }
        measurement = Some(m);
    }
    (
        json!({"distance": distance, "angle": angle, "xyz": xyz}),
        if measurement.is_some() {
            Some(json!(buffered))
        } else {
            None
        },
        (buffered[0] * buffered[0] + buffered[1] * buffered[1] + buffered[2] * buffered[2]).sqrt(),
        measurement,
    )
}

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
        .is_some_and(|((measure, first), second)| {
            let _ = measure;
            can_set_xyz_distance(&first.feature, &second.feature)
        });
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
