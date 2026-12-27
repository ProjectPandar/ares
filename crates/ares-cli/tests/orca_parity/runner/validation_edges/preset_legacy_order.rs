use std::{ffi::OsString, fs};

use serde_json::{Map, Value, json};

use crate::runner::{OrcaRunner, repo_root};

use super::{STL_DIR, run_both, work_root};

struct LegacyCase {
    label: &'static str,
    kind: &'static str,
    old: &'static str,
    current: &'static str,
    edits: Value,
}

fn cases() -> Vec<LegacyCase> {
    vec![
        LegacyCase {
            label: "numeric-old-bad-array",
            kind: "machine",
            old: "extruder_clearance_max_radius",
            current: "extruder_clearance_radius",
            edits: json!({"extruder_clearance_max_radius": ["zig-zag"]}),
        },
        LegacyCase {
            label: "numeric-current-bad-string",
            kind: "machine",
            old: "extruder_clearance_max_radius",
            current: "extruder_clearance_radius",
            edits: json!({"extruder_clearance_radius": "zig-zag"}),
        },
        LegacyCase {
            label: "numeric-both-bad",
            kind: "machine",
            old: "extruder_clearance_max_radius",
            current: "extruder_clearance_radius",
            edits: json!({
                "extruder_clearance_max_radius": "zig-zag",
                "extruder_clearance_radius": ["zig-zag"]
            }),
        },
        LegacyCase {
            label: "filament-id-old-bad-array",
            kind: "process",
            old: "bottom_solid_infill_filament",
            current: "bottom_surface_filament_id",
            edits: json!({"bottom_solid_infill_filament": ["zig-zag"]}),
        },
        LegacyCase {
            label: "filament-id-current-bad-string",
            kind: "process",
            old: "bottom_solid_infill_filament",
            current: "bottom_surface_filament_id",
            edits: json!({"bottom_surface_filament_id": "zig-zag"}),
        },
        LegacyCase {
            label: "filament-id-both-bad",
            kind: "process",
            old: "bottom_solid_infill_filament",
            current: "bottom_surface_filament_id",
            edits: json!({
                "bottom_solid_infill_filament": ["zig-zag"],
                "bottom_surface_filament_id": "zig-zag"
            }),
        },
        LegacyCase {
            label: "bool-old-bad-string",
            kind: "process",
            old: "enable_wipe_tower",
            current: "enable_prime_tower",
            edits: json!({"enable_wipe_tower": "zig-zag"}),
        },
        LegacyCase {
            label: "bool-current-bad-array",
            kind: "process",
            old: "enable_wipe_tower",
            current: "enable_prime_tower",
            edits: json!({"enable_prime_tower": ["zig-zag"]}),
        },
        LegacyCase {
            label: "bool-both-bad",
            kind: "process",
            old: "enable_wipe_tower",
            current: "enable_prime_tower",
            edits: json!({"enable_wipe_tower": ["zig-zag"], "enable_prime_tower": "zig-zag"}),
        },
        LegacyCase {
            label: "enum-old-bad-array",
            kind: "process",
            old: "timelapse_no_toolhead",
            current: "timelapse_type",
            edits: json!({"timelapse_no_toolhead": ["zig-zag"]}),
        },
        LegacyCase {
            label: "enum-current-bad-string",
            kind: "process",
            old: "timelapse_no_toolhead",
            current: "timelapse_type",
            edits: json!({"timelapse_type": "zig-zag"}),
        },
        LegacyCase {
            label: "enum-both-bad",
            kind: "process",
            old: "timelapse_no_toolhead",
            current: "timelapse_type",
            edits: json!({"timelapse_no_toolhead": ["zig-zag"], "timelapse_type": "zig-zag"}),
        },
    ]
}

fn run_case(runner: &OrcaRunner, case: &LegacyCase) {
    assert!(matches!(case.edits, Value::Object(_)), "{}", case.old);
    assert_ne!(case.old, case.current);
    let root = work_root(&format!("legacy-order-{}-", case.label));
    let stl_dir = repo_root().join(STL_DIR);
    let argv: Vec<OsString> = vec![
        "--load-settings".into(),
        "machine.json;process.json".into(),
        "--load-filaments".into(),
        "filament.json".into(),
        "--export-settings".into(),
        "out/settings.json".into(),
        "--outputdir".into(),
        "out".into(),
        stl_dir.join("cube10.stl").into_os_string(),
    ];
    let edits = case.edits.clone();
    let kind = case.kind;
    let (native, ares) = run_both(runner, &root, &argv, "out/result.json", |cwd| {
        fs::create_dir_all(cwd.join("out")).unwrap();
        let empty = json!({});
        for (name, file, preset_edits) in [
            (
                "machine.json",
                "machine.json",
                if kind == "machine" { &edits } else { &empty },
            ),
            (
                "process.json",
                "process.json",
                if kind == "process" { &edits } else { &empty },
            ),
            ("filament.json", "filament_1.json", &empty),
        ] {
            let mut map: Map<String, Value> =
                serde_json::from_slice(&fs::read(stl_dir.join(file)).unwrap()).unwrap();
            for (key, value) in preset_edits.as_object().unwrap() {
                map.insert(key.clone(), value.clone());
            }
            fs::write(
                cwd.join(name),
                serde_json::to_vec_pretty(&Value::Object(map)).unwrap(),
            )
            .unwrap();
        }
    });
    assert_eq!(
        ares.code, native.code,
        "{}: exit mismatch\nnative stderr:\n{}\nares stderr:\n{}",
        case.label, native.stderr, ares.stderr
    );
    assert_eq!(
        ares.stderr, native.stderr,
        "{}: stderr mismatch\nnative:\n{}\nares:\n{}",
        case.label, native.stderr, ares.stderr
    );
    assert_eq!(
        ares.result_json, native.result_json,
        "{}: result.json mismatch\nnative stderr:\n{}\nares stderr:\n{}",
        case.label, native.stderr, ares.stderr
    );
}

#[test]
fn legacy_and_current_keys_check_each_value_in_key_order() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for case in cases() {
        run_case(&runner, &case);
    }
}
