use ares_core::GenerationMetadata;
use serde_json::{Value, json};

use crate::{
    OrcaRunner,
    runner::{native_api_cli::NativeCase, profile_entry::plater_archive::rewrite_archive},
};

#[path = "type2_thermal_wait/imex_contact_wait.rs"]
mod imex_contact_wait;
#[path = "type2_thermal_wait/imex_preheat.rs"]
mod imex_preheat;

const PROJECT: &[u8] =
    include_bytes!("../../../../../tests/parity/type2-tower-entry-z/j1-two-tools.3mf");
const KLIPPER_PROJECT: &[u8] =
    include_bytes!("../../../../../tests/parity/type2-tower-entry-z/mytoolchanger-two-tools.3mf");
const HEAT: &str = "M104 S220 T1 ; set nozzle temperature";
const WAIT: &str = "M109 S220 ;_WAIT_FOR_TEMP_ON_WIPE_TOWER";

fn slice(runner: &OrcaRunner, wait: bool) -> NativeCase {
    let project = rewrite_archive(PROJECT, |name, text| {
        if name != "Metadata/project_settings.config" {
            return None;
        }
        let mut config: Value = serde_json::from_str(text).unwrap();
        config["wait_for_temp_on_wipe_tower"] = json!(if wait { "1" } else { "0" });
        Some(config.to_string())
    });
    let label = if wait {
        "type2-tower-thermal-wait-"
    } else {
        "type2-toolchange-thermal-wait-"
    };
    NativeCase::slice(runner, &project, label)
}

fn slice_klipper(wait: bool) -> Option<NativeCase> {
    let runner = OrcaRunner::from_env().unwrap()?;
    if wait {
        return Some(NativeCase::slice_live(
            &runner,
            KLIPPER_PROJECT,
            "type2-klipper-tower-sync-",
        ));
    }
    let project = rewrite_archive(KLIPPER_PROJECT, |name, text| {
        if name != "Metadata/project_settings.config" {
            return None;
        }
        let mut config: Value = serde_json::from_str(text).unwrap();
        config["wait_for_temp_on_wipe_tower"] = json!("0");
        Some(config.to_string())
    });
    Some(NativeCase::slice_live(
        &runner,
        &project,
        "type2-klipper-tower-wait-disabled-",
    ))
}

#[test]
fn type2_klipper_drains_motion_at_the_parked_temperature_wait() {
    let Some(case) = slice_klipper(true) else {
        return;
    };
    let change = first_change(&case.native);
    assert_eq!(case.native.matches(WAIT).count(), 1);
    assert!(change.contains(&format!("\nM400\n{WAIT}\n")));
    case.compare(GenerationMetadata::default());
}

#[test]
fn type2_klipper_uses_the_toolchange_wait_when_tower_wait_is_disabled() {
    let Some(case) = slice_klipper(false) else {
        return;
    };
    assert!(!case.native.contains(";_WAIT_FOR_TEMP_ON_WIPE_TOWER"));
    assert!(first_change(&case.native).contains("\nM109 S220 T1 "));
    case.compare(GenerationMetadata::default());
}

fn first_change(gcode: &str) -> &str {
    let (_, change) = gcode.split_once("\n; toolchange #1\n").unwrap();
    change.split_once("\n; CP TOOLCHANGE WIPE\n").unwrap().0
}

fn xy_travel(line: &str) -> Option<(&str, &str)> {
    let mut words = line.split(';').next().unwrap().split_whitespace();
    if words.next()? != "G1" {
        return None;
    }
    Some((
        words.next()?.strip_prefix('X')?,
        words.next()?.strip_prefix('Y')?,
    ))
}

#[test]
fn type2_toolchange_restores_temperature_with_tower_wait_disabled() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let case = slice(&runner, false);
    let change = first_change(&case.native);
    assert!(!change.lines().any(|line| line == HEAT));
    assert!(!change.contains(";_WAIT_FOR_TEMP_ON_WIPE_TOWER"));
    let (_, after_selection) = change.split_once("\nT1\n").unwrap();
    assert!(after_selection.lines().any(|line| {
        line == "M109 S220 T1 ; set nozzle temperature and wait for it to be reached"
    }));
    case.compare(GenerationMetadata::default());
}

#[test]
fn type2_toolchange_heats_then_parks_and_waits_before_return_and_deretraction() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let case = slice(&runner, true);
    let change = first_change(&case.native);
    let (before_tool, after_tool) = change.split_once("\nT1\n").unwrap();
    assert!(before_tool.lines().any(|line| line == HEAT));
    let (before_wait, after_wait) = after_tool.split_once(WAIT).unwrap();
    let park = before_wait
        .lines()
        .filter_map(xy_travel)
        .next_back()
        .unwrap();
    let (before_deretraction, _) = after_wait.split_once("\nG1 E.8 F1500\n").unwrap();
    let entry = before_deretraction.lines().find_map(xy_travel).unwrap();
    assert_ne!(park, entry, "the wait occurs beside the tower entry");
    assert!(!before_wait.contains("\nG1 E.8 F1500\n"));
    case.compare(GenerationMetadata::default());
}
