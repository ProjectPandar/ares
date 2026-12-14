use std::{fs, path::Path};

use crate::runner::{native_stream_case, repo_root};

const UPSTREAM: &[&str] = &[
    "GCode/PreciseSeam.cpp:81-566,570-752,1039-1058",
    "GCode/SeamPlacer.cpp:524-533,687-710,960-980,2131-2147,2206-2208",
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
        ("precise-seam-strong", UPSTREAM),
        &label,
        &project,
        &digest,
        (false, |_, _| {}),
    );
}

/// Strong Center helper crossing the right wall: the seam is the
/// arc-length midpoint of the intersection segment on intersecting layers.
#[test]
fn precise_seam_center_seam_at_segment_midpoint() {
    compare("center");
}

/// Strong Left helper carrying a dormant `wall_loops` setting: the seam is
/// the segment front point, and the dormant setting stays inert.
#[test]
fn precise_seam_left_seam_at_segment_front() {
    compare("dormant");
}

/// Strong Right helper: the seam is the segment back point.
#[test]
fn precise_seam_right_seam_at_segment_back() {
    compare("right");
}
