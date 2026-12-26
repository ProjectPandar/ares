use super::fixtures::{circular_area, rewrite_settings, with_large_bed, with_transform};
use crate::runner::{
    native_api_cli::sha,
    native_stream_case::{self, OverrideCase},
};
use serde_json::json;

const UPSTREAM: (&str, &[&str]) = (
    "large-bed-single-coordinate-scale",
    &[
        "libslic3r.h:65-67,80,87-95,109",
        "libslic3r.cpp:3",
        "src/slic3r/GUI/Plater.cpp:15005-15010",
    ],
);

const CUBE: &[u8] =
    include_bytes!("../../../../../../tests/parity/mesh-edge-pairing/cube-control.3mf");
const MK4_STOCK: &[u8] =
    include_bytes!("../../../../../../tests/parity/adaptive-cubic-bodies/mk4-stock.3mf");
const ARC_MK4: &[u8] =
    include_bytes!("../../../../../../tests/parity/normal-raft-interface-arcs/mk4-enabled.3mf");
const SUPPORT_MK4: &[u8] =
    include_bytes!("../../../../../../tests/parity/organic-support-first-layer/mk4-no-raft.3mf");
const TOWER_TWO_FILAMENTS: &[u8] = include_bytes!(
    "../../../../../../tests/parity/painted-fuzzy/stock-fuzzy-painted-prime-tower-two-filaments.3mf"
);
const BY_OBJECT: &[u8] =
    include_bytes!("../../../../../../tests/parity/filament-group-sequential/by-object.3mf");

fn check(label: &str, input: &[u8], options: &[&str], overrides: ares_core::ConfigOverrides) {
    let digest = sha(input);
    native_stream_case::check_with_override(
        UPSTREAM,
        label,
        input,
        &digest,
        OverrideCase { options, overrides },
    );
}

#[test]
fn cube_large_bed_matches_native() {
    check("cube-3000", &with_large_bed(CUBE), &[], Default::default());
}

#[test]
fn mk4_stock_large_bed_matches_native() {
    check(
        "mk4-stock-3000",
        &with_large_bed(MK4_STOCK),
        &[],
        Default::default(),
    );
}

#[test]
fn arc_fitting_large_bed_matches_native() {
    check(
        "arc-fitting-3000",
        &with_large_bed(ARC_MK4),
        &[],
        Default::default(),
    );
}

#[test]
fn support_large_bed_matches_native() {
    check(
        "support-3000",
        &with_large_bed(SUPPORT_MK4),
        &[],
        Default::default(),
    );
}

#[test]
fn prime_tower_two_filaments_large_bed_matches_native() {
    check(
        "prime-tower-two-filaments-3000",
        &with_large_bed(TOWER_TWO_FILAMENTS),
        &[],
        Default::default(),
    );
}

#[test]
fn by_object_large_bed_matches_native() {
    check(
        "by-object-3000",
        &with_large_bed(BY_OBJECT),
        &[],
        Default::default(),
    );
}

#[test]
fn object_near_2900_large_bed_matches_native() {
    let input = with_transform(
        &with_large_bed(CUBE),
        "1 0 0 0 1 0 0 0 1 110 110 0",
        "1 0 0 0 1 0 0 0 1 2900 2900 0",
    );
    check("near-2900-3000", &input, &[], Default::default());
}

#[test]
fn circular_bed_above_2147_matches_native() {
    let input = with_transform(
        &rewrite_settings(CUBE, |settings| {
            settings["printable_area"] = json!(circular_area());
        }),
        "1 0 0 0 1 0 0 0 1 110 110 0",
        "1 0 0 0 1 0 0 0 1 1495 1495 0",
    );
    check("circular-bed-3000", &input, &[], Default::default());
}
