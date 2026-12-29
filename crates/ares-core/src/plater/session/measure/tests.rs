//! Selection identity, centre switching and reset-tip tests (`GLGizmoMeasure.cpp:245-400`).

use super::{MeasureState, Selection};
use crate::measure::{SurfaceFeature, Vec3};

fn selection(source: SurfaceFeature, feature: SurfaceFeature) -> Selection {
    Selection {
        is_center: false,
        source,
        feature,
        volume: None,
        overlay: None,
    }
}

#[test]
fn reversed_edge_from_neighbouring_face_is_the_same_item() {
    let edge = SurfaceFeature::edge(Vec3::new(0.0, 0.0, 0.0), Vec3::new(1.0, 0.0, 0.0), None);
    let reversed = SurfaceFeature::edge(Vec3::new(1.0, 0.0, 0.0), Vec3::new(0.0, 0.0, 0.0), None);
    assert_eq!(edge, reversed);
    let mut state = MeasureState::default();
    state.apply_item(selection(edge.clone(), edge));
    state.apply_item(selection(reversed.clone(), reversed));
    assert!(state.selected[0].is_none());
    assert!(state.selected[1].is_none());
}

#[test]
fn circle_picked_twice_is_deselected() {
    let circle = SurfaceFeature::circle(Vec3::new(2.0, 3.0, 4.0), Vec3::new(0.0, 0.0, 1.0), 5.0);
    let mut state = MeasureState::default();
    state.apply_item(selection(circle.clone(), circle.clone()));
    state.apply_item(selection(circle.clone(), circle));
    assert!(state.selected[0].is_none());
}

#[test]
fn point_on_edge_and_vertex_at_same_place_are_different_sources() {
    let edge = SurfaceFeature::edge(Vec3::new(0.0, 0.0, 0.0), Vec3::new(1.0, 0.0, 0.0), None);
    let point = Vec3::new(0.5, 0.0, 0.0);
    let on_edge = SurfaceFeature::point(point);
    let vertex = SurfaceFeature::point(point);
    let mut state = MeasureState::default();
    state.apply_item(selection(edge, on_edge.clone()));
    state.apply_item(selection(vertex.clone(), vertex));
    assert!(state.selected[0].is_some());
    assert!(state.selected[1].is_some());
}

#[test]
fn center_switches_with_its_feature_and_promotes_second() {
    let circle = SurfaceFeature::circle(Vec3::new(1.0, 2.0, 3.0), Vec3::new(0.0, 0.0, 1.0), 4.0);
    let mut state = MeasureState::default();
    state.apply_item(selection(circle.clone(), circle.clone()));
    let center = Selection {
        is_center: true,
        source: circle.clone(),
        feature: SurfaceFeature::point(Vec3::new(1.0, 2.0, 3.0)),
        volume: None,
        overlay: None,
    };
    state.apply_item(center);
    assert!(state.selected[0].as_ref().unwrap().is_center);
    state.apply_item(selection(circle.clone(), circle.clone()));
    assert!(!state.selected[0].as_ref().unwrap().is_center);
    let edge = SurfaceFeature::edge(Vec3::new(0.0, 0.0, 0.0), Vec3::new(1.0, 0.0, 0.0), None);
    state.apply_item(selection(edge.clone(), edge.clone()));
    state.apply_item(selection(circle.clone(), circle));
    assert!(state.reset_tip);
    assert!(
        state.selected[0]
            .as_ref()
            .is_some_and(|item| item.feature == edge)
    );
    assert!(state.selected[1].is_none());
    state.apply_item(selection(edge.clone(), edge));
    assert!(state.selected[0].is_none());
    assert!(!state.reset_tip);
}
