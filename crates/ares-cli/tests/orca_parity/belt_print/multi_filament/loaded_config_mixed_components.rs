#[path = "loaded_config_mixed_components/component_structure.rs"]
mod component_structure;
#[path = "loaded_config_mixed_components/component_tokens.rs"]
mod component_tokens;
#[path = "loaded_config_mixed_components/conversion_range.rs"]
mod conversion_range;
#[path = "loaded_config_mixed_components/gradient_parsers.rs"]
mod gradient_parsers;
#[path = "loaded_config_mixed_components/ratio_tokens.rs"]
mod ratio_tokens;
#[path = "loaded_config_mixed_components/slot_prerequisite.rs"]
mod slot_prerequisite;

use std::{fs, path::Path};

use serde_json::{Map, Value, json};

use super::{Witness, configure_filaments};
use crate::object_emission_cases::belt_print::{
    ARGS, OrcaRunner, compare_project_with_native, project, rewrite_project, run_ares_with_args,
    stages,
};

const STANDARD: &[u8] =
    include_bytes!("../../../../../../tests/parity/belt-placement/mixed-range-standard.3mf");
const STOCK: &[u8] =
    include_bytes!("../../../../../../tests/parity/belt-placement/mixed-range-stock.3mf");
const CARTESIAN: &[u8] =
    include_bytes!("../../../../../../tests/parity/mixed-filament-runtime/alternating.3mf");
const BELT_ERROR: &str = "slot 2: component 2 out of range (max physical filament index is 1)";

#[test]
fn rejects_out_of_range_component_on_standard_belt() {
    compare_rejection("standard-belt", STANDARD, BELT_ERROR);
}

#[test]
fn rejects_out_of_range_component_on_stock_belt() {
    compare_rejection("stock-belt", STOCK, BELT_ERROR);
}

#[test]
fn rejects_out_of_range_component_on_cartesian_printer() {
    let input = edit_settings(CARTESIAN, |settings| {
        settings.get_mut("filament_mixed_components").unwrap()[2] = json!("1,3");
    });
    compare_rejection(
        "cartesian",
        &input,
        "slot 3: component 3 out of range (max physical filament index is 2)",
    );
}

#[test]
fn rejects_a_mixed_slot_referencing_itself() {
    let input = cartesian_components(&["0", "1", "0"], &["", "1,2", ""]);
    compare_rejection(
        "cartesian-self-reference",
        &input,
        "slot 2: cannot reference itself as a component",
    );
}

#[test]
fn rejects_a_component_that_references_another_mixed_slot() {
    let input = cartesian_components(&["0", "1", "0", "0", "1"], &["", "1,3", "", "", "1,2"]);
    compare_rejection(
        "cartesian-mixed-reference",
        &input,
        "slot 5: component 2 references a mixed filament slot",
    );
}

#[test]
fn first_component_range_error_precedes_later_self_reference() {
    let input = cartesian_components(&["0", "1", "0"], &["", "3,2", ""]);
    compare_rejection(
        "cartesian-range-before-self",
        &input,
        "slot 2: component 3 out of range (max physical filament index is 2)",
    );
}

#[test]
fn rejects_a_nonpositive_mixed_ratio() {
    compare_loaded_rejection(
        "cartesian-nonpositive-ratio",
        &cartesian_ratios("1,2", "0,1"),
        "filament_mixed_sublayer_ratios: slot 3: ratio must be positive (got 0)\n",
    );
}

#[test]
fn rejects_a_mixed_ratio_count_that_differs_from_components() {
    compare_loaded_rejection(
        "cartesian-ratio-count",
        &cartesian_ratios("1,2", "1"),
        "filament_mixed_sublayer_ratios: slot 3: the ratio count must match the component count: expected 2, got 1\n",
    );
}

#[test]
fn reports_mixed_component_and_ratio_errors_in_key_order() {
    compare_loaded_rejection(
        "cartesian-component-and-ratio-errors",
        &cartesian_ratios("1,3", "0"),
        concat!(
            "filament_mixed_components: slot 3: component 3 out of range (max physical filament index is 2)\n",
            "filament_mixed_sublayer_ratios: slot 3: ratio must be positive (got 0)\n",
        ),
    );
}

#[test]
fn rejects_a_mixed_gradient_with_three_components() {
    compare_loaded_rejection(
        "cartesian-three-component-gradient",
        &cartesian_gradient("1,2,3", "", true),
        "filament_mixed_gradient: slot 4: gradient requires exactly 2 components\n",
    );
}

#[test]
fn reports_mixed_component_gradient_and_ratio_errors_in_key_order() {
    compare_loaded_rejection(
        "cartesian-component-gradient-and-ratio-errors",
        &cartesian_gradient("1,2,4", "0", true),
        concat!(
            "filament_mixed_components: slot 4: component 4 out of range (max physical filament index is 3)\n",
            "filament_mixed_gradient: slot 4: gradient requires exactly 2 components\n",
            "filament_mixed_sublayer_ratios: slot 4: ratio must be positive (got 0)\n",
        ),
    );
}

#[test]
fn prints_three_components_with_mixed_gradient_disabled() {
    assert_loaded_slice_succeeds(
        "cartesian-gradient-disabled",
        &cartesian_gradient("1,2,3", "", false),
    );
}

#[test]
fn prints_two_components_with_mixed_gradient_enabled() {
    assert_loaded_slice_succeeds(
        "cartesian-two-component-gradient",
        &cartesian_gradient("1,2", "", true),
    );
}

#[test]
fn prints_with_an_empty_mixed_ratio() {
    compare_project_with_native(
        "cartesian-empty-ratio",
        cartesian_ratios("1,2", ""),
        |native| {
            let (_, layers) = native.split_once("; CHANGE_LAYER\n").unwrap();
            let (mut tool, mut outer_wall) = (None, false);
            let mut printed = [false; 2];
            for line in layers
                .lines()
                .take_while(|line| *line != "; CONFIG_BLOCK_START")
            {
                if let Some(feature) = line.strip_prefix("; FEATURE: ") {
                    outer_wall = feature == "Outer wall";
                } else if let Some(id) = line
                    .strip_prefix('T')
                    .and_then(|id| id.parse::<usize>().ok())
                {
                    tool = Some(id);
                } else if outer_wall
                    && super::extrudes(line)
                    && let Some(printed) = tool.and_then(|id| printed.get_mut(id))
                {
                    *printed = true;
                }
            }
            assert_eq!(
                printed,
                [true, true],
                "expected Native outer-wall extrusion with T0 and T1"
            );
        },
    );
}

#[test]
fn prints_belt_project_with_unmixed_slots() {
    let input = edit_settings(STANDARD, |settings| {
        settings.remove("filament_is_mixed");
        settings.remove("filament_mixed_components");
    });
    compare_project_with_native("unmixed-slots", input, |native| {
        assert_eq!(Witness::of(native).tools("Outer wall"), [0, 1]);
    });
}

#[test]
fn in_range_belt_components_slice_like_native() {
    let input = edit_settings(&project(true, false, &[], false), |settings| {
        configure_filaments(settings, 3);
        settings.insert("filament_is_mixed".into(), json!(["0", "0", "1"]));
        settings.insert("filament_mixed_components".into(), json!(["", "", "1,2"]));
        settings.insert("outer_wall_filament_id".into(), json!("3"));
    });
    compare_project_with_native("in-range-belt-components", input, |_| {});
}

fn compare_rejection(name: &str, input: &[u8], detail: &str) {
    compare_loaded_rejection(
        name,
        input,
        &format!("filament_mixed_components: {detail}\n"),
    );
}

fn compare_loaded_rejection(name: &str, input: &[u8], diagnostics: &str) {
    compare_loaded_rejection_with_profile(name, input, diagnostics, None);
}

fn compare_loaded_rejection_with_profile(
    name: &str,
    input: &[u8],
    diagnostics: &str,
    process: Option<&Value>,
) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("mixed filament rejection requires Native OrcaSlicer");
        return;
    };
    let work = runner.work_dir().join(name);
    let out = work.join("out");
    let args = prepare_loaded_case(&work, input, process);
    let native = stages::run(
        runner.bin(),
        args.iter().map(|arg| (*arg).to_owned()),
        stages::Stage::Slice,
        &work,
    )
    .unwrap_err()
    .captured
    .unwrap();
    let stderr = format!("Param values in 3mf/config error: \n{diagnostics}");
    assert_eq!(native.code, Some(238), "{work:?}");
    assert_eq!(native.stderr, stderr.as_bytes(), "{work:?}");
    check_report(&out);
    fs::rename(&out, work.join("native")).unwrap();
    fs::create_dir(&out).unwrap();
    let actual = run_ares_with_args(&work, &args);
    assert_eq!(
        actual.status.code(),
        native.code,
        "{work:?}: {}",
        String::from_utf8_lossy(&actual.stderr)
    );
    assert_eq!(actual.stderr, native.stderr, "{work:?}");
    check_report(&out);
}

fn assert_loaded_slice_succeeds(name: &str, input: &[u8]) {
    check_loaded_slice(name, input, None, |_| {});
}

// These controls check loaded validation and the config footer, not toolpaths.
fn check_loaded_slice(name: &str, input: &[u8], process: Option<&Value>, check: impl Fn(&str)) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("mixed gradient controls require Native OrcaSlicer");
        return;
    };
    let work = runner.work_dir().join(name);
    let out = work.join("out");
    let args = prepare_loaded_case(&work, input, process);
    stages::run(
        runner.bin(),
        args.iter().map(|arg| (*arg).to_owned()),
        stages::Stage::Slice,
        &work,
    )
    .unwrap();
    let native = work.join("native");
    fs::rename(&out, &native).unwrap();
    let check_gcode = |dir: &Path| {
        let gcode = fs::read_to_string(dir.join("plate_1.gcode")).unwrap();
        assert!(!gcode.is_empty(), "no G-code in {dir:?}");
        check(&gcode);
    };
    check_gcode(&native);
    fs::create_dir(&out).unwrap();
    let actual = run_ares_with_args(&work, &args);
    assert!(
        actual.status.success(),
        "{work:?}: {}",
        String::from_utf8_lossy(&actual.stderr)
    );
    check_gcode(&out);
}

fn prepare_loaded_case(work: &Path, input: &[u8], process: Option<&Value>) -> Vec<&'static str> {
    fs::create_dir_all(work.join("out")).unwrap();
    fs::write(work.join("input.3mf"), input).unwrap();
    let mut args = ARGS.to_vec();
    if let Some(process) = process {
        fs::write(
            work.join("overlay.json"),
            serde_json::to_vec(process).unwrap(),
        )
        .unwrap();
        args.extend(["--load-settings", "overlay.json"]);
    }
    args
}

fn check_report(out: &Path) {
    let report: Value =
        serde_json::from_slice(&fs::read(out.join("result.json")).unwrap()).unwrap();
    assert_eq!(report["return_code"], -18, "{out:?}");
    assert_eq!(
        report["error_string"], "Invalid parameter value(s) included in the 3mf file.",
        "{out:?}"
    );
    assert!(
        fs::read_dir(out).unwrap().all(|entry| {
            entry
                .unwrap()
                .path()
                .extension()
                .is_none_or(|ext| ext != "gcode")
        }),
        "unexpected G-code in {out:?}"
    );
}

fn cartesian_components(flags: &[&str], components: &[&str]) -> Vec<u8> {
    let slots = flags.len();
    edit_settings(CARTESIAN, |settings| {
        for (key, value) in settings.iter_mut() {
            if key.starts_with("filament_")
                && let Some(values) = value.as_array_mut()
                && values.len() == 3
            {
                values.resize(slots, values[0].clone());
            }
        }
        let matrix = (0..slots)
            .flat_map(|from| (0..slots).map(move |to| if from == to { "0" } else { "280" }))
            .collect::<Vec<_>>();
        for (key, value) in [
            ("filament_is_mixed", json!(flags)),
            ("filament_mixed_components", json!(components)),
            ("filament_mixed_sublayer_ratios", json!(vec![""; slots])),
            ("filament_mixed_gradient", json!(vec!["0"; slots])),
            ("inherits_group", json!(vec![""; slots + 2])),
            ("flush_volumes_matrix", json!(matrix)),
            ("flush_volumes_vector", json!(vec!["140"; slots * 2])),
        ] {
            settings.insert(key.to_owned(), value);
        }
    })
}

fn cartesian_ratios(components: &str, ratios: &str) -> Vec<u8> {
    edit_settings(CARTESIAN, |settings| {
        settings.get_mut("filament_mixed_components").unwrap()[2] = json!(components);
        settings.get_mut("filament_mixed_sublayer_ratios").unwrap()[2] = json!(ratios);
    })
}

fn cartesian_gradient(components: &str, ratio: &str, enabled: bool) -> Vec<u8> {
    let input = cartesian_components(&["0", "0", "0", "1"], &["", "", "", components]);
    rewrite_project(&input, |member, bytes| match member {
        "Metadata/model_settings.config" => {
            let model = String::from_utf8(bytes).unwrap();
            assert!(model.contains(r#"key="extruder" value="3""#));
            model
                .replace(r#"key="extruder" value="3""#, r#"key="extruder" value="4""#)
                .into_bytes()
        }
        "Metadata/project_settings.config" => {
            let mut settings: Value = serde_json::from_slice(&bytes).unwrap();
            settings["filament_mixed_sublayer_ratios"][3] = json!(ratio);
            settings["filament_mixed_gradient"][3] = json!(if enabled { "1" } else { "0" });
            settings["filament_mixed_gradient_range"] = json!(["", "", "", ""]);
            settings["filament_mixed_gradient_curve"] = json!(["", "", "", ""]);
            serde_json::to_vec(&settings).unwrap()
        }
        _ => bytes,
    })
}

fn edit_settings(input: &[u8], edit: impl Fn(&mut Map<String, Value>)) -> Vec<u8> {
    rewrite_project(input, |member, bytes| {
        if member != "Metadata/project_settings.config" {
            return bytes;
        }
        let mut settings: Map<String, Value> = serde_json::from_slice(&bytes).unwrap();
        edit(&mut settings);
        serde_json::to_vec(&settings).unwrap()
    })
}
