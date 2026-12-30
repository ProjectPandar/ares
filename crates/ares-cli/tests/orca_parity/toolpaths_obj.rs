//! `GCodeViewer::export_toolpaths_to_obj` (`GCodeViewer.cpp:2794-3110`) bytes
//! against the source-cut native probe over real G-code fixtures.

use std::{fs, path::PathBuf, process::Command};

use ares_core::{ProjectSettings, gcode_processor};
use ares_vgcode::{
    GCodeExtrusionRole, OptionType, ViewType, ViewerImpl,
    convert::from_processor_result_with_belt_xform, export_toolpaths_obj,
};
use serde_json::Value;

const CASES: &[(&str, &str, &str)] = &[
    ("single-default", "single.gcode", r#"{}"#),
    (
        "single-partial-layers",
        "single.gcode",
        r#"{"layers":[1,2],"top_layer_only":false}"#,
    ),
    (
        "single-top-layer-only",
        "single.gcode",
        r#"{"layers":[1,2],"top_layer_only":true}"#,
    ),
    (
        "single-spiral-vase",
        "single.gcode",
        r#"{"layers":[1,1],"top_layer_only":true,"spiral_vase":true}"#,
    ),
    ("arcs-default", "arcs.gcode", r#"{}"#),
    ("arcs-tool-colors", "arcs.gcode", r#"{"view_type":"Tool"}"#),
    ("multi-tower-default", "multi-tower.gcode", r#"{}"#),
    (
        "multi-tower-tool-colors",
        "multi-tower.gcode",
        r#"{"view_type":"Tool"}"#,
    ),
    (
        "multi-tower-partial-layers",
        "multi-tower.gcode",
        r#"{"layers":[2,5],"top_layer_only":false}"#,
    ),
    (
        "multi-tower-visible-range",
        "multi-tower.gcode",
        r#"{"visible_range":[200,900],"top_layer_only":false}"#,
    ),
    ("belt-default", "belt.gcode", r#"{}"#),
    (
        "belt-tilted-transform",
        "belt.gcode",
        r#"{"belt_xform":[1,0,0,0, 0,0.7071067811865476,-0.7071067811865476,0, 0,0.7071067811865476,0.7071067811865476,0, 0,0,0,1]}"#,
    ),
];

#[test]
fn toolpaths_obj_bytes_match_native_probe() {
    let Some(probe) = std::env::var_os("ARES_ORCA_TOOLPATHS_OBJ_BIN").map(PathBuf::from) else {
        eprintln!("SKIPPED: ARES_ORCA_TOOLPATHS_OBJ_BIN is unset; toolpath OBJ probe not executed");
        return;
    };
    let repo = crate::runner::repo_root();
    for (label, fixture, options_json) in CASES {
        let root = tempfile::Builder::new()
            .prefix("toolpaths-obj-probe-")
            .tempdir_in(crate::artifacts::root_from_env().unwrap())
            .unwrap()
            .keep();
        let gcode_path = repo.join("tests/parity/toolpaths-obj").join(fixture);
        let gcode = fs::read_to_string(&gcode_path).unwrap();
        let options_path = root.join("options.json");
        fs::write(&options_path, options_json).unwrap();
        let native_obj = root.join("native.obj");
        let native_mtl = root.join("native.mtl");
        let config_path = root.join("settings.json");
        let output = Command::new(&probe)
            .args([
                "gcode",
                gcode_path.to_str().unwrap(),
                native_obj.to_str().unwrap(),
                options_path.to_str().unwrap(),
                config_path.to_str().unwrap(),
            ])
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{label}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let expected_obj = fs::read(&native_obj).unwrap();
        let expected_mtl = fs::read(&native_mtl).unwrap();

        let config_bytes = fs::read(&config_path).unwrap();
        let config_json: Value = serde_json::from_slice(&config_bytes).unwrap();
        let bbl_printer = config_json
            .get("printer_model")
            .and_then(Value::as_str)
            .is_some_and(|model| model.starts_with("Bambu Lab"));
        let settings: ProjectSettings = serde_json::from_slice(&config_bytes).unwrap();
        let processed = gcode_processor::process_gcode(&gcode, &settings, bbl_printer, false);
        let mut result = processed.result;
        result.extruder_colors = (0..settings.filament.gcode.filament_diameter.0.len())
            .map(|index| {
                settings
                    .filament
                    .gcode
                    .filament_colour
                    .0
                    .get(index)
                    .filter(|value| !value.is_empty())
                    .cloned()
                    .unwrap_or_else(|| "#FF8000".to_owned())
            })
            .collect();
        let options: Value = serde_json::from_str(options_json).unwrap();
        let belt = options.get("belt_xform").map(|values| {
            std::array::from_fn(|row| {
                std::array::from_fn(|column| values[row * 4 + column].as_f64().unwrap())
            })
        });
        let mut converted = from_processor_result_with_belt_xform(&result, belt);
        if let Some(spiral) = options.get("spiral_vase").and_then(Value::as_bool) {
            converted.spiral_vase_mode = spiral;
        }
        let mut viewer = ViewerImpl::default();
        viewer.load(converted);
        apply_options(&mut viewer, &options);
        let mut actual_obj = Vec::new();
        let mut actual_mtl = Vec::new();
        export_toolpaths_obj(
            &mut viewer,
            "native.obj",
            ares_core::ORCA_SLICER_COMPATIBILITY_VERSION,
            |chunk| {
                actual_obj.extend_from_slice(chunk);
                Ok::<(), std::io::Error>(())
            },
            |chunk| {
                actual_mtl.extend_from_slice(chunk);
                Ok::<(), std::io::Error>(())
            },
        )
        .unwrap();
        assert_eq!(
            without_version_lines(&actual_obj),
            without_version_lines(&expected_obj),
            "{label}: OBJ bytes"
        );
        assert_eq!(
            without_version_lines(&actual_mtl),
            without_version_lines(&expected_mtl),
            "{label}: MTL bytes"
        );
    }
}

fn apply_options(viewer: &mut ViewerImpl, options: &Value) {
    let top_layer_only = options
        .get("top_layer_only")
        .and_then(Value::as_bool)
        .unwrap_or(true);
    if viewer.is_top_layer_only_view_range() != top_layer_only {
        viewer.toggle_top_layer_only_view_range();
    }
    if let Some(layers) = options.get("layers") {
        viewer.set_layers_view_range(
            layers[0].as_u64().unwrap() as usize,
            layers[1].as_u64().unwrap() as usize,
        );
    }
    if let Some(range) = options.get("visible_range") {
        viewer.set_view_visible_range(
            range[0].as_u64().unwrap() as usize,
            range[1].as_u64().unwrap() as usize,
        );
    }
    if let Some(roles) = options.get("hide_roles") {
        for id in roles.as_array().unwrap() {
            let role = GCodeExtrusionRole::ALL[id.as_u64().unwrap() as usize];
            viewer.toggle_extrusion_role_visibility(role);
        }
    }
    if let Some(options) = options.get("hide_options") {
        for id in options.as_array().unwrap() {
            let option = OptionType::ALL[id.as_u64().unwrap() as usize];
            viewer.toggle_option_visibility(option);
        }
    }
    if let Some(name) = options.get("view_type").and_then(Value::as_str) {
        let view = ViewType::ALL
            .into_iter()
            .find(|view| format!("{view:?}") == name)
            .unwrap();
        viewer.set_view_type(view);
    }
}

fn without_version_lines(bytes: &[u8]) -> Vec<u8> {
    let text = String::from_utf8_lossy(bytes);
    let mut out = String::new();
    for line in text.split_inclusive('\n') {
        if line.starts_with("# Generated by ") {
            out.push_str("# Generated by <version>\n");
        } else {
            out.push_str(line);
        }
    }
    out.into_bytes()
}
