use super::{
    positional::{Expected::*, *},
    stock::*,
};

const SAVED_B: &str = "mesh-edge-pairing/cube-control.3mf";
const SAVED_T: &str = "custom-gcode-overview/two-plates.3mf";
const SAVED_X: &str = "bbl-layer-object-labels/two-object.3mf";
const PLAIN: &str = "export-stl-plain-raw/plain.3mf";
const TRUNCATED: &str = "model-load/truncated.3mf";
const INCOMPLETE: &str = "model-load/incomplete-model.3mf";

plate_cases! {
    saved_then_stl: Some(ENDER_3), None, [SAVED_B, CUBE] => Slice(24);
    saved_then_stl_x1c: Some(X1_CARBON), None, [SAVED_B, CUBE] => Slice(24);
    saved_then_stl_defaults: None, None, [SAVED_B, CUBE] => Slice(24);
    saved_then_two_stl: Some(ENDER_3), None, [SAVED_B, CUBE, CUBE] => Slice(36);
    saved_then_plain: Some(ENDER_3), None, [SAVED_B, PLAIN] => Slice(24);
    saved_then_stl_obj: Some(ENDER_3), None, [SAVED_B, CUBE, TOWER] => Slice(60);
    stl_then_saved: Some(ENDER_3), None, [CUBE, SAVED_B] => Failure(-4);
    saved_stl_then_saved: Some(ENDER_3), None, [SAVED_B, CUBE, SAVED_B] => Failure(-4);
    stl_then_saved_two_plates: Some(ENDER_3), None, [CUBE, SAVED_T] => Failure(-4);
    stl_then_saved_two_objects: Some(X1_CARBON), None, [CUBE, SAVED_X] => Failure(-4);
    saved_then_saved: None, None, [SAVED_B, SAVED_T] => Failure(-4);
    saved_then_truncated: Some(ENDER_3), None, [SAVED_B, TRUNCATED] => Failure(-6);
    saved_then_incomplete: Some(ENDER_3), None, [SAVED_B, INCOMPLETE] => Failure(-6);
    saved_then_short: Some(ENDER_3), None, [SAVED_B, SHORT_FACE] => Failure(-6);
    saved_then_missing: Some(ENDER_3), None, [SAVED_B, MISSING] => Failure(-3);
    saved_missing_then_saved: Some(ENDER_3), None, [SAVED_B, MISSING, SAVED_B] => Failure(-3);
    saved_then_plain_then_saved: Some(ENDER_3), None, [SAVED_B, PLAIN, SAVED_B] => Failure(-4);
}

#[test]
fn saved_keeps_archive_without_arrange() {
    compare(Some(ENDER_3), 0, Some(0), &[SAVED_B, CUBE], Failure(-52));
}

#[test]
fn saved_forces_arrange_with_flag() {
    compare(Some(ENDER_3), 0, Some(1), &[SAVED_B, CUBE], Slice(24));
}

#[test]
fn saved_arrangement_keeps_small_bed_boundary() {
    compare(Some(KOBRA_3), 0, None, &[SAVED_B, CUBE], Failure(-52));
}

#[test]
fn saved_bed_boundary_without_arrange() {
    compare(Some(ENDER_3), 0, Some(0), &[SAVED_B, CUBE], Failure(-52));
}
