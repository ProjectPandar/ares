use ares_core::GenerationMetadata;
use serde_json::{Value, json};

use crate::{
    OrcaRunner,
    runner::{native_api_cli::NativeCase, profile_entry::plater_archive::rewrite_archive},
};

const STOCK: &[u8] = include_bytes!("../../../../../tests/parity/bbl-type1-tower/enabled.3mf");

fn compare(label: &str, master: [&str; 3], during: &[&str], expected_pwm: Option<u8>) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let project = rewrite_archive(STOCK, |name, source| {
        if name != "Metadata/project_settings.config" {
            return None;
        }
        let mut settings: Value = serde_json::from_str(source).unwrap();
        settings["activate_air_filtration"] = json!(master);
        settings["activate_air_filtration_during_print"] = json!(during);
        if expected_pwm.is_some() {
            settings["during_print_exhaust_fan_speed"] = json!(["37", "70", "70"]);
        }
        Some(settings.to_string())
    });
    let case = NativeCase::slice_live(&runner, &project, label);
    let (_, startup) = case
        .native
        .split_once("\n; filament start gcode\n")
        .unwrap();
    let (macro_output, after_selection) = startup.split_once("\n;VT0\n").unwrap();
    let (before_preamble, _) = after_selection.split_once("G90\nG21\n").unwrap();
    let generated = before_preamble
        .lines()
        .find(|line| line.starts_with("M106 P3 "));
    let expected = expected_pwm.map(|pwm| format!("M106 P3 S{pwm}"));
    assert_eq!(generated, expected.as_deref());
    assert_eq!(
        macro_output.lines().any(|line| line == "M106 P3 S94 "),
        expected_pwm.is_some()
    );
    case.compare(GenerationMetadata::default());
}

#[test]
fn active_37() {
    compare(
        "exhaust-placement-active-37-",
        ["1", "0", "0"],
        &["1"],
        Some(94),
    );
}

#[test]
fn active_max() {
    compare(
        "exhaust-placement-active-max-",
        ["1", "1", "0"],
        &["1"],
        Some(178),
    );
}

#[test]
fn master_off_high() {
    compare(
        "exhaust-placement-master-off-high-",
        ["1", "0", "0"],
        &["1", "0", "0"],
        Some(94),
    );
}

#[test]
fn off() {
    compare("exhaust-placement-off-", ["0", "0", "0"], &["1"], None);
}
