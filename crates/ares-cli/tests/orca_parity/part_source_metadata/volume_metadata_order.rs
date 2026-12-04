use std::{fs, path::Path};

use super::super::export_3mf_sliced_rejection::rewrite_project;
use super::{
    CANONICAL, Fields, OrcaRunner, SETTINGS, fixture_with_source,
    nonfinite::motion_commands,
    shared_mesh_resources::{ResourceGraph, graph, inspect, world_parts},
    sliced_cli::sliced_export,
    source_fields, stages,
    unsliced_cli::{geometry, run_ares},
};

const PAIR: &[u8] =
    include_bytes!("../../../../../tests/parity/sliced-shared-mesh/owner-reuse.3mf");
const A: &str = "1 0 0 2 0 1 0 0 0 0 1 0 0 0 0 1";
const B: &str = "1 0 0 0 0 1 0 -3 0 0 1 0 0 0 0 1";
const C: &str = "1 0 0 0 0 1 0 0 0 0 1 4 0 0 0 1";
const IDENTITY: &str = "1 0 0 0 0 1 0 0 0 0 1 0 0 0 0 1";
const NEAR: &str = "1 0 0 1.5e-10 0 1 0 0 0 0 1 0 0 0 0 1";
const AT_BOUND: &str = "1 0 0 2e-10 0 1 0 0 0 0 1 0 0 0 0 1";
const ABOVE_BOUND: &str = "1 0 0 2.5e-10 0 1 0 0 0 0 1 0 0 0 0 1";
const OWNER: (&str, &str) = ("mesh_shared", "11");
const SELF: (&str, &str) = ("mesh_shared", "12");

#[test]
fn saves_identity_without_matrix_metadata() {
    compare_unsliced(&[], [0.0; 3]);
}

#[test]
fn keeps_a_single_x_translation_matrix() {
    compare_unsliced(&[matrix(A)], [2.0, 0.0, 0.0]);
}

#[test]
fn keeps_a_single_y_translation_matrix() {
    compare_unsliced(&[matrix(B)], [0.0, -3.0, 0.0]);
}

#[test]
fn uses_the_second_of_two_matrices() {
    compare_unsliced(&[matrix(A), matrix(B)], [0.0, -3.0, 0.0]);
}

#[test]
fn ignores_a_third_matrix() {
    compare_unsliced(&[matrix(A), matrix(B), matrix(C)], [0.0, -3.0, 0.0]);
}

#[test]
fn lets_a_second_matrix_reset_to_identity() {
    compare_unsliced(&[matrix(B), matrix(IDENTITY)], [0.0; 3]);
}

#[test]
fn reads_only_one_matrix_after_a_sharing_key() {
    compare_unsliced(&[OWNER, matrix(A), matrix(B)], [2.0, 0.0, 0.0]);
}

#[test]
fn ignores_a_matrix_after_two_sharing_keys() {
    compare_unsliced(&[OWNER, OWNER, matrix(A)], [0.0; 3]);
}

#[test]
fn lets_a_second_near_identity_matrix_reset_to_identity() {
    compare_unsliced(&[matrix(A), matrix(NEAR)], [0.0; 3]);
}

#[test]
fn saves_identity_for_a_single_near_identity_matrix() {
    compare_unsliced(&[matrix(NEAR)], [0.0; 3]);
}

#[test]
fn saves_identity_at_the_comparison_threshold() {
    compare_unsliced(&[matrix(AT_BOUND)], [0.0; 3]);
}

#[test]
fn keeps_the_translation_above_the_comparison_threshold() {
    compare_unsliced(&[matrix(ABOVE_BOUND)], [2.5e-10, 0.0, 0.0]);
}

#[test]
fn reuses_the_owner_when_its_key_is_second() {
    compare_sliced(
        &[SELF, OWNER, matrix(A)],
        27.0,
        graph("2", &["1"], &["1", "1"]),
    );
}

#[test]
fn keeps_an_independent_mesh_when_its_key_is_second() {
    compare_sliced(
        &[OWNER, SELF, matrix(A)],
        27.0,
        graph("3", &["1", "2"], &["1", "2"]),
    );
}

#[test]
fn keeps_the_first_sharing_key_when_a_matrix_consumes_the_second_match() {
    compare_sliced(
        &[OWNER, matrix(A), SELF],
        29.0,
        graph("2", &["1"], &["1", "1"]),
    );
}

fn matrix(wire: &str) -> (&str, &str) {
    ("matrix", wire)
}

fn translation([x, y, z]: [f64; 3]) -> Vec<f64> {
    vec![
        1.0, 0.0, 0.0, x, 0.0, 1.0, 0.0, y, 0.0, 0.0, 1.0, z, 0.0, 0.0, 0.0, 1.0,
    ]
}

fn compare_unsliced(fields: Fields<'_>, xyz: [f64; 3]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("volume metadata order requires Native OrcaSlicer");
        return;
    };
    let work = runner.work_dir();
    let input = fixture_with_source(&[fields, CANONICAL].concat());
    fs::write(work.join("input.3mf"), input).unwrap();
    let expected_sources = {
        let mut entries: Vec<_> = CANONICAL
            .iter()
            .map(|&(key, value)| (key.to_owned(), value.to_owned()))
            .collect();
        entries.sort_unstable();
        entries
    };
    let expected_matrices = [translation(xyz)];
    let native = unsliced_round_trip(&work.join("native"), |dir, args| {
        stages::run(
            runner.bin(),
            args.map(str::to_owned),
            stages::Stage::Export,
            dir,
        )
        .unwrap();
    });
    let native_geometry = geometry(&native[0]);
    for output in &native {
        let saved = geometry(output);
        assert_eq!(
            saved.matrices, expected_matrices,
            "Native part matrix in {work:?}"
        );
        assert_eq!(saved, native_geometry, "Native saved geometry in {work:?}");
        assert_eq!(
            source_fields(output),
            expected_sources,
            "Native source fields in {work:?}"
        );
    }
    let ares = unsliced_round_trip(&work.join("ares"), run_ares);
    for output in &ares {
        let saved = geometry(output);
        assert_eq!(
            saved.matrices, expected_matrices,
            "Ares part matrix in {work:?}"
        );
        assert_eq!(saved, native_geometry, "Ares saved geometry in {work:?}");
        assert_eq!(
            source_fields(output),
            expected_sources,
            "Ares source fields in {work:?}"
        );
    }
}

fn unsliced_round_trip(work: &Path, run: impl Fn(&Path, [&str; 5])) -> [Vec<u8>; 2] {
    fs::create_dir(work).unwrap();
    [("../input.3mf", "saved.3mf"), ("saved.3mf", "resaved.3mf")].map(|(input, output)| {
        run(work, ["--arrange", "0", "--export-3mf", output, input]);
        fs::read(work.join(output)).unwrap()
    })
}

fn compare_sliced(fields: Fields<'_>, saved_x: f64, expected_graph: ResourceGraph) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("volume metadata order requires Native OrcaSlicer");
        return;
    };
    let work = runner.work_dir();
    fs::write(work.join("input.3mf"), pair_with_fields(fields)).unwrap();
    let expected_matrices = [
        translation([0.0, 0.0, 3.0]),
        translation([saved_x, 0.0, 3.0]),
    ];
    let native = sliced_export(runner.bin(), &work.join("native"));
    let (native_graph, native_parts) = inspect(&native, 51);
    assert_eq!(
        native_graph, expected_graph,
        "Native mesh resources in {work:?}"
    );
    assert_eq!(
        native_parts.matrices, expected_matrices,
        "Native part matrix in {work:?}"
    );
    let expected_world = world_parts(PAIR);
    assert_eq!(
        world_parts(&native),
        expected_world,
        "Native world geometry in {work:?}"
    );
    let native_motion = motion_commands(&native);
    assert_eq!(
        native_motion.len(),
        1750,
        "Native ordered motion in {work:?}"
    );

    let ares = sliced_export(Path::new(env!("CARGO_BIN_EXE_ares")), &work.join("ares"));
    let (ares_graph, ares_parts) = inspect(&ares, 51);
    assert_eq!(
        ares_graph, expected_graph,
        "Ares mesh resources in {work:?}"
    );
    assert_eq!(
        world_parts(&ares),
        expected_world,
        "Ares world geometry in {work:?}"
    );
    assert_eq!(
        motion_commands(&ares),
        native_motion,
        "Ares ordered motion in {work:?}"
    );
    assert_eq!(
        ares_parts.matrices, expected_matrices,
        "Ares part matrix in {work:?}"
    );
    assert_eq!(
        ares_parts, native_parts,
        "Ares saved part records in {work:?}"
    );
}

fn pair_with_fields(fields: Fields<'_>) -> Vec<u8> {
    let ordered: String = fields
        .iter()
        .map(|(key, value)| format!("<metadata key=\"{key}\" value=\"{value}\" />"))
        .collect();
    rewrite_project(PAIR, |name, xml| {
        const SHARING: &str = "<metadata key=\"mesh_shared\" value=\"11\" />";
        if name == SETTINGS {
            assert_eq!(xml.matches(SHARING).count(), 1);
            xml.replacen(SHARING, &ordered, 1)
        } else {
            xml.to_owned()
        }
    })
}
