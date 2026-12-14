use std::{fs, path::Path};

use crate::runner::{native_stream_case, repo_root};

const UPSTREAM: &[&str] = &[
    "GCode/PreciseSeam.cpp:81-566,570-752,754-1036",
    "GCode/SeamPlacer.cpp:524-533,687-710,750-760,882-962,2131-2147",
    "PrintObjectSlice.cpp:169-174,1798-1810",
];

fn load(variant: &str) -> (String, Vec<u8>, String) {
    let file = format!("{variant}.3mf");
    let digest = include_str!("../../../../tests/parity/saved-precise-seam-volumes/SHA256SUMS")
        .lines()
        .filter_map(|line| line.split_once("  "))
        .find_map(|(sha, name)| (name == file).then_some(sha))
        .unwrap();
    let project = fs::read(
        repo_root()
            .join(Path::new("tests/parity/saved-precise-seam-volumes"))
            .join(file),
    )
    .unwrap();
    (variant.to_owned(), project, digest.to_owned())
}

fn compare(variant: &str) {
    let (label, project, digest) = load(variant);
    native_stream_case::check(
        ("precise-seam-weak", UPSTREAM),
        &label,
        &project,
        &digest,
        (false, |_, _| {}),
    );
}

/// Weak Enforced zone on the right wall: the aligned seam is chosen
/// inside the zone on intersecting layers.
#[test]
fn precise_seam_enforced_zone_steers_aligned_seam() {
    compare("enforced");
}

/// Weak Blocked zone on the right wall: the aligned seam avoids the
/// zone on intersecting layers.
#[test]
fn precise_seam_blocked_zone_avoids_aligned_seam() {
    compare("blocked");
}

/// Weak Neutral zone: zone boundaries become candidates but the
/// typing stays neutral.
#[test]
fn precise_seam_neutral_zone_keeps_aligned_seam() {
    compare("neutral");
}

/// Weak Enforced zone under nearest seam placement.
#[test]
fn precise_seam_enforced_zone_steers_nearest_seam() {
    compare("enforced-nearest");
}

/// Weak Blocked zone under nearest seam placement.
#[test]
fn precise_seam_blocked_zone_avoids_nearest_seam() {
    compare("blocked-nearest");
}

/// Weak Neutral zone under nearest seam placement.
#[test]
fn precise_seam_neutral_zone_keeps_nearest_seam() {
    compare("neutral-nearest");
}

/// Mixed strong Center (right wall, upper layers) and weak Blocked
/// (front wall, lower layers): weak-only layers avoid the front
/// zone, upper layers take the strong midpoint seam.
#[test]
fn precise_seam_mixed_weak_below_strong_above() {
    compare("mixed");
}

/// Mixed strong and weak under nearest seam placement.
#[test]
fn precise_seam_mixed_weak_below_strong_above_nearest() {
    compare("mixed-nearest");
}

/// Weak Blocked zone over part of a fully enforcer-painted loop:
/// full paint is not normalized on weak layers, paint typing
/// stands outside the zone, and the zone retypes to Blocked.
#[test]
fn precise_seam_blocked_zone_over_fully_painted_loop() {
    compare("painted-blocked");
}
