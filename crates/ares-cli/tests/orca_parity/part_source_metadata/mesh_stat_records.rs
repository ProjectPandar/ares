use std::{fs, io::Cursor, path::Path};

use quick_xml::de::from_reader;
use serde::Deserialize;
use zip::ZipArchive;

use super::super::export_3mf_sliced_rejection::rewrite_project;
use super::{
    FIXTURE, OrcaRunner, SETTINGS,
    nonfinite::motion_commands,
    shared_mesh_resources::{graph, inspect, world_parts},
    sliced_cli::sliced_export,
};

const ZERO: &str = r#"<mesh_stat edges_fixed="0" degenerate_facets="0" facets_removed="0" facets_reversed="0" backwards_edges="0" />"#;
const A: &str = r#"<mesh_stat edges_fixed="2" degenerate_facets="3" facets_removed="5" facets_reversed="7" backwards_edges="11" />"#;
const B: &str = r#"<mesh_stat edges_fixed="13" degenerate_facets="17" facets_removed="19" facets_reversed="23" backwards_edges="29" />"#;
const PARTIAL: &str = r#"<mesh_stat facets_removed="31" />"#;
const COUNTERS_A: [u32; 5] = [2, 3, 5, 7, 11];
const COUNTERS_B: [u32; 5] = [13, 17, 19, 23, 29];
const COUNTERS_PARTIAL: [u32; 5] = [0, 0, 31, 0, 0];

#[test]
fn saves_second_mesh_stat_when_b_follows_a() {
    compare(&[A, B], COUNTERS_B);
}

#[test]
fn saves_second_mesh_stat_when_a_follows_b() {
    compare(&[B, A], COUNTERS_A);
}

#[test]
fn clears_earlier_counters_missing_from_the_final_mesh_stat() {
    compare(&[A, PARTIAL], COUNTERS_PARTIAL);
}

#[test]
fn defaults_omitted_counters_in_a_sole_mesh_stat() {
    compare(&[PARTIAL], COUNTERS_PARTIAL);
}

#[test]
fn saves_zero_counters_without_a_mesh_stat() {
    compare(&[], [0; 5]);
}

#[test]
fn preserves_a_sole_mesh_stat_with_counts_a() {
    compare(&[A], COUNTERS_A);
}

#[test]
fn preserves_a_sole_mesh_stat_with_counts_b() {
    compare(&[B], COUNTERS_B);
}

fn compare(records: &[&str], expected: [u32; 5]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("mesh repair counter records require Native OrcaSlicer");
        return;
    };
    let work = runner.work_dir();
    let input = rewrite_project(FIXTURE, |name, xml| {
        if name == SETTINGS {
            assert_eq!(xml.matches(ZERO).count(), 1);
            xml.replacen(ZERO, &records.concat(), 1)
        } else {
            xml.to_owned()
        }
    });
    fs::write(work.join("input.3mf"), input).unwrap();
    let native = sliced_export(runner.bin(), &work.join("native"));
    assert_eq!(counters(&native), expected, "Native mesh_stat in {work:?}");
    let (native_graph, native_parts) = inspect(&native, 37);
    assert_eq!(native_graph, graph("2", &["1"], &["1"]));
    let expected_world = world_parts(FIXTURE);
    assert_eq!(
        world_parts(&native),
        expected_world,
        "Native world geometry in {work:?}"
    );
    let native_motion = motion_commands(&native);
    assert_eq!(
        native_motion.len(),
        695,
        "Native ordered motion in {work:?}"
    );

    let ares = sliced_export(Path::new(env!("CARGO_BIN_EXE_ares")), &work.join("ares"));
    let (ares_graph, ares_parts) = inspect(&ares, 37);
    assert_eq!(ares_graph, native_graph, "Ares mesh resources in {work:?}");
    assert_eq!(ares_parts, native_parts, "Ares part records in {work:?}");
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
    assert_eq!(counters(&ares), expected, "Ares mesh_stat in {work:?}");
}

fn counters(bytes: &[u8]) -> [u32; 5] {
    #[derive(Deserialize)]
    struct Settings {
        object: Object,
    }

    #[derive(Deserialize)]
    struct Object {
        part: Part,
    }

    #[derive(Deserialize)]
    struct Part {
        mesh_stat: Counters,
    }

    #[derive(Deserialize)]
    struct Counters {
        #[serde(rename = "@edges_fixed")]
        edges: u32,
        #[serde(rename = "@degenerate_facets")]
        degenerate: u32,
        #[serde(rename = "@facets_removed")]
        removed: u32,
        #[serde(rename = "@facets_reversed")]
        reversed: u32,
        #[serde(rename = "@backwards_edges")]
        backwards: u32,
    }

    let mut archive = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let settings: Settings =
        from_reader(std::io::BufReader::new(archive.by_name(SETTINGS).unwrap())).unwrap();
    let c = settings.object.part.mesh_stat;
    [c.edges, c.degenerate, c.removed, c.reversed, c.backwards]
}
