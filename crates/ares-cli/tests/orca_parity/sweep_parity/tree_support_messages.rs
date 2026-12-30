use std::{ffi::OsString, fs};

use super::{compare_slice, temp_root};
use crate::runner::{OrcaRunner, repo_root};

const PLACEABLE_WARNING: &str =
    "Error: Not precalculated Placeable areas requested, radius 0, layer 0, critical: 0\n";
const COLLISION_WARNING: &str = "Error: Not precalculated Collision requested., critical: 0";

fn run_witness(runner: &OrcaRunner, label: &str, relative: &str, args: &[&str]) -> Vec<u8> {
    let root = temp_root(&format!("tree-support-{label}-"));
    let input = root.join("input.3mf");
    fs::write(&input, fs::read(repo_root().join(relative)).unwrap()).unwrap();
    let argv: Vec<OsString> = args
        .iter()
        .map(OsString::from)
        .chain(["--outputdir", "out"].into_iter().map(OsString::from))
        .chain(std::iter::once(input.into_os_string()))
        .collect();
    let (_, ares) = compare_slice(runner, &root, &argv);
    ares.stdout
}

#[test]
fn organic_tree_reports_a_precalculated_collision() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let stdout = run_witness(
        &runner,
        "collision",
        "tests/parity/organic-first-layer-roof-tips/witness.3mf",
        &["--orient", "1", "--slice", "0"],
    );
    let text = String::from_utf8(stdout).unwrap();
    let warnings: Vec<&str> = text
        .lines()
        .filter(|line| line.starts_with("Error: "))
        .collect();
    assert_eq!(warnings, [COLLISION_WARNING]);
    assert_eq!(text.lines().last(), Some(COLLISION_WARNING));
}

#[test]
fn organic_tree_keep_placeable_warning_count_and_order() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let stdout = run_witness(
        &runner,
        "placeable",
        "tests/parity/validation/skirt_wipe_tower_flush/skirt-flush-support.3mf",
        &["--slice", "0"],
    );
    assert_eq!(
        String::from_utf8(stdout).unwrap(),
        PLACEABLE_WARNING.repeat(9)
    );
}
