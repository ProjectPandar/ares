use super::*;
use crate::runner::{CaseInputs, native_api_cli::NativeCase};
use ares_core::GenerationMetadata;
use serde_json::json;
use std::collections::BTreeSet;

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
