use super::{
    positional::{Expected::*, *},
    stock::*,
};

macro_rules! mesh_pairs {
    ($printer:ident, $profiles:ident) => {
        mod $printer {
            use super::*;
            plate_cases! {
                cube_tower: Some($profiles), None, [CUBE, TOWER] => Slice(48);
                tower_cube: Some($profiles), None, [TOWER, CUBE] => Slice(48);
                wedge_tower: Some($profiles), None, [WEDGE, TOWER] => Slice(48);
                tower_wedge: Some($profiles), None, [TOWER, WEDGE] => Slice(48);
                repeated_tower: Some($profiles), None, [TOWER, TOWER] => Slice(72);
            }
        }
    };
}

mesh_pairs!(a1, A1);
mesh_pairs!(h2d, H2D);
mesh_pairs!(mk4, MK4);
mesh_pairs!(k1, K1);
mesh_pairs!(voron_24, VORON_24);
mesh_pairs!(qidi_q1_pro, QIDI_Q1_PRO);
mesh_pairs!(neptune_4, NEPTUNE_4);
mesh_pairs!(x1_carbon, X1_CARBON);
mesh_pairs!(p1s, P1S);
mesh_pairs!(ender_3, ENDER_3);

macro_rules! placements {
    ($printer:ident, $profiles:ident, $triple:expr, $forced:expr) => {
        mod $printer {
            use super::*;
            plate_cases! {
                cube_wedge_tower: Some($profiles), None, [CUBE, WEDGE, TOWER] => $triple;
                cube_tower_wedge: Some($profiles), None, [CUBE, TOWER, WEDGE] => $triple;
                tower_cube_wedge: Some($profiles), None, [TOWER, CUBE, WEDGE] => $triple;
                keep_cube_tower: Some($profiles), Some(0), [CUBE, TOWER] => Failure(-52);
                keep_tower_cube: Some($profiles), Some(0), [TOWER, CUBE] => Failure(-52);
                force_cube_tower: Some($profiles), Some(1), [CUBE, TOWER] => $forced;
                force_tower_cube: Some($profiles), Some(1), [TOWER, CUBE] => $forced;
            }
        }
    };
}

placements!(ender_placement, ENDER_3, Slice(60), Slice(48));
placements!(carbon_placement, X1_CARBON, Slice(60), Slice(48));
placements!(kobra_placement, KOBRA_3, Failure(-52), Failure(-52));

plate_cases! {
    kobra_cube_crosses: Some(KOBRA_3), None, [CUBE, TOWER] => Failure(-52);
    kobra_cube_crosses_last: Some(KOBRA_3), None, [TOWER, CUBE] => Failure(-52);
    kobra_wedge_exclusion: Some(KOBRA_3), None, [WEDGE, TOWER] => Failure(-64);
    kobra_wedge_exclusion_last: Some(KOBRA_3), None, [TOWER, WEDGE] => Failure(-64);
    kobra_tower_path_conflict: Some(KOBRA_3), None, [TOWER, TOWER] => Failure(-101);
    three_towers: Some(ENDER_3), None, [TOWER, TOWER, TOWER] => Slice(108);
    repeated_cube: Some(ENDER_3), None, [TOWER, CUBE, CUBE] => Slice(60);
    defaults_cube_tower: None, None, [CUBE, TOWER] => Failure(-51);
    defaults_tower_cube: None, None, [TOWER, CUBE] => Failure(-51);
    defaults_towers: None, None, [TOWER, TOWER] => Failure(-51);
    defaults_short_first: None, None, [SHORT_FACE, CUBE] => Failure(-6);
    defaults_short_last: None, None, [CUBE, SHORT_FACE] => Failure(-6);
}

const EMPTY_OBJ: &str = "model-load/empty-mesh.obj";
const BAD_INDEX: &str = "model-load/out-of-range-position.obj";

plate_cases! {
    broken_before_missing: Some(ENDER_3), None, [BROKEN, MISSING, TOWER] => Failure(-6);
    broken_before_tower: Some(ENDER_3), None, [BROKEN, TOWER] => Failure(-6);
    broken_before_empty: Some(ENDER_3), None, [BROKEN, EMPTY, TOWER] => Failure(-6);
    empty_obj_before_tower: Some(ENDER_3), None, [EMPTY_OBJ, TOWER] => Failure(-6);
    short_before_tower: Some(ENDER_3), None, [SHORT_FACE, TOWER] => Failure(-6);
    short_before_cube: Some(ENDER_3), None, [SHORT_FACE, CUBE] => Failure(-6);
    invalid_vertex_before_cube: Some(ENDER_3), None, [BAD_INDEX, CUBE] => Failure(-6);
    missing_before_broken: Some(ENDER_3), None, [MISSING, BROKEN, TOWER] => Failure(-3);
    broken_after_tower: Some(ENDER_3), None, [TOWER, BROKEN] => Failure(-6);
    empty_obj_after_tower: Some(ENDER_3), None, [TOWER, EMPTY_OBJ] => Failure(-6);
    short_after_tower: Some(ENDER_3), None, [TOWER, SHORT_FACE] => Failure(-6);
    short_before_missing: Some(ENDER_3), None, [TOWER, SHORT_FACE, MISSING] => Failure(-6);
    missing_before_short: Some(ENDER_3), None, [TOWER, MISSING, SHORT_FACE] => Failure(-3);
    empty_before_broken: Some(ENDER_3), None, [TOWER, EMPTY, BROKEN] => Failure(-6);
    short_after_cube: Some(ENDER_3), None, [CUBE, SHORT_FACE] => Failure(-6);
    invalid_vertex_after_cube: Some(ENDER_3), None, [CUBE, BAD_INDEX] => Failure(-6);
}

#[test]
fn unmatched_cube_tower() {
    compare(Some(ENDER_3), 2, None, &[CUBE, TOWER], Unmatched);
}

#[test]
fn unmatched_tower_cube() {
    compare(Some(ENDER_3), 2, None, &[TOWER, CUBE], Unmatched);
}

#[test]
fn unmatched_carbon() {
    compare(Some(X1_CARBON), 2, None, &[CUBE, TOWER], Unmatched);
}

#[test]
fn unmatched_kobra() {
    compare(Some(KOBRA_3), 2, None, &[TOWER, CUBE], Unmatched);
}

#[test]
fn unmatched_short_first() {
    compare(Some(ENDER_3), 2, None, &[SHORT_FACE, CUBE], Failure(-6));
}

#[test]
fn unmatched_short_last() {
    compare(Some(ENDER_3), 2, None, &[CUBE, SHORT_FACE], Failure(-6));
}

#[test]
fn unmatched_short_defaults() {
    compare(None, 2, None, &[TOWER, SHORT_FACE], Failure(-6));
}
