//! `GCodeProcessor.cpp:4465-4482,7569-7571`: belt header tilt and prepare-stage Z.
use crate::runner::native_api_cli::{NativeCase, sha};
use ares_core::gcode_processor::{EMoveType, MoveVertex};
use serde_json::{Value, json};
use std::{fs, process::Command};

const UPSTREAM: &str = "40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19";
const INPUT: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/parity/belt-placement/along.3mf"
));

#[test]
fn belt_preview_keeps_prepare_stage_z_from_header_tilt() {
    let Some(runner) = crate::runner::OrcaRunner::from_env().unwrap() else {
        return;
    };
    let Some(probe) = crate::native_environment::binary("ARES_PREHEAT_MOVE_DURATIONS_BIN") else {
        return;
    };
    assert_eq!(
        sha(INPUT),
        "8f5591e9212864f0e85d66d1c7590fa8ab226c2641af27d3235429d743b4e3b6"
    );
    let case = NativeCase::slice(&runner, INPUT, "belt-preview-state-");
    let root = &case.root;
    let native_path = root.join("native.json");
    let config_path = root.join("native-applied-config.json");
    let command = [
        "--preheat-duration-oracle".to_owned(),
        root.join("native.gcode").to_str().unwrap().to_owned(),
        native_path.to_str().unwrap().to_owned(),
        config_path.to_str().unwrap().to_owned(),
    ];
    let output = Command::new(&probe).args(&command).output().unwrap();
    fs::write(root.join("probe.stdout"), &output.stdout).unwrap();
    fs::write(root.join("probe.stderr"), &output.stderr).unwrap();
    fs::write(
        root.join("probe-command.json"),
        serde_json::to_vec_pretty(&json!({
            "binary": probe, "binary_sha256": sha(&fs::read(&probe).unwrap()),
            "args": command, "exit": output.status.code(), "upstream": UPSTREAM,
            "input_sha256": sha(INPUT),
            "gcode_sha256": sha(case.native.as_bytes()),
        }))
        .unwrap(),
    )
    .unwrap();
    assert!(output.status.success(), "Native probe at {root:?}");
    assert_eq!(
        fs::read(root.join("native.gcode")).unwrap(),
        case.native.as_bytes(),
        "Native read-only processing at {root:?}"
    );
    let native: Value = serde_json::from_slice(&fs::read(native_path).unwrap()).unwrap();
    assert_eq!(native["upstream"], UPSTREAM);
    assert!(
        case.native
            .lines()
            .any(|line| line == "; belt_slice_rotation_angle = 45.0"),
        "Native belt header at {root:?}"
    );
    assert!(
        case.native
            .lines()
            .any(|line| line == "; belt_slice_rotation_angle = 45"),
        "Native config block repeat at {root:?}"
    );
    let config = fs::read(config_path).unwrap();
    let settings: ares_core::ProjectSettings = serde_json::from_slice(&config).unwrap();
    let first_layer_height = settings.process.print.initial_layer_print_height.0 as f32;
    let expected_moves = native["moves"].as_array().unwrap();
    assert!(
        expected_moves.iter().any(|v| {
            v["role"] == ares_core::ExtrusionRole::Custom as u8
                && v["type"] == EMoveType::Travel as u8
                && v["layer_id"] == 0
                && f32::from_bits(v["position_bits"][2].as_u64().unwrap() as u32)
                    != first_layer_height
        }),
        "Native tilted-belt prepare-stage Z at {root:?}"
    );
    let processed =
        ares_core::gcode_processor::process_gcode(&case.native, &settings, false, false);
    let moves = processed
        .result
        .moves
        .iter()
        .enumerate()
        .map(|(i, v)| move_row(i, v))
        .collect::<Vec<_>>();
    let converted = ares_vgcode::convert::from_processor_result(&processed.result);
    let vertices = converted
        .vertices
        .iter()
        .enumerate()
        .map(|(i, v)| {
            json!({
                "index": i, "gcode_id": v.gcode_id, "type": v.move_type as u8,
                "role": v.role as u8, "extruder_id": v.extruder_id, "layer_id": v.layer_id,
                "position_bits": v.position.map(f32::to_bits),
                "normal_time_bits": v.times[0].to_bits(), "stealth_time_bits": v.times[1].to_bits(),
            })
        })
        .collect::<Vec<_>>();
    fs::write(root.join("processed.gcode"), &processed.gcode).unwrap();
    fs::write(
        root.join("actual.json"),
        serde_json::to_vec_pretty(&json!({
            "moves": moves, "vertices": vertices,
            "print_statistics": processed.result.print_statistics,
        }))
        .unwrap(),
    )
    .unwrap();
    assert_eq!(
        identities(expected_moves),
        identities(&moves),
        "belt preview move identities at {root:?}"
    );
    let expected_vertices = native["vertices"].as_array().unwrap();
    assert_eq!(
        identities(expected_vertices),
        identities(&vertices),
        "belt preview vertex identities at {root:?}"
    );
    let duration_bits = |rows: &[Value]| {
        rows.iter()
            .map(|row| row["normal_time_bits"].as_u64().unwrap())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        duration_bits(expected_moves),
        duration_bits(&moves),
        "belt preview move durations at {root:?}"
    );
    assert_eq!(
        duration_bits(expected_vertices),
        duration_bits(&vertices),
        "belt preview vertex durations at {root:?}"
    );
    assert!(
        converted.vertices.iter().all(|v| v.times[1].to_bits() == 0),
        "Stealth stays unset at {root:?}"
    );
}

fn move_row(index: usize, v: &MoveVertex) -> Value {
    json!({
        "index": index, "gcode_id": v.gcode_id, "type": v.move_type as u8,
        "role": v.extrusion_role as u8, "extruder_id": v.extruder_id, "layer_id": v.layer_id,
        "internal_only": v.internal_only, "position_bits": v.position.map(f32::to_bits),
        "normal_time_bits": v.time.to_bits(),
    })
}

fn identities(rows: &[Value]) -> Vec<Value> {
    rows.iter()
        .map(|row| {
            let mut row = row.clone();
            let fields = row.as_object_mut().unwrap();
            fields.remove("normal_time_bits");
            fields.remove("stealth_time_bits");
            row
        })
        .collect()
}
