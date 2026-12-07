use serde_json::json;

use super::{NativeCase, OrcaRunner, shared_heater_last_use};

const SHARED: [&str; 4] = ["0", "1", "0", "3"];
const DISTINCT: [&str; 4] = ["0", "1", "2", "3"];
const IDLE: [&str; 4] = ["150", "160", "170", "180"];

fn assert_standby_commands(gcode: &str, map: [&str; 4], ooze: bool) {
    let mut selected = None;
    let mut cooldown = None;
    let mut changes = 0;
    let mut same_heater_changes = 0;
    for line in gcode.lines() {
        if line.ends_with(" ;cooldown") {
            assert!(cooldown.replace(line).is_none());
        }
        let Some(incoming) = line
            .strip_prefix('T')
            .and_then(|tool| tool.parse::<usize>().ok())
        else {
            continue;
        };
        let standby = cooldown.take();
        if let Some(outgoing) = selected.replace(incoming).filter(|&tool| tool != incoming) {
            let same_heater = map[outgoing] == map[incoming];
            assert_eq!(
                standby.is_some(),
                ooze && !same_heater,
                "T{outgoing} -> T{incoming}"
            );
            if let Some(command) = standby {
                assert_eq!(
                    command
                        .split_whitespace()
                        .nth(2)
                        .and_then(|word| word.strip_prefix('T')),
                    Some(map[outgoing])
                );
            }
            changes += 1;
            same_heater_changes += usize::from(same_heater);
        } else {
            assert!(standby.is_none());
        }
    }
    assert!(cooldown.is_none());
    assert_eq!(changes, 15);
    assert_eq!(same_heater_changes, if map == SHARED { 4 } else { 0 });
}

fn assert_standby_parity(map: [&str; 4], ooze: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let enabled = if ooze { "1" } else { "0" };
    let input = shared_heater_last_use::project(map, enabled, |settings| {
        settings["idle_temperature"] = json!(IDLE);
        settings["preheat_time"] = json!("0");
        let process = &mut settings["different_settings_to_system"][0];
        *process = json!(format!("{};preheat_time", process.as_str().unwrap()));
    });
    let case = NativeCase::slice_live(
        &runner,
        &input,
        &format!("iqex-standby-{}-{enabled}-", map.join("")),
    );
    shared_heater_last_use::assert_effective_settings(&case.native, map, enabled, &IDLE.join(","));
    assert!(case.native.lines().any(|line| line == "; preheat_time = 0"));
    assert!(!case.native.lines().any(|line| line == "; removed M104"));
    assert_standby_commands(&case.native, map, ooze);
    case.compare(ares_core::GenerationMetadata::default());
}

#[test]
fn imex_skips_standby_when_the_incoming_filament_uses_the_same_heater() {
    assert_standby_parity(SHARED, true);
}

#[test]
fn imex_sets_standby_when_the_incoming_filament_uses_a_distinct_heater() {
    assert_standby_parity(DISTINCT, true);
}

#[test]
fn imex_skips_standby_when_ooze_prevention_is_off() {
    assert_standby_parity(SHARED, false);
}
