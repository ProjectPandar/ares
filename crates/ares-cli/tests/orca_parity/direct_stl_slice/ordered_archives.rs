use super::{
    positional::{Expected::*, *},
    stock::*,
};

const PLAIN: &str = "export-stl-plain-raw/plain.3mf";
const MULTI: &str = "export-stl-plain-raw/multi.3mf";
const TRUNCATED: &str = "model-load/truncated.3mf";
const INCOMPLETE: &str = "model-load/incomplete-model.3mf";
const LONG_FACE: &str = "model-load/long-face.obj";

macro_rules! archive_pairs {
    ($printer:ident, $profiles:ident, $expected:expr) => {
        mod $printer {
            use super::*;
            plate_cases! {
                archive_then_stl: Some($profiles), None, [PLAIN, CUBE] => $expected;
                stl_then_archive: Some($profiles), None, [CUBE, PLAIN] => $expected;
            }
        }
    };
}

archive_pairs!(a1, A1, Slice(24));
archive_pairs!(h2d, H2D, Slice(24));
archive_pairs!(mk4, MK4, Slice(24));
archive_pairs!(k1, K1, Slice(24));
archive_pairs!(voron_24, VORON_24, Slice(24));
archive_pairs!(qidi_q1_pro, QIDI_Q1_PRO, Slice(24));
archive_pairs!(neptune_4, NEPTUNE_4, Slice(24));
archive_pairs!(x1_carbon, X1_CARBON, Slice(24));
archive_pairs!(p1s, P1S, Slice(24));
archive_pairs!(ender_3, ENDER_3, Slice(24));
archive_pairs!(kobra_3, KOBRA_3, Failure(-52));

macro_rules! placements {
    ($printer:ident, $profiles:ident, $forced:expr) => {
        mod $printer {
            use super::*;
            plate_cases! {
                keep_archive_first: Some($profiles), Some(0), [PLAIN, CUBE] => Failure(-52);
                keep_stl_first: Some($profiles), Some(0), [CUBE, PLAIN] => Failure(-52);
                force_archive_first: Some($profiles), Some(1), [PLAIN, CUBE] => $forced;
                force_stl_first: Some($profiles), Some(1), [CUBE, PLAIN] => $forced;
            }

            #[test]
            fn unmatched_archive_first() {
                compare(Some($profiles), 2, None, &[PLAIN, CUBE], Unmatched);
            }

            #[test]
            fn unmatched_stl_first() {
                compare(Some($profiles), 2, None, &[CUBE, PLAIN], Unmatched);
            }
        }
    };
}

placements!(ender_placement, ENDER_3, Slice(24));
placements!(carbon_placement, X1_CARBON, Slice(24));
placements!(kobra_placement, KOBRA_3, Failure(-52));

macro_rules! archive_objects {
    ($printer:ident, $profiles:ident) => {
        mod $printer {
            use super::*;
            plate_cases! {
                multi_stl: Some($profiles), None, [MULTI, CUBE] => Slice(36);
                stl_multi: Some($profiles), None, [CUBE, MULTI] => Slice(36);
                repeated_archive: Some($profiles), None, [PLAIN, PLAIN] => Slice(24);
                plain_multi: Some($profiles), None, [PLAIN, MULTI] => Slice(36);
                plain_obj: Some($profiles), None, [PLAIN, TOWER] => Slice(48);
                obj_plain: Some($profiles), None, [TOWER, PLAIN] => Slice(48);
                stl_obj_plain: Some($profiles), None, [CUBE, TOWER, PLAIN] => Slice(60);
                obj_plain_stl: Some($profiles), None, [TOWER, PLAIN, CUBE] => Slice(60);
                plain_stl_obj: Some($profiles), None, [PLAIN, CUBE, TOWER] => Slice(60);
            }
        }
    };
}

archive_objects!(ender_objects, ENDER_3);
archive_objects!(carbon_objects, X1_CARBON);

plate_cases! {
    stl_plain_obj: Some(ENDER_3), None, [CUBE, PLAIN, TOWER] => Slice(60);
    plain_obj_stl: Some(ENDER_3), None, [PLAIN, TOWER, CUBE] => Slice(60);
    obj_stl_plain: Some(ENDER_3), None, [TOWER, CUBE, PLAIN] => Slice(60);
    obj_plain_wedge: Some(ENDER_3), None, [TOWER, PLAIN, WEDGE] => Slice(60);
    tower_multi_tower: Some(ENDER_3), None, [TOWER, MULTI, TOWER] => Slice(96);
    repeated_multi: Some(ENDER_3), None, [MULTI, MULTI, PLAIN] => Slice(60);
    archives_around_tower: Some(ENDER_3), None, [PLAIN, TOWER, MULTI] => Slice(72);
    multi_tower: Some(ENDER_3), None, [MULTI, TOWER] => Slice(60);
    kobra_multi_stl: Some(KOBRA_3), None, [MULTI, CUBE] => Failure(-52);
    kobra_stl_multi: Some(KOBRA_3), None, [CUBE, MULTI] => Failure(-52);
    kobra_repeat_exclusion: Some(KOBRA_3), None, [PLAIN, PLAIN] => Failure(-64);
    kobra_multi_exclusion: Some(KOBRA_3), None, [PLAIN, MULTI] => Failure(-64);
    kobra_plain_obj: Some(KOBRA_3), None, [PLAIN, TOWER] => Failure(-64);
    kobra_obj_plain: Some(KOBRA_3), None, [TOWER, PLAIN] => Failure(-64);
    kobra_stl_obj_plain: Some(KOBRA_3), None, [CUBE, TOWER, PLAIN] => Failure(-52);
    kobra_obj_plain_stl: Some(KOBRA_3), None, [TOWER, PLAIN, CUBE] => Failure(-52);
    kobra_plain_stl_obj: Some(KOBRA_3), None, [PLAIN, CUBE, TOWER] => Failure(-52);
    defaults_plain_stl: None, None, [PLAIN, CUBE] => Failure(-51);
    defaults_stl_plain: None, None, [CUBE, PLAIN] => Failure(-51);
    defaults_obj_plain: None, None, [TOWER, PLAIN] => Failure(-51);
    defaults_obj_stl_plain: None, None, [TOWER, CUBE, PLAIN] => Failure(-51);
}

plate_cases! {
    truncated_first: Some(ENDER_3), None, [TRUNCATED, CUBE] => Failure(-6);
    truncated_last: Some(ENDER_3), None, [CUBE, TRUNCATED] => Failure(-6);
    incomplete_first: Some(ENDER_3), None, [INCOMPLETE, CUBE] => Failure(-6);
    incomplete_last: Some(ENDER_3), None, [CUBE, INCOMPLETE] => Failure(-6);
    obj_then_truncated: Some(ENDER_3), None, [TOWER, TRUNCATED] => Failure(-6);
    truncated_then_obj: Some(ENDER_3), None, [TRUNCATED, TOWER] => Failure(-6);
    incomplete_after_obj: Some(ENDER_3), None, [PLAIN, TOWER, INCOMPLETE] => Failure(-6);
    incomplete_before_obj: Some(ENDER_3), None, [INCOMPLETE, TOWER, PLAIN] => Failure(-6);
    short_before_truncated: Some(ENDER_3), None, [CUBE, SHORT_FACE, TRUNCATED] => Failure(-6);
    truncated_before_short: Some(ENDER_3), None, [CUBE, TRUNCATED, SHORT_FACE] => Failure(-6);
    truncated_before_incomplete: Some(ENDER_3), None, [TRUNCATED, INCOMPLETE, SHORT_FACE] => Failure(-6);
    short_before_incomplete: Some(ENDER_3), None, [SHORT_FACE, INCOMPLETE, TRUNCATED] => Failure(-6);
    long_face_first: Some(ENDER_3), None, [LONG_FACE, PLAIN] => Failure(-6);
    long_face_last: Some(ENDER_3), None, [PLAIN, LONG_FACE] => Failure(-6);
    missing_before_truncated: Some(ENDER_3), None, [PLAIN, MISSING, TRUNCATED] => Failure(-3);
    truncated_before_missing: Some(ENDER_3), None, [PLAIN, TRUNCATED, MISSING] => Failure(-6);
    empty_stl_last: Some(ENDER_3), None, [PLAIN, EMPTY] => Failure(-6);
    empty_stl_first: Some(ENDER_3), None, [EMPTY, PLAIN] => Failure(-6);
    defaults_truncated_first: None, None, [TRUNCATED, CUBE] => Failure(-6);
    defaults_truncated_last: None, None, [CUBE, TRUNCATED] => Failure(-6);
    defaults_incomplete_last: None, None, [TOWER, INCOMPLETE] => Failure(-6);
    defaults_incomplete_first: None, None, [INCOMPLETE, TOWER] => Failure(-6);
}

#[test]
fn all_plates_with_multi_and_stl_defaults() {
    compare(None, 0, None, &[MULTI, CUBE], Failure(-51));
}

#[test]
fn first_plate_with_repeated_archive_defaults() {
    compare(None, 1, None, &[PLAIN, PLAIN], Failure(-51));
}

#[test]
fn unmatched_truncated_first() {
    compare(Some(ENDER_3), 2, None, &[TRUNCATED, CUBE], Failure(-6));
}

#[test]
fn unmatched_truncated_last() {
    compare(Some(ENDER_3), 2, None, &[CUBE, TRUNCATED], Failure(-6));
}
