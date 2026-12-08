use ares_core::GenerationMetadata;
use serde_json::{Value, json};

use crate::{
    OrcaRunner,
    runner::{native_api_cli::NativeCase, profile_entry::plater_archive::rewrite_archive},
};

const STOCK: &[u8] = include_bytes!("../../../../../tests/parity/replay/ender3-classic.3mf");

fn compare(label: &str, command: &str, expected_native_time: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let project = rewrite_archive(STOCK, |name, source| {
        if name != "Metadata/project_settings.config" {
            return None;
        }
        let mut settings: Value = serde_json::from_str(source).unwrap();
        let machine_start_gcode = settings["machine_start_gcode"].as_str().unwrap();
        settings["machine_start_gcode"] = json!(format!(
            "{machine_start_gcode}\nG1 X20 Y20 F600\nG92 X5 Y5\nG1 X30 Y30 F600\n{command}\nG1 X40 Y40 F120 ; W6 origin witness\n"
        ));
        Some(settings.to_string())
    });
    let case = NativeCase::slice_live(&runner, &project, label);
    assert!(case.native.contains(&format!("\n{command}\n")));
    assert!(case.native.contains(&format!(
        "; estimated printing time (normal mode) = {expected_native_time}"
    )));
    case.compare(GenerationMetadata::default());
}

#[test]
fn auxiliary_axis_a_preserves_origins() {
    compare("g92-auxiliary-a-", "G92 A0 B0", "9m 6s");
}

#[test]
fn arbitrary_unknown_uppercase_axis_preserves_origins() {
    compare("g92-auxiliary-u-", "G92 U-1.25e-2", "9m 6s");
}

#[test]
fn non_position_and_invalid_words_still_reset_origins() {
    compare(
        "g92-non-position-and-invalid-",
        "G92 F0 I0 J0 P0 a0 A+1 A0B0",
        "9m 27s",
    );
}

#[test]
fn bare_g92_remains_the_reset_control() {
    compare("g92-bare-", "G92", "9m 27s");
}

#[test]
fn zero_delay_sync_remains_the_origin_preserving_control() {
    compare("g92-sync-", "M400 P0", "9m 6s");
}
