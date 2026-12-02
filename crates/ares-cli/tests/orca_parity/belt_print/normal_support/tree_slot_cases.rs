use super::super::{multi_filament::configure_filaments, rewrite_project};
use super::{Axis, fixture_on, matches_reference, native_slice, organic_witness, reference};
use serde_json::{Map, Value};

const ACROSS: &[u8] = include_bytes!("../../../../../../tests/parity/belt-placement/across.3mf");

#[test]
fn default_one_slot_control() {
    compare("default", 1);
}

#[test]
fn strong_one_slot_control() {
    compare("tree_strong", 1);
}

#[test]
fn default_with_an_unused_slot() {
    compare("default", 2);
}

#[test]
fn strong_with_an_unused_slot() {
    compare("tree_strong", 2);
}

fn compare(style: &str, slots: usize) {
    let Some(runner) = reference() else { return };
    let work = runner.work_dir();
    let model = fixture_on(
        ACROSS,
        Axis::X,
        "0",
        &[
            ("support_type", "tree(auto)"),
            ("support_style", style),
            ("support_on_build_plate_only", "1"),
        ],
    );
    let model = rewrite_project(&model, |name, bytes| {
        if name != "Metadata/project_settings.config" {
            return bytes;
        }
        let mut config: Map<String, Value> = serde_json::from_slice(&bytes).unwrap();
        configure_filaments(&mut config, slots);
        assert_eq!(config["filament_diameter"].as_array().unwrap().len(), slots);
        serde_json::to_vec(&config).unwrap()
    });
    let native = native_slice(&runner, work, &model);
    organic_witness(&native, work);
    assert!(
        !native
            .lines()
            .any(|line| line.split_whitespace().next() == Some("T1")),
        "unexpected use of the second slot at {work:?}"
    );
    matches_reference(&native, work);
}
