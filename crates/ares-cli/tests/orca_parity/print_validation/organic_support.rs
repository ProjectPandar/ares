//! Print.cpp:2598-2665: organic support diameter validation.
use std::fs;

use ares_core::{ConfigOverrides, GenerationMetadata, SlicerContext};
use serde_json::json;

use crate::golden;
use crate::runner::{OrcaRunner, application, stages};

const INPUT: &[u8] =
    include_bytes!("../../../../../tests/parity/object-layer-profiles/tree-support-dome.3mf");
const INPUT_SHA256: &str = "025db7ab4e46aefeb9d87e22422e6d902257b7587b6b9f573b5d9dfa6fe7825d";
const TIP_WIDTH: &str =
    "Organic support tree tip diameter must not be smaller than support material extrusion width.";
const BRANCH_TWICE: &str =
    "Organic support branch diameter must not be smaller than 2x support material extrusion width.";
const BRANCH_TIP: &str =
    "Organic support branch diameter must not be smaller than support tree tip diameter.";

#[test]
fn organic_support_tip_below_extrusion_width_matches_native() {
    super::bridge_width::verify(
        INPUT,
        INPUT_SHA256,
        json!({
            "tree_support_branch_diameter": "1",
            "tree_support_tip_diameter": "0.1",
        }),
        TIP_WIDTH,
    );
}

#[test]
fn organic_support_branch_below_tip_matches_native() {
    super::bridge_width::verify(
        INPUT,
        INPUT_SHA256,
        json!({
            "tree_support_branch_diameter": "1",
            "tree_support_tip_diameter": "5",
        }),
        BRANCH_TIP,
    );
}

#[test]
fn organic_support_branch_below_twice_extrusion_width_matches_native() {
    super::bridge_width::verify(
        INPUT,
        INPUT_SHA256,
        json!({
            "tree_support_branch_diameter_organic": "1",
            "tree_support_tip_diameter": "0.8",
            "support_line_width": "0.6",
        }),
        BRANCH_TWICE,
    );
}

#[test]
fn non_organic_support_style_grid_matches_native_output() {
    assert_eq!(super::sha256(INPUT), INPUT_SHA256);
    let fields = json!({
        "tree_support_branch_diameter": "1",
        "tree_support_tip_diameter": "0.1",
        "support_style": "grid",
    });
    let directory = tempfile::Builder::new()
        .prefix("organic-support-control-")
        .tempdir()
        .unwrap()
        .keep();
    let input = directory.join("input.3mf");
    fs::write(&input, INPUT).unwrap();
    let overrides = ConfigOverrides::from_json(fields.to_string().as_bytes()).unwrap();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let actual = runtime.block_on(application::slice_project_plate_validated(
        INPUT,
        GenerationMetadata::deterministic(1980, 1, 1, 0, 0, 0),
        None,
        &overrides,
        SlicerContext::new(0),
    ));
    let ares = match actual {
        Ok(gcode) => gcode,
        Err(error) => panic!("non-organic control must slice: {error}; {directory:?}"),
    };
    fs::write(directory.join("ares.gcode"), &ares).unwrap();
    let comparison = OrcaRunner::from_env().unwrap().map(|runner| {
        let output = directory.join("orca");
        fs::create_dir(&output).unwrap();
        let mut args = Vec::new();
        for (key, value) in fields.as_object().unwrap() {
            args.push(format!("--{}", key.replace('_', "-")));
            args.push(value.as_str().unwrap().to_owned());
        }
        args.extend([
            "--slice".to_owned(),
            "1".to_owned(),
            "--outputdir".to_owned(),
            output.to_str().unwrap().to_owned(),
            input.to_str().unwrap().to_owned(),
        ]);
        stages::run(runner.bin(), args, stages::Stage::Slice, &directory).unwrap();
        let native = fs::read(output.join("plate_1.gcode")).unwrap();
        fs::write(directory.join("native.gcode"), &native).unwrap();
        golden::compare_ordered_bytes_generator_only(&native, &ares)
            .map_err(|error| error.to_string())
    });
    fs::write(
        directory.join("result.json"),
        serde_json::to_vec_pretty(&json!({
            "input_sha256": INPUT_SHA256,
            "overrides": fields,
            "native_compared": comparison.is_some(),
            "ares_bytes": ares.len(),
            "comparison": comparison.as_ref().and_then(|result| result.as_ref().err()),
        }))
        .unwrap(),
    )
    .unwrap();
    if let Some(result) = comparison {
        result.unwrap_or_else(|error| {
            panic!("non-organic support control differs: {error}; {directory:?}")
        });
    }
}
