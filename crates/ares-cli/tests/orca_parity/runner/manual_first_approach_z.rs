use ares_core::GenerationMetadata;
use serde_json::{Value, json};

use crate::{
    OrcaRunner,
    runner::{native_api_cli::NativeCase, profile_entry::plater_archive::rewrite_archive},
};

const PROJECT: &[u8] =
    include_bytes!("../../../../../tests/parity/m1020-filament-change/towerless-change.3mf");
const SETTINGS: &str = "Metadata/project_settings.config";
const FIRST_CHANGE: &str = "; change layer=0 count=1 from=0 to=1";

fn project(manual: bool) -> Vec<u8> {
    rewrite_archive(PROJECT, |name, source| {
        if name != SETTINGS {
            return None;
        }
        let mut settings: Value = serde_json::from_str(source).unwrap();
        settings["manual_filament_change"] = json!(if manual { "1" } else { "0" });
        let change = settings["change_filament_gcode"].as_str().unwrap();
        settings["change_filament_gcode"] = json!(format!(
            "{change}\n; change layer=[layer_num] count=[toolchange_count] from=[previous_extruder] to=[next_extruder]\n"
        ));
        Some(settings.to_string())
    })
}

fn check(label: &str, manual: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let case = NativeCase::slice_live(&runner, &project(manual), label);
    assert_eq!(
        case.native.lines().any(|line| line == FIRST_CHANGE),
        !manual
    );
    case.compare(GenerationMetadata::default());
}

#[test]
fn manual_first_approach_restates_nominal_z() {
    check("manual-first-approach-z-", true);
}

#[test]
fn ordinary_first_approach_keeps_nominal_z_parity() {
    check("ordinary-first-approach-z-", false);
}
