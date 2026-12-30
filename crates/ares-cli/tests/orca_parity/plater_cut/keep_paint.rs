//! `CutUtils.cpp:293-305` painting preservation.

use super::keep_paint_support::{
    MULTIVOLUME, PRISM, TWO_INSTANCES, assert_paint_matches, painted, plane_request,
    plane_request_at, read,
};
use ares_core::{ConfigOverrides, PlaterSession, paint_summary};

#[test]
fn cut_keeps_all_facet_paint_on_both_halves_and_parts() {
    let input = painted(&read(PRISM));
    assert_paint_matches(
        &input,
        |session| {
            session.cut((0, 0), 5.0, [true, true], true).unwrap();
        },
        plane_request(true, false),
    );
    assert_paint_matches(
        &input,
        |session| {
            session.cut_to_parts((0, 0), 5.0, true).unwrap();
        },
        plane_request(true, true),
    );
}

#[test]
fn cut_without_keep_paint_removes_paint_like_original() {
    let input = painted(&read(PRISM));
    assert_paint_matches(
        &input,
        |session| {
            session.cut((0, 0), 5.0, [true, true], false).unwrap();
        },
        plane_request(false, false),
    );
    assert_paint_matches(
        &input,
        |session| {
            session.cut_to_parts((0, 0), 5.0, false).unwrap();
        },
        plane_request(false, true),
    );
    let mut session = PlaterSession::load(input).unwrap();
    session.cut((0, 0), 5.0, [true, true], false).unwrap();
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    let summary =
        paint_summary(&PlaterSession::load(saved).unwrap().project().clone(), &[]).unwrap();
    let painted: u64 = summary["objects"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|object| object["volumes"].as_array().unwrap())
        .map(|volume| volume["painted_facets_total"].as_u64().unwrap())
        .sum();
    assert_eq!(painted, 0, "KeepPaint off must discard facet paint");
}

#[test]
fn cut_keeps_facet_paint_on_painted_multi_volume_and_multi_instance() {
    let multi_instance = painted(&read(TWO_INSTANCES));
    assert_paint_matches(
        &multi_instance,
        |session| {
            session.cut((0, 0), 5.0, [true, true], true).unwrap();
        },
        plane_request_at([80.0, 50.0, 5.0], true, false),
    );
    let multi_volume = painted(&read(MULTIVOLUME));
    assert_paint_matches(
        &multi_volume,
        |session| {
            session.cut((0, 0), 5.0, [true, true], true).unwrap();
        },
        plane_request_at([80.0, 50.0, 5.0], true, false),
    );
}
