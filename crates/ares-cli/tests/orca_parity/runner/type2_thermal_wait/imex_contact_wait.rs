use serde_json::{Value, json};

use super::{GenerationMetadata, NativeCase, OrcaRunner, rewrite_archive};

const PROJECT: &[u8] = include_bytes!(
    "../../../../../../tests/parity/imex-plate-routing/idex-primary-two-colours-standard.3mf"
);
const START_WAIT: &str = "  M109 S[first_layer_temperature[next_extruder]] T[next_extruder]\n";
const LATER_PREHEAT: &str = "  M104 S[temperature[next_extruder]] T[next_extruder]\n";

fn project(map: [&str; 2], interface: &str) -> Vec<u8> {
    rewrite_archive(PROJECT, |name, text| {
        if name != "Metadata/project_settings.config" {
            return None;
        }
        let mut settings: Value = serde_json::from_str(text).unwrap();
        let template = settings["change_filament_gcode"].as_str().unwrap();
        assert_eq!(template.matches(START_WAIT).count(), 1);
        assert_eq!(template.matches(LATER_PREHEAT).count(), 1);
        settings["change_filament_gcode"] =
            json!(template.replace(START_WAIT, "").replace(LATER_PREHEAT, ""));
        settings["enable_prime_tower"] = json!("1");
        settings["wipe_tower_x"] = json!(["60"]);
        settings["wipe_tower_y"] = json!(["150"]);
        settings["ooze_prevention"] = json!("1");
        settings["standby_temperature_delta"] = json!("-5");
        settings["enable_tower_interface_features"] = json!(interface);
        settings["enable_tower_interface_cooldown_during_tower"] = json!("0");
        settings["filament_tower_interface_print_temp"] = json!(["225", "230"]);
        settings["physical_extruder_map"] = json!(map);
        settings["wait_for_temp_on_wipe_tower"] = json!("0");
        settings["different_settings_to_system"] = json!([
            concat!(
                "enable_prime_tower;wipe_tower_x;wipe_tower_y;ooze_prevention;",
                "standby_temperature_delta;enable_tower_interface_features;",
                "enable_tower_interface_cooldown_during_tower"
            ),
            "filament_tower_interface_print_temp",
            "filament_tower_interface_print_temp",
            "physical_extruder_map;wait_for_temp_on_wipe_tower;change_filament_gcode"
        ]);
        Some(settings.to_string())
    })
}

fn assert_contact_waits(map: [&str; 2], contact: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let interface = if contact { "1" } else { "0" };
    let case = NativeCase::slice_live(
        &runner,
        &project(map, interface),
        &format!("idex-contact-wait-{}-{interface}-", map[0]),
    );
    for (key, value) in [
        ("enable_prime_tower", "1"),
        ("wipe_tower_type", "type2"),
        ("ooze_prevention", "1"),
        ("standby_temperature_delta", "-5"),
        ("enable_tower_interface_features", interface),
        ("enable_tower_interface_cooldown_during_tower", "0"),
        ("filament_tower_interface_print_temp", "225,230"),
        ("physical_extruder_map", &map.join(",")),
        ("wait_for_temp_on_wipe_tower", "0"),
    ] {
        let setting = format!("; {key} = {value}");
        assert!(case.native.lines().any(|line| line == setting), "{setting}");
    }
    assert!(!case.native.contains(";_WAIT_FOR_TEMP_ON_WIPE_TOWER"));

    let (_, change) = case.native.split_once("\n; toolchange #1\n").unwrap();
    let (change, _) = change.split_once("\n; CP TOOLCHANGE END\n").unwrap();
    let (_, after_tool) = change.split_once("\nT1\n").unwrap();
    let base_wait = format!(
        "M109 S219 T{} ; set nozzle temperature and wait for it to be reached",
        map[1]
    );
    assert_eq!(after_tool.lines().any(|line| line == base_wait), !contact);
    assert_eq!(after_tool.lines().any(|line| line == "M104 S219"), contact);

    case.compare(GenerationMetadata::default());
}

#[test]
fn idex_contact_strips_the_base_wait_on_the_swapped_heater() {
    assert_contact_waits(["1", "0"], true);
}

#[test]
fn idex_contact_strips_the_base_wait_on_the_identity_heater() {
    assert_contact_waits(["0", "1"], true);
}

#[test]
fn idex_without_contact_keeps_the_base_wait_on_the_swapped_heater() {
    assert_contact_waits(["1", "0"], false);
}
