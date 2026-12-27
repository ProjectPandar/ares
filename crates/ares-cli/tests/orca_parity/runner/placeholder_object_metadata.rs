//! `GCode.cpp:3588`, `PrintBase.cpp:37-76`: object placeholders in G-code templates.

use std::fs;

use serde_json::json;

use crate::runner::{
    OrcaRunner,
    config_chain8::support::{check_project_fixture, fixture_root},
};

const ENDER3: &str = "tests/parity/orca_cli_ender3.3mf";
const H2C_TWO: &str = "tests/parity/bbl-type1-tower/h2c-0.6-two-heads.3mf";

fn assert_witnesses(root: &std::path::Path, label: &str, witnesses: &[&str]) {
    let gcode = fs::read_to_string(root.join(label).join("native/out/plate_1.gcode")).unwrap();
    for witness in witnesses {
        assert!(
            gcode.lines().any(|line| line == *witness),
            "{label}: Native missing {witness:?} in {root:?}"
        );
    }
}

#[test]
fn start_layer_and_end_templates_read_object_placeholders() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = fixture_root("placeholder-object-metadata");
    check_project_fixture(
        &runner,
        &root,
        "single-object",
        (
            ENDER3,
            &[
                (
                    "machine_start_gcode",
                    json!(
                        "G28\n; START {num_objects} {num_instances} {scale[0]} {first_object_name} {input_filename} {input_filename_base}\nG92 E0"
                    ),
                ),
                (
                    "layer_change_gcode",
                    json!("; LAYER {num_instances} {scale[0]}"),
                ),
                (
                    "machine_end_gcode",
                    json!("; END {num_objects} {num_instances} {scale[0]} {input_filename}\nM84"),
                ),
            ],
        ),
        &["--slice", "0", "--outputdir", "out"],
    );
    assert_witnesses(
        &root,
        "single-object",
        &[
            "; START 1 1 x:100% y:100% z:100% cube10.stl cube10.gcode cube10",
            "; LAYER 1 x:100% y:100% z:100%",
            "; END 1 1 x:100% y:100% z:100% cube10.gcode",
        ],
    );
}

#[test]
fn scaled_and_multi_object_templates_match_native_scale_and_counts() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = fixture_root("placeholder-object-scaled");
    check_project_fixture(
        &runner,
        &root,
        "scaled",
        (
            ENDER3,
            &[(
                "machine_start_gcode",
                json!("G28\n; SC {num_objects} {num_instances} {scale[0]}\nG92 E0"),
            )],
        ),
        &["--scale", "1.5", "--slice", "0", "--outputdir", "out"],
    );
    assert_witnesses(&root, "scaled", &["; SC 1 1 x:100% y:100% z:100%"]);

    check_project_fixture(
        &runner,
        &root,
        "two-objects",
        (
            H2C_TWO,
            &[
                ("prime_tower_skip_points", json!("0")),
                (
                    "machine_start_gcode",
                    json!(
                        "G28\n; TWO {num_objects} {num_instances} {scale[0]} {scale[1]} {first_object_name}\nG92 E0"
                    ),
                ),
            ],
        ),
        &["--slice", "0", "--outputdir", "out"],
    );
    assert_witnesses(
        &root,
        "two-objects",
        &["; TWO 2 2 x:100% y:100% z:100% x:100% y:100% z:100% cube-1.stl"],
    );
}

#[test]
fn start_and_end_templates_read_version_and_model_name() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = fixture_root("placeholder-version-model-name");
    check_project_fixture(
        &runner,
        &root,
        "version-and-model-name",
        (
            ENDER3,
            &[
                (
                    "machine_start_gcode",
                    json!("G28\n; START V={version} MN=({model_name})\nG92 E0"),
                ),
                (
                    "machine_end_gcode",
                    json!("; END V={version} MN=({model_name})\nM84"),
                ),
            ],
        ),
        &["--slice", "1", "--outputdir", "out"],
    );
    assert_witnesses(
        &root,
        "version-and-model-name",
        &["; START V=2.5.0 MN=()", "; END V=2.5.0 MN=()"],
    );
}
