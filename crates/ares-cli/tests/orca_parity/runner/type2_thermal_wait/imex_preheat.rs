use serde_json::{Value, json};

use super::{GenerationMetadata, NativeCase, OrcaRunner, first_change, rewrite_archive};

const PROJECT: &[u8] = include_bytes!(
    "../../../../../../tests/parity/imex-plate-routing/idex-primary-two-colours-standard.3mf"
);
const WAIT_TAG: &str = ";_WAIT_FOR_TEMP_ON_WIPE_TOWER";

fn assert_tower_preheat(map: [&str; 2], preheat_head: Option<u8>) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let wait = if preheat_head.is_some() { "1" } else { "0" };
    let project = rewrite_archive(PROJECT, |name, text| {
        if name != "Metadata/project_settings.config" {
            return None;
        }
        let mut settings: Value = serde_json::from_str(text).unwrap();
        settings["enable_prime_tower"] = json!("1");
        settings["wipe_tower_x"] = json!(["60"]);
        settings["wipe_tower_y"] = json!(["150"]);
        settings["physical_extruder_map"] = json!(map);
        settings["wait_for_temp_on_wipe_tower"] = json!(wait);
        settings["different_settings_to_system"][0] =
            json!("enable_prime_tower;wipe_tower_x;wipe_tower_y");
        settings["different_settings_to_system"][3] =
            json!("physical_extruder_map;wait_for_temp_on_wipe_tower");
        Some(settings.to_string())
    });
    let case = NativeCase::slice_live(
        &runner,
        &project,
        &format!("idex-tower-preheat-{}-{wait}-", map[0]),
    );
    for setting in [
        "; enable_prime_tower = 1".to_owned(),
        "; wipe_tower_type = type2".to_owned(),
        format!("; physical_extruder_map = {}", map.join(",")),
        format!("; wait_for_temp_on_wipe_tower = {wait}"),
    ] {
        assert!(case.native.lines().any(|line| line == setting), "{setting}");
    }

    let (before_tool, after_tool) = first_change(&case.native).split_once("\nT1\n").unwrap();
    let preheats: Vec<_> = before_tool
        .lines()
        .filter(|line| line.starts_with("M104 ") && line.ends_with(" ; set nozzle temperature"))
        .collect();
    if let Some(head) = preheat_head {
        assert_eq!(
            preheats,
            [format!("M104 S219 T{head} ; set nozzle temperature")]
        );
        assert!(
            after_tool
                .lines()
                .any(|line| line == "M109 S219 ;_WAIT_FOR_TEMP_ON_WIPE_TOWER")
        );
        assert_eq!(case.native.matches(WAIT_TAG).count(), 10);
    } else {
        assert!(preheats.is_empty());
        assert!(!case.native.contains(WAIT_TAG));
    }

    case.compare(GenerationMetadata::default());
}

#[test]
fn idex_tower_preheat_targets_the_swapped_physical_heater() {
    assert_tower_preheat(["1", "0"], Some(0));
}

#[test]
fn idex_tower_preheat_targets_the_identity_heater() {
    assert_tower_preheat(["0", "1"], Some(1));
}

#[test]
fn idex_tower_wait_disabled_skips_deferred_preheat() {
    assert_tower_preheat(["1", "0"], None);
}
