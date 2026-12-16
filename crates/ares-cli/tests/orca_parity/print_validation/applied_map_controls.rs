//! Print applied map precedes ToolOrdering.cpp:1288-1303 late recommendation.
use ares_core::{ConfigOverrides, GenerationMetadata, ProjectSettings, SliceError, SlicerContext};
use serde_json::json;

#[test]
fn print_applied_map_global_manual_does_not_override_plate_auto() {
    super::layer_nozzle::verify(
        json!({"raft_layers":"2","support_filament":"2","support_interface_filament":"2","filament_diameter":["1.75","1.75"],"filament_map":["1","1"],"initial_layer_print_height":"0.3","filament_map_mode":"Manual"}),
    );
}

#[test]
fn print_applied_map_flat_shared_map_retains_height_error() {
    let fields = json!({"nozzle_diameter":["0.2"],"layer_height":"0.2","initial_layer_print_height":"0.3","raft_layers":"2","support_filament":"2","support_interface_filament":"2","filament_diameter":["1.75","1.75"],"filament_map":["1","1"]});
    let settings: ProjectSettings = serde_json::from_value(fields.clone()).unwrap();
    let actual = ares_core::validate_print(&settings, false);
    let directory = super::evidence_directory("print-map-flat-");
    std::fs::write(
        directory.join("result.json"),
        serde_json::to_vec_pretty(
            &json!({"settings":fields,"actual":actual.as_ref().map_err(ToString::to_string)}),
        )
        .unwrap(),
    )
    .unwrap();
    assert!(
        matches!(actual,Err(SliceError::Validate { message: ref text, .. }) if text=="Layer height cannot exceed nozzle diameter."),
        "{actual:?}; {directory:?}"
    );
}

#[test]
fn print_applied_map_invalid_input_reaches_same_validation_as_native() {
    let input = include_bytes!(
        "../../../../../.generated-fixtures/tests/parity/validation/minimum-width-ender3s1plus-0.2.3mf"
    );
    let directory = super::evidence_directory("print-map-invalid-");
    let input_path = directory.join("input.3mf");
    std::fs::write(&input_path, input).unwrap();
    let runner = crate::runner::OrcaRunner::from_env().unwrap().unwrap();
    for (index, (map_csv, map)) in [("1,0", json!(["1", "0"])), ("1,2", json!(["1", "2"]))]
        .into_iter()
        .enumerate()
    {
        let fields = json!({"filament_diameter":["1.75","1.75"],"filament_map":map});
        let overrides = ConfigOverrides::from_json(fields.to_string().as_bytes()).unwrap();
        let actual = ares_core::validate_project_plate(input, None, &overrides);
        let output = directory.join(format!("native-{index}"));
        std::fs::create_dir(&output).unwrap();
        let native = crate::runner::stages::run(
            runner.bin(),
            [
                "--filament-diameter".to_owned(),
                "1.75,1.75".to_owned(),
                "--filament-map".to_owned(),
                map_csv.to_owned(),
                "--slice".to_owned(),
                "1".to_owned(),
                "--export-3mf".to_owned(),
                "out.3mf".to_owned(),
                input_path.to_string_lossy().into_owned(),
            ],
            crate::runner::stages::Stage::Slice,
            &output,
        );
        let error = native.unwrap_err();
        let captured = error.captured.as_ref().unwrap();
        assert_eq!(
            captured.code,
            Some(if cfg!(unix) { 205 } else { -51 }),
            "{error}"
        );
        assert_eq!(captured.stderr, b"Line width too small\n", "{error}");
        std::fs::write(
            output.join("result.json"),
            serde_json::to_vec_pretty(&json!({
                "input_sha256": super::sha256(input),
                "overrides": fields,
                "native_code": captured.code,
                "native_stderr": String::from_utf8_lossy(&captured.stderr),
                "actual": actual.as_ref().map_err(ToString::to_string),
            }))
            .unwrap(),
        )
        .unwrap();
        assert!(
            matches!(actual, Err(SliceError::Validate { message: ref text, .. }) if text == "Line width too small"),
            "{actual:?}; {output:?}"
        );
    }
}

/// A used filament past filament_map reads the first entry (`get_at`, Print.cpp:2565-2571), so Native
/// reports the next check or slices; it never rejects the map.
#[test]
fn print_applied_map_flat_missing_map_entry_reads_the_first_like_native() {
    let input = include_bytes!("../../../../../tests/parity/export-stl-plain-raw/plain.3mf");
    let hash = "707e3d77745212e4eaa688dd2198783c98e31865f1f03a96a32e83d595cd9c44";
    assert_eq!(super::sha256(input), hash);
    let directory = super::evidence_directory("print-map-missing-");
    let path = directory.join("input.3mf");
    std::fs::write(&path, input).unwrap();
    let runner = crate::runner::OrcaRunner::from_env().unwrap().unwrap();
    for (label, reset, expected) in [
        ("no-reset", None, Some(super::RELATIVE_ERROR)),
        ("reset", Some("G92 E0"), None),
    ] {
        let mut fields = json!({"nozzle_diameter":["0.4"],"filament_diameter":["1.75","1.75"],"filament_map":["1"],"enable_support":"1","support_filament":"2","support_interface_filament":"2"});
        let mut arguments = [
            "--nozzle-diameter",
            "0.4",
            "--filament-diameter",
            "1.75,1.75",
            "--filament-map",
            "1",
            "--enable-support=1",
            "--support-filament",
            "2",
            "--support-interface-filament",
            "2",
        ]
        .map(str::to_owned)
        .to_vec();
        if let Some(reset) = reset {
            fields["layer_change_gcode"] = json!(reset);
            arguments.extend(["--layer-change-gcode".to_owned(), reset.to_owned()]);
        }
        let output = directory.join(label);
        std::fs::create_dir(&output).unwrap();
        arguments.extend([
            "--slice".to_owned(),
            "0".to_owned(),
            "--outputdir".to_owned(),
        ]);
        arguments.extend([
            output.to_string_lossy().into_owned(),
            path.to_string_lossy().into_owned(),
        ]);
        let native = crate::runner::stages::run(
            runner.bin(),
            arguments,
            crate::runner::stages::Stage::Slice,
            &output,
        );
        match expected {
            Some(message) => {
                let error = native.unwrap_err();
                let captured = error.captured.as_ref().unwrap();
                assert_eq!(
                    captured.code,
                    Some(if cfg!(unix) { 205 } else { -51 }),
                    "{error}"
                );
                assert_eq!(
                    captured.stderr,
                    format!("{message}\n").as_bytes(),
                    "{error}"
                );
                assert!(!output.join("plate_1.gcode").exists());
            }
            None => {
                native.unwrap();
                assert!(output.join("plate_1.gcode").exists());
            }
        }
        let settings: ProjectSettings = serde_json::from_value(fields.clone()).unwrap();
        let actual = ares_core::validate_print(&settings, false);
        std::fs::write(
            output.join("result.json"),
            serde_json::to_vec_pretty(&json!({
                "input_sha256":hash,"settings":fields,"native_error":expected,
                "actual":actual.as_ref().map_err(ToString::to_string),
            }))
            .unwrap(),
        )
        .unwrap();
        match expected {
            Some(message) => assert!(
                matches!(actual, Err(SliceError::Validate { message: ref text, .. }) if text == message),
                "{actual:?}; {output:?}"
            ),
            None => assert!(actual.is_ok(), "{actual:?}; {output:?}"),
        }
    }
}

#[test]
fn print_applied_map_unchanged_recommendation_preserves_export_bytes() {
    // Print.cpp:4661-4755: a single-colour applied map equals the recommendation.
    let fields = json!({"before_layer_change_gcode":"G92 E0\n"});
    let overrides = ConfigOverrides::from_json(fields.to_string().as_bytes()).unwrap();
    let metadata = GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0);
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let gcode = runtime
        .block_on(crate::runner::application::slice_project_plate_validated(
            super::RELATIVE_INPUT,
            metadata,
            None,
            &overrides,
            SlicerContext::new(0),
        ))
        .unwrap();
    let directory = super::evidence_directory("print-map-export-");
    std::fs::write(directory.join("ares.gcode"), &gcode).unwrap();
    let input = directory.join("input.3mf");
    std::fs::write(&input, super::RELATIVE_INPUT).unwrap();
    let runner = crate::runner::OrcaRunner::from_env().unwrap().unwrap();
    let mut comparisons = Vec::new();
    for label in ["native", "native-replay"] {
        let output = directory.join(label);
        std::fs::create_dir(&output).unwrap();
        crate::runner::stages::run_live(
            runner.bin(),
            [
                "--before-layer-change-gcode".to_owned(),
                "G92 E0\n".to_owned(),
                "--slice".to_owned(),
                "0".to_owned(),
                "--outputdir".to_owned(),
                output.to_string_lossy().into_owned(),
                input.to_string_lossy().into_owned(),
            ],
            crate::runner::stages::Stage::Slice,
            &output,
        )
        .unwrap();
        let native = std::fs::read(output.join("plate_1.gcode")).unwrap();
        let comparison = crate::golden::compare_ordered_bytes_generator_only(&native, &gcode);
        comparisons.push(json!({
            "label":label,"native_sha256":super::sha256(&native),"comparison":comparison,
        }));
        std::fs::write(
            directory.join("result.json"),
            serde_json::to_vec_pretty(&json!({
                "input_sha256":super::sha256(super::RELATIVE_INPUT),"overrides":fields,
                "ares_sha256":super::sha256(&gcode),"comparisons":comparisons,
            }))
            .unwrap(),
        )
        .unwrap();
        comparison.unwrap_or_else(|error| panic!("{error}; {directory:?}"));
    }
    let exported = std::str::from_utf8(&gcode).unwrap();
    assert!(exported.lines().any(|line| line == "; filament_map = 1"));
    assert!(
        exported
            .lines()
            .any(|line| line == "; before_layer_change_gcode = G92 E0\\n")
    );
}
