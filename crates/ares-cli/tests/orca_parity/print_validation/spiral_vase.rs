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
const GENERIC_VALIDATION_ERROR: &str = "There are some incorrect slicing parameters in the 3mf. Please verify the slicing of all plates in Orca Slicer before uploading.";
const LOADED_OVERLAY: &str = r#"{"type":"process","from":"system","name":"Spiral mixed CLI witness","inherits":"","filament_is_mixed":["0","0","1"],"filament_mixed_components":["","","1,2"]}"#;

#[test]
fn spiral_vase_rejects_mixed_filament_by_object_like_native() {
    assert_eq!(super::sha256(MIXED_INPUT), MIXED_SHA256);
    verify_rejection("mixed-filament-by-object", MIXED_INPUT, None);
}

#[test]
fn spiral_vase_rejects_mixed_filament_from_loaded_settings_like_native() {
    assert_eq!(super::sha256(MIXED_INPUT), MIXED_SHA256);
    let project = spiral_project_with_settings(MIXED_INPUT, None, |settings| {
        settings["filament_is_mixed"] = json!(["0", "0", "0"]);
        settings["filament_mixed_components"] = json!(["", "", ""]);
    });
    verify_loaded_rejection("mixed-filament-loaded-settings", &project);
}

#[test]
fn spiral_vase_rejects_incompatible_regions_like_native() {
    assert_eq!(super::sha256(TWO_REGION_INPUT), TWO_REGION_SHA256);
    verify_rejection("two-region", TWO_REGION_INPUT, None);
}

#[test]
fn spiral_vase_accepts_unsupported_wall_last_region_like_native() {
    assert_eq!(
        super::sha256(UNSUPPORTED_LAST_INPUT),
        UNSUPPORTED_LAST_SHA256
    );
    verify_acceptance(
        "unsupported-wall-last",
        UNSUPPORTED_LAST_INPUT,
        Some((
            "<metadata key=\"wall_loops\" value=\"4\"/>",
            "<metadata key=\"unsupported_wall_last\" value=\"1\"/>",
        )),
    );
}

fn verify_acceptance(label: &str, input: &[u8], model_edit: Option<(&str, &str)>) {
    let project = spiral_project(input, model_edit);
    let directory = super::evidence_directory(&format!("spiral-vase-{label}-"));
    let path = directory.join("input.3mf");
    fs::write(&path, &project).unwrap();
    let oracle = OrcaRunner::from_env().unwrap().map(|runner| {
        let output = directory.join("orca");
        fs::create_dir(&output).unwrap();
        stages::run(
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
        .unwrap();
        let gcode = fs::read(output.join("plate_1.gcode")).unwrap();
        assert!(!gcode.is_empty());
        json!({ "bytes": gcode.len() })
    });
    let validation = ares_core::validate_project_plate(&project, None, &ConfigOverrides::default());
    assert!(
        validation.is_ok(),
        "validation must accept like Native: {validation:?}; {directory:?}"
    );
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let sliced = runtime
        .block_on(crate::runner::application::slice_project_plate_validated(
            &project,
            GenerationMetadata::default(),
            None,
            &ConfigOverrides::default(),
            SlicerContext::new(0),
        ))
        .unwrap_or_else(|error| {
            panic!("validated slice must accept like Native: {error:?}; {directory:?}")
        });
    assert!(!sliced.is_empty());
    fs::write(directory.join("ares.gcode"), &sliced).unwrap();
    fs::write(
        directory.join("result.json"),
        serde_json::to_vec_pretty(&json!({
            "input_sha256": super::sha256(&project),
            "label": label,
            "oracle": oracle,
            "ares": { "bytes": sliced.len() },
        }))
        .unwrap(),
    )
    .unwrap();
}

fn verify_loaded_rejection(label: &str, input: &[u8]) {
    let directory = super::evidence_directory(&format!("spiral-vase-{label}-"));
    fs::write(directory.join("input.3mf"), input).unwrap();
    fs::write(directory.join("overlay.json"), LOADED_OVERLAY).unwrap();
    let args = [
        "--slice",
        "1",
        "--outputdir",
        "orca",
        "--load-settings",
        "overlay.json",
        "input.3mf",
    ];
    let oracle = OrcaRunner::from_env().unwrap().map(|runner| {
        let output = directory.join("orca");
        fs::create_dir(&output).unwrap();
        let error = stages::run(
            runner.bin(),
            args.map(str::to_owned),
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
        let report = read_report(&output.join("result.json"));
        assert_eq!(report["return_code"], -51);
        assert_eq!(report["error_string"], GENERIC_VALIDATION_ERROR);
        json!({
            "code": captured.code,
            "stderr": SPIRAL_MATERIAL_ERROR,
            "return_code": report["return_code"],
            "error_string": report["error_string"],
            "evidence": error.evidence,
        })
    });
    let ares_args = [
        "--slice",
        "1",
        "--outputdir",
        "ares-out",
        "--load-settings",
        "overlay.json",
        "input.3mf",
    ];
    fs::create_dir(directory.join("ares-out")).unwrap();
    let actual = crate::runner::application::cli_command()
        .current_dir(&directory)
        .args(ares_args)
        .output()
        .unwrap();
    fs::write(directory.join("ares.stdout"), &actual.stdout).unwrap();
    fs::write(directory.join("ares.stderr"), &actual.stderr).unwrap();
    assert_eq!(
        actual.status.code(),
        Some(if cfg!(unix) { 205 } else { -51 }),
        "{directory:?}: {}",
        String::from_utf8_lossy(&actual.stderr)
    );
    assert_eq!(
        actual.stderr,
        format!("{SPIRAL_MATERIAL_ERROR}\n").as_bytes(),
        "{directory:?}"
    );
    assert!(!directory.join("ares-out/plate_1.gcode").exists());
    let report = read_report(&directory.join("ares-out/result.json"));
    assert_eq!(report["return_code"], -51, "{directory:?}");
    assert_eq!(
        report["error_string"], GENERIC_VALIDATION_ERROR,
        "{directory:?}"
    );
    fs::write(
        directory.join("result.json"),
        serde_json::to_vec_pretty(&json!({
            "input_sha256": super::sha256(input),
            "label": label,
            "overlay": serde_json::from_str::<Value>(LOADED_OVERLAY).unwrap(),
            "expected_error": SPIRAL_MATERIAL_ERROR,
            "oracle": oracle,
            "ares": {
                "code": actual.status.code(),
                "stderr": SPIRAL_MATERIAL_ERROR,
                "return_code": report["return_code"],
                "error_string": report["error_string"],
            },
        }))
        .unwrap(),
    )
    .unwrap();
}

fn read_report(path: &std::path::Path) -> Value {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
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
    spiral_project_with_settings(input, model_edit, |_| {})
}

fn spiral_project_with_settings(
    input: &[u8],
    model_edit: Option<(&str, &str)>,
    mut edit_settings: impl FnMut(&mut Value),
) -> Vec<u8> {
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
            edit_settings(&mut settings);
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
