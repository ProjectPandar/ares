//! Measure tool display rows and feature view JSON (`GLGizmoMeasure` UI text).

use serde_json::{Value, json};

use crate::measure::{MeasurementResult, SurfaceFeature, SurfaceFeatureType, Vec3, types::EPSILON};

use super::{MM_TO_IN, MeasureState, Selection};

pub(super) fn units(state: &MeasureState) -> &'static str {
    if state.use_inches { " in" } else { " mm" }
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
) -> String {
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
        let (_center, radius, _normal) = feature.get_circle();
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
    let mut out = json!({
        "type": feature.get_type() as i32,
        "sourceType": source.get_type() as i32,
        "label": feature_label(feature, source, state),
        "p1": null, "p2": null, "normal": null, "radius": null,
    });
    match feature.get_type() {
        SurfaceFeatureType::Point => out["p1"] = vec3_value(feature.get_point()),
        SurfaceFeatureType::Edge => {
            let (a, b) = feature.get_edge();
            out["p1"] = vec3_value(a);
            out["p2"] = vec3_value(b);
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
    feature_value(&selection.feature, &selection.source, state)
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
        let scale = if state.use_inches { MM_TO_IN } else { 1.0 };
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
