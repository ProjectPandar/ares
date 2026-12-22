//! Print.cpp:2323-2347 and Layer.cpp:157-215 spiral-vase material and region checks.
use std::fs;
use std::io::{Cursor, Read, Write};

use ares_core::{ConfigOverrides, GenerationMetadata, SliceError, SlicerContext};
use serde_json::{Value, json};

use crate::runner::{OrcaRunner, stages};

const MIXED_INPUT: &[u8] = include_bytes!(
    "../../../../../tests/parity/by-object-filament-header/mixed-parts-by-object-tower.3mf"
);
const MIXED_SHA256: &str = "d63d6f24d70090d29977e6e5df0b0a8ee869e543289685e7d7072e31849a6b17";
const TWO_REGION_INPUT: &[u8] =
    include_bytes!("../../../../../tests/parity/interface-shells/two-region-prism.3mf");
const TWO_REGION_SHA256: &str = "c7bb54e7ee9d907648a96a8c71f3ec025e872878bf60f2ff635a9c8ec4c14887";
const UNSUPPORTED_LAST_INPUT: &[u8] = include_bytes!(
    "../../../../../.generated-fixtures/tests/parity/validation/modifier-wall-loops-classic.3mf"
);
const UNSUPPORTED_LAST_SHA256: &str =
    "307b3313d07239bb6cf2ec353c514b284556584426a4bf17fb81054efa9381b1";
const SPIRAL_MATERIAL_ERROR: &str =
    "Spiral (vase) mode does not work when an object contains more than one material.";

#[test]
fn spiral_vase_rejects_mixed_filament_by_object_like_native() {
    assert_eq!(super::sha256(MIXED_INPUT), MIXED_SHA256);
    verify_rejection("mixed-filament-by-object", MIXED_INPUT, None);
}

#[test]
fn spiral_vase_rejects_incompatible_regions_like_native() {
    assert_eq!(super::sha256(TWO_REGION_INPUT), TWO_REGION_SHA256);
    verify_rejection("two-region", TWO_REGION_INPUT, None);
}

#[test]
fn spiral_vase_rejects_unsupported_wall_last_region_like_native() {
    assert_eq!(
        super::sha256(UNSUPPORTED_LAST_INPUT),
        UNSUPPORTED_LAST_SHA256
    );
    verify_rejection(
        "unsupported-wall-last",
        UNSUPPORTED_LAST_INPUT,
        Some((
            "<metadata key=\"wall_loops\" value=\"4\"/>",
            "<metadata key=\"unsupported_wall_last\" value=\"1\"/>",
        )),
    );
}

fn verify_rejection(label: &str, input: &[u8], model_edit: Option<(&str, &str)>) {
    let project = spiral_project(input, model_edit);
    let directory = super::evidence_directory(&format!("spiral-vase-{label}-"));
    let path = directory.join("input.3mf");
    fs::write(&path, &project).unwrap();
    let oracle = OrcaRunner::from_env().unwrap().map(|runner| {
        let output = directory.join("orca");
        fs::create_dir(&output).unwrap();
        let error = stages::run(
            runner.bin(),
            [
                "--slice".to_owned(),
                "0".to_owned(),
                "--outputdir".to_owned(),
                output.to_str().unwrap().to_owned(),
                path.to_str().unwrap().to_owned(),
            ],
            stages::Stage::Slice,
            &directory,
        )
        .unwrap_err();
        let captured = error.captured.as_ref().unwrap();
        assert_eq!(
            captured.code,
            Some(if cfg!(unix) { 205 } else { -51 }),
            "{error}"
        );
        assert_eq!(
            captured.stderr,
            format!("{SPIRAL_MATERIAL_ERROR}\n").as_bytes(),
            "{error}"
        );
        assert!(!output.join("plate_1.gcode").exists());
        json!({
            "code": captured.code,
            "stderr": SPIRAL_MATERIAL_ERROR,
            "evidence": error.evidence,
        })
    });
    let validation = ares_core::validate_project_plate(&project, None, &ConfigOverrides::default());
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let sliced = runtime.block_on(crate::runner::application::slice_project_plate_validated(
        &project,
        GenerationMetadata::default(),
        None,
        &ConfigOverrides::default(),
        SlicerContext::new(0),
    ));
    if let Ok(gcode) = &sliced {
        fs::write(directory.join("ares.gcode"), gcode).unwrap();
    }
    fs::write(
        directory.join("result.json"),
        serde_json::to_vec_pretty(&json!({
            "input_sha256": super::sha256(&project),
            "label": label,
            "expected_error": SPIRAL_MATERIAL_ERROR,
            "oracle": oracle,
            "validation": validation.as_ref().map_err(ToString::to_string),
            "validated_slice": sliced.as_ref().map(Vec::len).map_err(ToString::to_string),
        }))
        .unwrap(),
    )
    .unwrap();
    assert!(
        matches!(validation, Err(SliceError::Validate { message: ref text, .. }) if text == SPIRAL_MATERIAL_ERROR),
        "validation must reject like Native: {validation:?}; {directory:?}"
    );
    assert!(
        matches!(sliced, Err(SliceError::Validate { message: ref text, .. }) if text == SPIRAL_MATERIAL_ERROR),
        "validated composition must reject like Native: {sliced:?}; {directory:?}"
    );
    assert!(!directory.join("ares.gcode").exists());
}

fn spiral_project(input: &[u8], model_edit: Option<(&str, &str)>) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(Cursor::new(input)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut file = archive.by_index(index).unwrap();
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).unwrap();
        if file.name() == "Metadata/project_settings.config" {
            let mut settings: Value = serde_json::from_slice(&bytes).unwrap();
            settings["spiral_mode"] = json!("1");
            settings["wall_loops"] = json!("1");
            settings["sparse_infill_density"] = json!("0%");
            settings["top_shell_layers"] = json!("0");
            settings["enable_support"] = json!("0");
            settings["enforce_support_layers"] = json!("0");
            bytes = serde_json::to_vec(&settings).unwrap();
        }
        if let Some((old, new)) = model_edit
            && file.name() == "Metadata/model_settings.config"
        {
            let text = String::from_utf8(bytes).unwrap();
            assert!(text.contains(old), "missing model metadata {old}");
            bytes = text.replace(old, new).into_bytes();
        }
        output
            .start_file(
                file.name(),
                zip::write::SimpleFileOptions::DEFAULT.compression_method(file.compression()),
            )
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}
