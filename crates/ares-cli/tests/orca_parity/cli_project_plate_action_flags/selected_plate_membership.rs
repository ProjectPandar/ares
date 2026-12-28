use std::fs;

use super::{FIRST, OrcaRunner, paired, root};
use crate::runner::repo_root;

const ACP: &str = "planar-cut/align-cross-plate-two-objects.3mf";
const D3P: &str = "planar-cut/distribute-three-objects-two-plates.3mf";
const LAYER: &str = "object-layer-profiles/layer-ranges.3mf";
const SELECTED: &str = "object-layer-profiles/selected-plate.3mf";
const ABSENT: &str = "object-layer-profiles/selected-plate-absent.3mf";
const TWO_PLATES: &str = "custom-gcode-overview/two-plates.3mf";
const NAMED: &str = "saved-many-plates/named-not-printable.3mf";

fn compare(
    (runner, tag, fixture, selection, flags): (&OrcaRunner, &str, &str, &str, &[&str]),
    (exit, names): (i32, &[&str]),
) {
    let root = root(&format!("selected-plate-{tag}-"));
    fs::copy(
        repo_root().join("tests/parity").join(fixture),
        root.join("project.3mf"),
    )
    .unwrap();
    paired(runner, &root, (tag, selection), flags, (exit, names, None));
}

#[test]
fn selected_plate_arrange_matches_the_saved_plate_record() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for (tag, fixture) in [
        ("crossing", ACP),
        ("distribute", D3P),
        ("layers", LAYER),
        ("selected", SELECTED),
        ("absent", ABSENT),
    ] {
        compare(
            (&runner, tag, fixture, "1", &["--arrange", "1"]),
            (0, FIRST),
        );
    }
}

#[test]
fn selected_plate_arrange_with_allow_rotations_matches_the_saved_plate_record() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for (tag, fixture) in [("crossing", ACP), ("distribute", D3P)] {
        let tag = format!("{tag}-rotations");
        compare(
            (
                &runner,
                &tag,
                fixture,
                "1",
                &["--arrange", "1", "--allow-rotations=1"],
            ),
            (0, FIRST),
        );
    }
}

#[test]
fn selected_plate_repetitions_match_the_saved_plate_record() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for (tag, fixture) in [("crossing", ACP), ("distribute", D3P)] {
        let tag = format!("{tag}-repetitions");
        compare(
            (
                &runner,
                &tag,
                fixture,
                "1",
                &["--arrange", "1", "--repetitions", "2"],
            ),
            (0, FIRST),
        );
    }
}

#[test]
fn selected_plate_skip_objects_matches_the_saved_plate_record() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for (tag, fixture, skip, exit, names) in [
        ("crossing-skip-first", ACP, "6", 196, &[][..]),
        ("crossing-skip-second", ACP, "10", 0, FIRST),
        ("distribute-skip-first", D3P, "22", 0, FIRST),
        ("distribute-skip-second", D3P, "24", 0, FIRST),
    ] {
        compare(
            (
                &runner,
                tag,
                fixture,
                "1",
                &["--arrange", "1", "--skip-objects", skip],
            ),
            (exit, names),
        );
    }
}

#[test]
fn selected_plate_controls_preserve_plate_view_and_matching_arrange() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for (tag, fixture, selection, flags, names) in [
        ("crossing-fixed", ACP, "1", &["--arrange", "0"][..], FIRST),
        ("crossing-all", ACP, "0", &["--arrange", "1"][..], FIRST),
        ("distribute-fixed", D3P, "1", &["--arrange", "0"][..], FIRST),
        ("distribute-all", D3P, "0", &["--arrange", "1"][..], FIRST),
        (
            "two-plates-arranged",
            TWO_PLATES,
            "1",
            &["--arrange", "1"][..],
            FIRST,
        ),
        (
            "two-plates-repeated",
            TWO_PLATES,
            "1",
            &["--arrange", "1", "--repetitions", "2"][..],
            FIRST,
        ),
    ] {
        compare((&runner, tag, fixture, selection, flags), (0, names));
    }
    compare(
        (
            &runner,
            "two-plates-skipped",
            TWO_PLATES,
            "1",
            &["--arrange", "1", "--skip-objects", "14"],
        ),
        (196, &[]),
    );
    compare(
        (
            &runner,
            "named-not-printable",
            NAMED,
            "1",
            &["--arrange", "1"],
        ),
        (235, &[]),
    );
}
