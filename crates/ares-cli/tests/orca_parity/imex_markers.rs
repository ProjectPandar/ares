//! Preview IMEX marker plan parity against the pinned GCodeViewer oracle
//! (`tools/chain-probe/imex-markers.nix`).
use std::collections::BTreeMap;
use std::io::Write;
use std::process::{Command, Stdio};

use ares_core::arrangement::imex::BoundingBoxf;
use ares_core::arrangement::imex_zones::{
    ImexMarkerInput, compute_imex_zone_layout, resolve_imex_marker_plan,
};
use ares_core::{DynamicPrintConfig, OrcaInt};
use serde_json::{Value, json};

const IMEX_KEYS: &[&str] = &[
    "is_imex",
    "imex_firmware_managed_zones",
    "imex_gantry_count",
    "imex_tools_per_gantry",
    "imex_tool_layout",
    "imex_nozzle_clearance_x",
    "imex_nozzle_clearance_y",
    "imex_carriage_margin",
    "imex_viz_theme",
    "imex_mode_names",
    "imex_mode_active_tools",
    "imex_mode_gcodes",
];

fn quoted(value: &str) -> String {
    if value.is_empty() {
        return "\"\"".to_owned();
    }
    if value
        .chars()
        .any(|c| matches!(c, ' ' | '\t' | ';' | '\\' | '"' | '\r' | '\n'))
    {
        format!(
            "\"{}\"",
            value
                .replace('\\', "\\\\")
                .replace('"', "\\\"")
                .replace('\n', "\\n")
                .replace('\r', "\\r")
        )
    } else {
        value.to_owned()
    }
}

fn token(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Bool(flag) => if *flag { "1" } else { "0" }.to_owned(),
        Value::Number(number) => number.to_string(),
        Value::Array(items) => items
            .iter()
            .map(|item| quoted(item.as_str().expect("string profile array")))
            .collect::<Vec<_>>()
            .join(";"),
        other => panic!("unsupported profile value {other}"),
    }
}

fn profile_tokens(name: &str) -> BTreeMap<String, String> {
    let path = crate::runner::repo_root().join(format!(
        "OrcaSlicer/resources/profiles/Vivedino/machine/{name}.json"
    ));
    let profile: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    IMEX_KEYS
        .iter()
        .filter_map(|key| {
            profile
                .get(*key)
                .map(|value| ((*key).to_owned(), token(value)))
        })
        .collect()
}

struct Case {
    name: String,
    tokens: BTreeMap<String, String>,
    mode: String,
    bed: [[f64; 2]; 2],
}

fn case(name: &str, tokens: BTreeMap<String, String>, mode: &str, bed: [[f64; 2]; 2]) -> Case {
    Case {
        name: name.to_owned(),
        tokens,
        mode: mode.to_owned(),
        bed,
    }
}

fn patched(base: &BTreeMap<String, String>, key: &str, value: &str) -> BTreeMap<String, String> {
    let mut tokens = base.clone();
    tokens.insert(key.to_owned(), value.to_owned());
    tokens
}

fn marker_cases() -> Vec<Case> {
    let idex = profile_tokens("Xplorer IDEX 0.4 nozzle");
    let iqex = profile_tokens("Xplorer IQEX 0.4 nozzle");
    let idex_bed = [[10.0, 0.0], [410.0, 400.0]];
    let iqex_bed = [[10.0, 0.0], [410.0, 342.5]];
    let mut cases = vec![
        case("idex copy", idex.clone(), "copy", idex_bed),
        case("idex mirror", idex.clone(), "mirror", idex_bed),
    ];
    for mode in [
        "primary",
        "copy",
        "mirror",
        "iq-copy",
        "iq-mirror",
        "mc-copy",
        "mc-mirror",
    ] {
        cases.push(case(&format!("iqex {mode}"), iqex.clone(), mode, iqex_bed));
    }
    for layout in ["front-left", "front-right", "rear-left", "rear-right"] {
        let tokens = patched(&iqex, "imex_tool_layout", layout);
        for mode in ["iq-copy", "iq-mirror"] {
            cases.push(case(
                &format!("iqex {mode} {layout}"),
                tokens.clone(),
                mode,
                iqex_bed,
            ));
        }
    }
    let firmware = patched(&iqex, "imex_firmware_managed_zones", "1");
    cases.push(case("firmware-managed copy", firmware, "copy", iqex_bed));
    cases.push(case("primary", idex.clone(), "primary", idex_bed));
    cases.push(case("empty mode", idex.clone(), "", idex_bed));
    cases.push(case("unknown mode", idex.clone(), "unknown", idex_bed));
    let mut outside = idex.clone();
    outside.insert(
        "imex_mode_names".to_owned(),
        format!("{};outside", idex["imex_mode_names"]),
    );
    outside.insert(
        "imex_mode_active_tools".to_owned(),
        format!("{};0:P,9:C", idex["imex_mode_active_tools"]),
    );
    cases.push(case("outside grid tool", outside, "outside", idex_bed));
    let clearance = patched(&idex, "imex_nozzle_clearance_y", "60");
    cases.push(case(
        "non-rectangular clearance",
        clearance,
        "copy",
        idex_bed,
    ));
    let shifted = [[12.5, 7.25], [412.5, 407.25]];
    cases.push(case("shifted bed copy", idex.clone(), "copy", shifted));
    cases.push(case("shifted bed mirror", idex, "mirror", shifted));
    let shifted_iqex = [[10.5, 20.25], [410.5, 362.75]];
    cases.push(case("shifted iqex copy", iqex, "copy", shifted_iqex));
    cases
}

fn run_probe(bin: &std::path::Path, cases: &[Case]) -> Vec<Value> {
    let input: Vec<Value> = cases
        .iter()
        .map(|case| {
            json!({
                "config": case.tokens,
                "mode": case.mode,
                "bed": [case.bed[0], case.bed[1]],
            })
        })
        .collect();
    let mut child = Command::new(bin)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("run imex-markers probe");
    child
        .stdin
        .take()
        .unwrap()
        .write_all(serde_json::to_string(&input).unwrap().as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "imex-markers probe failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

fn near(actual: f64, expected: f64, label: &str) {
    assert!(
        (actual - expected).abs() <= 1e-6,
        "{label}: {actual} != {expected}"
    );
}

fn compare_plan(
    case: &Case,
    plan: &ares_core::arrangement::imex_zones::ImexMarkerPlan,
    expected: &Value,
) {
    let label = |field: &str| format!("{} {field}", case.name);
    assert_eq!(
        plan.pri_head,
        expected["pri_head"].as_i64().unwrap() as i32,
        "{}",
        label("pri_head")
    );
    for field in ["pri_box_offset_x", "pri_box_offset_y", "box_wx", "box_wy"] {
        let actual = match field {
            "pri_box_offset_x" => plan.pri_box_offset_x,
            "pri_box_offset_y" => plan.pri_box_offset_y,
            "box_wx" => plan.box_wx,
            _ => plan.box_wy,
        };
        near(actual, expected[field].as_f64().unwrap(), &label(field));
    }
    let carriages = expected["carriages"].as_array().unwrap();
    assert_eq!(
        plan.carriages.len(),
        carriages.len(),
        "{}",
        label("carriage count")
    );
    for (index, (actual, expected)) in plan.carriages.iter().zip(carriages).enumerate() {
        let label = |field: &str| format!("{} carriage {index} {field}", case.name);
        assert_eq!(
            actual.phys_head,
            expected["phys_head"].as_i64().unwrap() as i32,
            "{}",
            label("phys_head")
        );
        assert_eq!(
            actual.mirror_x,
            expected["mirror_x"].as_bool().unwrap(),
            "{}",
            label("mirror_x")
        );
        assert_eq!(
            actual.mirror_y,
            expected["mirror_y"].as_bool().unwrap(),
            "{}",
            label("mirror_y")
        );
        for field in ["x_term", "y_term", "box_offset_x", "box_offset_y"] {
            let value = match field {
                "x_term" => actual.x_term,
                "y_term" => actual.y_term,
                "box_offset_x" => actual.box_offset_x,
                _ => actual.box_offset_y,
            };
            near(value, expected[field].as_f64().unwrap(), &label(field));
        }
    }
}

#[test]
fn imex_marker_plan_matches_the_original_probe() {
    let Some(probe_bin) = crate::native_environment::binary("ARES_ORCA_IMEX_MARKERS_BIN") else {
        return;
    };
    let cases = marker_cases();
    let probe = run_probe(&probe_bin, &cases);
    assert_eq!(probe.len(), cases.len());
    let empty_map = BTreeMap::new();
    let pem: [OrcaInt; 0] = [];
    for (index, case) in cases.iter().enumerate() {
        let mut cfg = DynamicPrintConfig::full_print_config();
        for (key, value) in &case.tokens {
            cfg.set_deserialize_strict(key, value).unwrap();
        }
        let bed = BoundingBoxf {
            min: case.bed[0],
            max: case.bed[1],
        };
        let plan = resolve_imex_marker_plan(ImexMarkerInput {
            printer_cfg: &cfg,
            mode: &case.mode,
            bed_extents: bed,
            plate_map: &empty_map,
            pem: &pem,
        });
        compare_plan(case, &plan, &probe[index]["plan"]);

        let layout = compute_imex_zone_layout(&cfg, &case.mode, "", bed);
        let expected = probe[index]["head_zone_centers"].as_object().unwrap();
        assert_eq!(
            layout.head_zone_centers.len(),
            expected.len(),
            "{} centers",
            case.name
        );
        for (head, center) in &layout.head_zone_centers {
            let expected = expected[&head.to_string()].as_array().unwrap();
            near(
                center[0],
                expected[0].as_f64().unwrap(),
                &format!("{} center {head} x", case.name),
            );
            near(
                center[1],
                expected[1].as_f64().unwrap(),
                &format!("{} center {head} y", case.name),
            );
        }
    }
}
