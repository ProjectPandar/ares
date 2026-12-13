//! Facet-paint preservation witnesses for STL repair.

use super::facet_meshes::{
    PaintedTriangle, cube_painted_triangles, painted_fixture, stock_fuzzy_fixture,
};
use super::{compare_input, materialize, tracked_fixture};

const SEAM_BLOCKER: &[(&str, &str)] = &[("paint_seam", "8")];
const FUZZY_PAINT: &[(&str, &str)] = &[("paint_fuzzy_skin", "4")];
const FUZZY_AND_SEAM: &[(&str, &str)] = &[("paint_fuzzy_skin", "4"), ("paint_seam", "8")];

fn seam_front() -> Vec<PaintedTriangle<'static>> {
    cube_painted_triangles(&[(4, SEAM_BLOCKER), (5, SEAM_BLOCKER)])
}

fn fuzzy_side() -> Vec<PaintedTriangle<'static>> {
    cube_painted_triangles(&[(10, FUZZY_PAINT), (11, FUZZY_PAINT)])
}

#[test]
fn cli_repair_seam_painted_duplicate_matches_native() {
    let mut triangles = seam_front();
    triangles.push(triangles[4]);
    let fixture = materialize(
        "seamdup.3mf",
        &painted_fixture(&tracked_fixture(), &triangles),
    );
    compare_input(&fixture, &["--repair", "--slice", "1"], None);
}

#[test]
fn cli_repair_seam_painted_degenerate_matches_native() {
    let mut triangles = vec![([0, 0, 1], &[][..])];
    triangles.extend(seam_front());
    let fixture = materialize(
        "seamdegen.3mf",
        &painted_fixture(&tracked_fixture(), &triangles),
    );
    compare_input(&fixture, &["--repair", "--slice", "1"], None);
}

#[test]
fn cli_repair_seam_painted_on_dropped_duplicate_matches_native() {
    let mut triangles = cube_painted_triangles(&[(5, SEAM_BLOCKER)]);
    triangles.push(([5, 1, 6], SEAM_BLOCKER));
    let fixture = materialize(
        "seamcopyonly.3mf",
        &painted_fixture(&tracked_fixture(), &triangles),
    );
    compare_input(&fixture, &["--repair", "--slice", "1"], None);
}

#[test]
fn cli_repair_fuzzy_painted_duplicate_seeded_matches_native() {
    let mut triangles = fuzzy_side();
    triangles.push(triangles[10]);
    let fixture = materialize(
        "fuzzydup.3mf",
        &painted_fixture(&stock_fuzzy_fixture(), &triangles),
    );
    compare_input(&fixture, &["--repair", "--slice", "1"], None);
}

#[test]
fn cli_repair_fuzzy_painted_degenerate_seeded_matches_native() {
    let mut triangles = vec![([0, 0, 1], &[][..])];
    triangles.extend(fuzzy_side());
    let fixture = materialize(
        "fuzzydegen.3mf",
        &painted_fixture(&stock_fuzzy_fixture(), &triangles),
    );
    compare_input(&fixture, &["--repair", "--slice", "1"], None);
}

#[test]
fn cli_repair_fuzzy_and_seam_painted_duplicate_seeded_matches_native() {
    let mut triangles = cube_painted_triangles(&[(10, FUZZY_AND_SEAM), (11, FUZZY_AND_SEAM)]);
    triangles.push(triangles[10]);
    let fixture = materialize(
        "fuzzyseamdup.3mf",
        &painted_fixture(&stock_fuzzy_fixture(), &triangles),
    );
    compare_input(&fixture, &["--repair", "--slice", "1"], None);
}
