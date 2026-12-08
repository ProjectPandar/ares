use ares_core::GenerationMetadata;
use serde_json::{Value, json};

use crate::{
    OrcaRunner,
    runner::{native_api_cli::NativeCase, profile_entry::plater_archive::rewrite_archive},
};

const STOCK: &[u8] =
    include_bytes!("../../../../../tests/parity/adaptive-cubic-bodies/x1c-stock.3mf");
const PWM: &str = "{during_print_exhaust_fan_speed_num[current_extruder]}";

fn filtration_on(percent: &str, literal: bool) -> Vec<u8> {
    rewrite_archive(STOCK, |name, source| {
        if name != "Metadata/project_settings.config" {
            return None;
        }
        let mut settings: Value = serde_json::from_str(source).unwrap();
        settings["activate_air_filtration"] = json!(["1"]);
        settings["activate_air_filtration_during_print"] = json!(["0"]);
        settings["during_print_exhaust_fan_speed"] = json!([percent]);
        let template = settings["filament_start_gcode"][0].as_str().unwrap();
        assert_eq!(template.matches(PWM).count(), 1);
        if literal {
            settings["filament_start_gcode"][0] = json!(template.replace(PWM, "94"));
        }
        Some(settings.to_string())
    })
}

fn compare(project: &[u8], label: &str, after_marker: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let case = NativeCase::slice_live(&runner, project, label);
    let (_, after) = case.native.split_once("\nM142 P1 R35 S40\n").unwrap();
    assert_eq!(
        after.lines().find(|line| !line.is_empty()),
        Some(after_marker)
    );
    case.compare(GenerationMetadata::default());
}

#[test]
fn stock_macro_expands_zero_pwm() {
    compare(
        &filtration_on("0", false),
        "stock-exhaust-0-",
        "M106 P3 S0 ",
    );
}

#[test]
fn stock_macro_expands_37_percent_pwm() {
    compare(
        &filtration_on("37", false),
        "stock-exhaust-37-",
        "M106 P3 S94 ",
    );
}

#[test]
fn stock_macro_expands_70_percent_pwm() {
    compare(
        &filtration_on("70", false),
        "stock-exhaust-70-",
        "M106 P3 S178 ",
    );
}

#[test]
fn literal_pwm_keeps_stock_output_parity() {
    compare(
        &filtration_on("37", true),
        "stock-exhaust-literal-",
        "M106 P3 S94 ",
    );
}

#[test]
fn filtration_off_skips_the_stock_pwm_lookup() {
    compare(STOCK, "stock-exhaust-off-", ";VT0");
}
