//! Config.cpp:882-923/1004-1060: typed JSON-array wire joining.

use std::{
    fs,
    io::{Cursor, Read, Write},
};

use crate::{
    OrcaRunner, golden,
    runner::{
        application,
        native_api_cli::{NativeCase, sha},
        native_stream_case, stages,
    },
};

const CONTROL: &[u8] = include_bytes!(
    "../../../../tests/parity/machine-acceleration-cache-rounding/stock-control.3mf"
);
const UPSTREAM: &[&str] = &[
    "Config.cpp:882-923,1004-1060",
    "PrintConfig.cpp:8595,10045-10070",
];

#[test]
fn thumbnails_string_array_complete_parity() {
    check("thumbnails", "thumbnails", &["32x32/PNG", "64x64/PNG"]);
}

#[test]
fn thumbnails_empty_array_complete_parity() {
    check("thumbnails-empty", "thumbnails", &[]);
}

#[test]
fn notes_string_array_complete_parity() {
    check(
        "notes",
        "notes",
        &["first stock token", "second stock token"],
    );
}

#[test]
fn mixed_thumbnail_array_ends_settings_like_native() {
    let project = with_option("thumbnails", serde_json::json!(["32x32/PNG", 64]));
    let root = tempfile::Builder::new()
        .prefix("project-settings-mixed-thumbnail-cutoff-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let input = root.join("input.3mf");
    let output = root.join("native");
    fs::write(&input, &project).unwrap();
    fs::create_dir(&output).unwrap();
    let runner = OrcaRunner::from_env().unwrap().unwrap();
    let native = stages::run(
        runner.bin(),
        [
            "--slice".to_owned(),
            "0".to_owned(),
            "--outputdir".to_owned(),
            output.to_str().unwrap().to_owned(),
            input.to_str().unwrap().to_owned(),
        ],
        stages::Stage::Slice,
        &root,
    );
    let native_error = native.as_ref().err().map(ToString::to_string);
    assert!(
        native_error.is_none(),
        "Native slice failed: {native_error:?}"
    );

    let loaded = ares_core::load_project(&project).unwrap();
    assert_eq!(
        loaded.settings().printer.remaining.thumbnails.as_str(),
        "48x48/PNG, 300x300/PNG"
    );
    let substitutions = ares_core::project_config_substitutions(&project).unwrap();
    assert!(
        substitutions.is_empty(),
        "rejected mixed arrays use Native's sorted-key cutoff without substitution: {substitutions:?}"
    );

    let cli = application::cli_command()
        .args(["slice", "-o"])
        .arg(root.join("ares.cli.gcode"))
        .arg(&input)
        .output()
        .unwrap();
    fs::write(root.join("ares.cli.stdout"), &cli.stdout).unwrap();
    fs::write(root.join("ares.cli.stderr"), &cli.stderr).unwrap();
    let native_gcode_exists = output.join("plate_1.gcode").is_file();
    let ares_gcode_exists = root.join("ares.cli.gcode").is_file();
    fs::write(
        root.join("mixed-thumbnail-reset.json"),
        serde_json::to_vec_pretty(&serde_json::json!({
            "input_sha256": sha(&project), "upstream": UPSTREAM,
            "native_stage_success": native_error.is_none(),
            "native_error": native_error,
            "native_gcode_exists": native_gcode_exists,
            "ares_api_success": true,
            "ares_thumbnails": loaded.settings().printer.remaining.thumbnails.as_str(),
            "substitution_count": substitutions.len(),
            "ares_cli_code": cli.status.code(),
            "ares_gcode_exists": ares_gcode_exists,
            "native_command_status_and_diagnostics": "command-*/status.json and stdout/stderr snapshots",
        }))
        .unwrap(),
    )
    .unwrap();
    assert!(cli.status.success());
    assert!(ares_gcode_exists);
}

#[test]
fn thumbnail_array_of_another_type_ends_the_settings_like_native() {
    let runner = OrcaRunner::from_env().unwrap().unwrap();
    for (label, value) in [
        ("bool", serde_json::json!([true])),
        ("null", serde_json::json!([null])),
        ("number", serde_json::json!([64])),
    ] {
        let root = tempfile::Builder::new()
            .prefix(&format!("project-settings-{label}-thumbnail-"))
            .tempdir_in(crate::artifacts::root_from_env().unwrap())
            .unwrap()
            .keep();
        let input = root.join("input.3mf");
        fs::write(&input, with_option("thumbnails", value)).unwrap();
        let native = root.join("native.json");
        stages::run(
            runner.bin(),
            [
                "--export-settings".to_owned(),
                native.to_str().unwrap().to_owned(),
                input.to_str().unwrap().to_owned(),
            ],
            stages::Stage::Export,
            &root,
        )
        .unwrap_or_else(|error| panic!("Native settings export: {error}; {root:?}"));
        let ares = root.join("ares.json");
        let output = std::process::Command::new(env!("CARGO_BIN_EXE_ares"))
            .current_dir(&root)
            .arg("--export-settings")
            .arg(&ares)
            .arg(&input)
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}; {root:?}");
        let [native, ares] = [native, ares].map(|path| {
            serde_json::from_slice::<serde_json::Value>(&fs::read(path).unwrap()).unwrap()
        });
        assert_eq!(native, ares, "{root:?}");
    }
}

#[test]
fn mixed_array_variants_end_settings_like_native() {
    let runner = OrcaRunner::from_env().unwrap().unwrap();
    let variants = [
        (
            "string_number",
            serde_json::json!(["monotonicline", 1]),
            "2",
        ),
        (
            "number_string",
            serde_json::json!([1, "monotonicline"]),
            "2",
        ),
        (
            "string_null",
            serde_json::json!(["monotonicline", null]),
            "2",
        ),
        (
            "nested_arrays",
            serde_json::json!([["monotonicline"], ["monotonicline"]]),
            "7",
        ),
        (
            "nested_mixed",
            serde_json::json!([["monotonicline"], 1]),
            "2",
        ),
        ("number_number", serde_json::json!([1, 1.5]), "2"),
        ("bool_number", serde_json::json!([true, 1]), "2"),
        ("numbers_only", serde_json::json!([1, 2]), "2"),
        ("bools_only", serde_json::json!([true, false]), "2"),
        ("object_value", serde_json::json!({"a": 1}), "7"),
    ];
    for (label, value, expected_after) in variants {
        let root = tempfile::Builder::new()
            .prefix(&format!("project-settings-mixed-{label}-"))
            .tempdir_in(crate::artifacts::root_from_env().unwrap())
            .unwrap()
            .keep();
        let input = root.join("input.3mf");
        let project = with_settings(&[
            ("top_surface_pattern", value),
            ("bottom_shell_layers", serde_json::json!("6")),
            ("wall_loops", serde_json::json!("7")),
        ]);
        fs::write(&input, &project).unwrap();
        let native = root.join("native.json");
        stages::run(
            runner.bin(),
            [
                "--export-settings".to_owned(),
                native.to_str().unwrap().to_owned(),
                "input.3mf".to_owned(),
            ],
            stages::Stage::Export,
            &root,
        )
        .unwrap_or_else(|error| panic!("Native export {label}: {error}; {root:?}"));
        let ares = root.join("ares.json");
        let output = std::process::Command::new(env!("CARGO_BIN_EXE_ares"))
            .current_dir(&root)
            .args(["--export-settings", "ares.json", "input.3mf"])
            .output()
            .unwrap();
        assert!(output.status.success(), "{label}: {output:?}; {root:?}");
        let native: serde_json::Value = serde_json::from_slice(&fs::read(native).unwrap()).unwrap();
        let ares: serde_json::Value = serde_json::from_slice(&fs::read(ares).unwrap()).unwrap();
        assert_eq!(native, ares, "{label}: settings differ at {root:?}");
        assert_eq!(
            native["bottom_shell_layers"],
            serde_json::json!("6"),
            "{label}"
        );
        assert_eq!(
            native["wall_loops"],
            serde_json::json!(expected_after),
            "{label}"
        );
        assert_eq!(
            native["top_surface_pattern"],
            serde_json::json!("monotonicline"),
            "{label}"
        );
        let stderr = String::from_utf8_lossy(&output.stderr);
        if label == "nested_arrays" {
            assert!(stderr.contains("top_surface_pattern"), "{label}: {stderr}");
        } else {
            assert!(!stderr.contains("warning:"), "{label}: {stderr}");
        }
    }
}

fn with_settings(entries: &[(&str, serde_json::Value)]) -> Vec<u8> {
    const MEMBER: &str = "Metadata/project_settings.config";
    let mut archive = zip::ZipArchive::new(Cursor::new(CONTROL)).unwrap();
    let mut json = String::new();
    archive
        .by_name(MEMBER)
        .unwrap()
        .read_to_string(&mut json)
        .unwrap();
    let mut settings: serde_json::Value = serde_json::from_str(&json).unwrap();
    for (key, value) in entries {
        settings
            .as_object_mut()
            .unwrap()
            .insert((*key).to_owned(), value.clone());
    }
    let changed = serde_json::to_vec(&settings).unwrap();
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let entry = archive.by_index(index).unwrap();
        if entry.name() == MEMBER {
            writer
                .start_file(MEMBER, zip::write::SimpleFileOptions::default())
                .unwrap();
            writer.write_all(&changed).unwrap();
        } else {
            writer.raw_copy_file(entry).unwrap();
        }
    }
    writer.finish().unwrap().into_inner()
}

fn check(label: &str, key: &str, values: &[&str]) {
    let project = with_option(key, serde_json::json!(values));
    let scalar = with_option(key, serde_json::json!(values.join(",")));
    let (reference, _) = native_stream_case::qualify(
        ("project-scalar-string-arrays", UPSTREAM),
        label,
        &project,
        &sha(&project),
        false,
    );
    let runner = OrcaRunner::from_env().unwrap().unwrap();
    let control = NativeCase::slice(&runner, &scalar, "project-scalar-string-control-");
    let normalized = |value: &str| {
        golden::normalize_one_generator_line(value.as_bytes(), golden::GeneratorKind::Orca).unwrap()
    };
    let difference =
        golden::first_difference(&normalized(&control.native), &normalized(&reference.native))
            .map(|value| value.to_string());
    fs::write(
        reference.root.join("native-scalar-comparison.json"),
        serde_json::to_vec_pretty(&serde_json::json!({
            "array_sha256": sha(&project), "scalar_sha256": sha(&scalar),
            "scalar_root": control.root, "array_root": reference.root,
            "native_scalar_difference": difference, "complete_ordered_comparison": true,
            "join_separator": ",", "option_kind": "coString",
        }))
        .unwrap(),
    )
    .unwrap();
    assert!(
        difference.is_none(),
        "Native scalar control: {difference:?}"
    );
    reference.compare(ares_core::GenerationMetadata::deterministic(
        2026, 8, 27, 0, 0, 0,
    ));
}

fn with_option(key: &str, value: serde_json::Value) -> Vec<u8> {
    const MEMBER: &str = "Metadata/project_settings.config";
    let mut archive = zip::ZipArchive::new(Cursor::new(CONTROL)).unwrap();
    let mut json = String::new();
    archive
        .by_name(MEMBER)
        .unwrap()
        .read_to_string(&mut json)
        .unwrap();
    let mut settings: serde_json::Value = serde_json::from_str(&json).unwrap();
    settings
        .as_object_mut()
        .unwrap()
        .insert(key.to_owned(), value);
    let changed = serde_json::to_vec(&settings).unwrap();
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let entry = archive.by_index(index).unwrap();
        if entry.name() == MEMBER {
            writer
                .start_file(MEMBER, zip::write::SimpleFileOptions::default())
                .unwrap();
            writer.write_all(&changed).unwrap();
        } else {
            writer.raw_copy_file(entry).unwrap();
        }
    }
    writer.finish().unwrap().into_inner()
}
