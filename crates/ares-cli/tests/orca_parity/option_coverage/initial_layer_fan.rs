use super::*;
use crate::runner::{CaseInputs, native_api_cli::NativeCase};
use ares_core::GenerationMetadata;
use serde_json::json;
use std::collections::BTreeSet;
use std::fs;

#[test]
fn first_layer_part_fan_matches_native_and_resumes_layer_cooling() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let profiles = VendorProfiles::load(&profiles_root(), "Creality").unwrap();
    let selection =
        parity::select_printer(&profiles, "Creality", "Creality Ender-3 0.4 nozzle").unwrap();
    let machine = profiles.machine(&selection.printer).unwrap();
    let mut process = profiles.process(&selection.process).unwrap();
    parity::normalize_process_defaults(&machine, &mut process);
    let mut filaments = selection
        .filaments
        .iter()
        .map(|name| profiles.filament(name).unwrap())
        .collect::<Vec<_>>();
    parity::normalize_filament_defaults(&mut filaments);

    let metadata = GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0);
    for (label, initial, closed, ramp, pwm) in [
        ("immediate-fan", "-1", "0", "0", [204, 204, 204, 204]),
        ("one-closed-layer", "-1", "1", "0", [0, 204, 204, 204]),
        ("two-closed-layers", "-1", "2", "0", [0, 0, 204, 204]),
        (
            "forty-percent-first-layer",
            "40",
            "0",
            "0",
            [102, 204, 204, 204],
        ),
        ("anchored-ramp", "40", "0", "4", [102, 135, 171, 204]),
        ("default-ramp", "-1", "0", "4", [51, 102, 153, 204]),
        ("explicit-off", "0", "0", "0", [0, 204, 204, 204]),
        ("closed-first-layer", "40", "1", "0", [0, 204, 204, 204]),
    ] {
        let settings = [
            ("initial_layer_fan_speed", initial),
            ("close_fan_the_first_x_layers", closed),
            ("full_fan_speed_layer", ramp),
            ("fan_min_speed", "80"),
            ("fan_max_speed", "80"),
            ("reduce_fan_stop_start_freq", "1"),
        ];
        for filament in &mut filaments {
            for (key, value) in settings {
                filament.insert(key.into(), json!([value]));
            }
        }
        let exported = runner
            .export_case(
                &CaseInputs {
                    label: &format!("initial-layer-fan/{label}"),
                    machine: &machine,
                    process: &process,
                    filaments: &filaments,
                },
                &parity::smoke_overrides(),
                &runner::repo_root().join("tests/parity/cube10.stl"),
            )
            .unwrap();
        for (key, value) in settings {
            runner::application::verify_value(&exported.project, key, &json!([value])).unwrap();
        }
        let sliced =
            NativeCase::slice_live(&runner, &exported.project, &format!("part-fan-{label}-"));
        let observed = first_four_part_fan_speeds(&sliced.native);
        assert_eq!(
            observed,
            pwm.map(|speed| BTreeSet::from([speed])),
            "{label}: part fan during Native extrusion"
        );
        sliced.compare(metadata);
    }
}

const X1C_STOCK: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/parity/adaptive-cubic-bodies/x1c-stock.3mf"
));
const X1C_STOCK_SHA256: &str = "8c7a15c59f621035d65d6b513df0248c7ea669f5bb5aa524a7ddda7a4df15fe2";

#[test]
fn fan_max_speed_zero_layer_time_interpolation_matches_native() {
    compare_fan_max_speed("zero", "0");
}

#[test]
fn fan_max_speed_empty_layer_time_interpolation_matches_native() {
    compare_fan_max_speed("empty", "");
}

#[test]
fn fan_max_speed_two_values_zero_layer_time_interpolation_matches_native() {
    compare_fan_max_speed("zero-first-of-two", "0,100");
}

#[test]
fn fan_max_speed_three_values_zero_layer_time_interpolation_matches_native() {
    compare_fan_max_speed("zero-first-of-three", "0,100,3");
}

fn compare_fan_max_speed(label: &str, value: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    assert_eq!(
        crate::runner::native_api_cli::sha(X1C_STOCK),
        X1C_STOCK_SHA256
    );
    let options = ["--fan-max-speed", value];
    let case = NativeCase::slice_live_with_args(
        &runner,
        X1C_STOCK,
        &format!("fan-max-speed-{label}-"),
        &options,
    );
    let output_dir = case.root.join("ares-out");
    fs::create_dir(&output_dir).unwrap();
    let cli = std::process::Command::new(env!("CARGO_BIN_EXE_ares"))
        .arg("--slice")
        .arg("1")
        .arg("--outputdir")
        .arg(&output_dir)
        .args(options)
        .arg(case.root.join("input.3mf"))
        .output()
        .unwrap();
    fs::write(case.root.join("ares.cli.stdout"), &cli.stdout).unwrap();
    fs::write(case.root.join("ares.cli.stderr"), &cli.stderr).unwrap();
    assert!(cli.status.success(), "Ares {label}: {cli:?}");
    let ares = fs::read(output_dir.join("plate_1.gcode")).unwrap();
    crate::golden::compare_ordered_bytes_generator_only(case.native.as_bytes(), &ares)
        .unwrap_or_else(|error| panic!("{label}: {error}; {:?}", case.root));
}

fn first_four_part_fan_speeds(gcode: &str) -> [BTreeSet<u8>; 4] {
    let mut speeds = std::array::from_fn(|_| BTreeSet::new());
    let mut layer = None;
    let mut fan = 0;
    let mut relative_e = false;
    for line in gcode.lines() {
        if line == ";LAYER_CHANGE" {
            let index = layer.map_or(0, |index| index + 1);
            if index == speeds.len() {
                break;
            }
            layer = Some(index);
        }
        let mut words = line.split(';').next().unwrap().split_ascii_whitespace();
        match words.next() {
            Some("M83") => relative_e = true,
            Some("M82") => relative_e = false,
            Some("M107") if !words.any(|word| word.starts_with('P')) => fan = 0,
            Some("M106") if !words.clone().any(|word| word.starts_with('P')) => {
                fan = words
                    .find_map(|word| word.strip_prefix('S'))
                    .unwrap()
                    .parse()
                    .unwrap();
            }
            Some("G1")
                if relative_e
                    && words.clone().any(|word| word.starts_with(['X', 'Y']))
                    && words.any(|word| {
                        word.strip_prefix('E')
                            .is_some_and(|value| value.parse::<f64>().unwrap() > 0.0)
                    }) =>
            {
                if let Some(index) = layer {
                    speeds[index].insert(fan);
                }
            }
            _ => {}
        }
    }
    speeds
}
