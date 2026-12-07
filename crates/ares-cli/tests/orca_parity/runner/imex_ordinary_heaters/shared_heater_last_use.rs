use serde_json::{Value, json};

use super::{NativeCase, OrcaRunner, rewrite_archive};

const PROJECT: &[u8] = include_bytes!(
    "../../../../../../tests/parity/imex-plate-routing/whole-file/iqex-multicolor-copy-standard.3mf"
);
const HEATER_OFF: &str = "M104 S0 T0 ; set nozzle temperature ;cooldown";

fn between<'a>(text: &'a str, start: &str, end: &str) -> &'a str {
    text.split_once(start).unwrap().1.split_once(end).unwrap().0
}

fn model_with_three_cubes(text: &str) -> String {
    let cube = between(
        text,
        r#"<object id="3" p:UUID="00000003-61cb-4c03-9d28-80fed5dfa1dc" type="model">"#,
        "</object>",
    )
    .replace(
        "00020000-b206-40ff-9872-83e8017abed1",
        "00030000-b206-40ff-9872-83e8017abed1",
    );
    let extra_object = format!(
        r#"<object id="4" p:UUID="00000005-61cb-4c03-9d28-80fed5dfa1dc" type="model">{cube}</object>"#,
    );
    let extra_item = concat!(
        r#"<item objectid="4" p:UUID="00000006-b1ec-4553-aec9-835e5b724bb4" "#,
        r#"transform="1 0 0 0 1 0 0 0 1 158 250 0" printable="1" auto_drop="1"/>"#,
    );
    assert!(text.contains("1 0 0 0 1 0 0 0 1 110 250 0"));
    text.replacen(
        "1 0 0 0 1 0 0 0 1 110 250 0",
        "1 0 0 0 1 0 0 0 0.5 110 250 0",
        1,
    )
    .replacen("</resources>", &format!("{extra_object}\n </resources>"), 1)
    .replacen("</build>", &format!("{extra_item}\n </build>"), 1)
}

fn plate_with_three_filaments(text: &str) -> String {
    let object = between(text, r#"<object id="3">"#, "</object>")
        .replacen("cube10-second.stl", "cube10-third.stl", 1)
        .replacen(
            r#"key="extruder" value="2""#,
            r#"key="extruder" value="3""#,
            1,
        );
    let instance = text.rsplit_once("<model_instance>").unwrap().1;
    let instance = instance
        .split_once("</model_instance>")
        .unwrap()
        .0
        .replacen(
            r#"key="object_id" value="3""#,
            r#"key="object_id" value="4""#,
            1,
        )
        .replacen(
            r#"key="identify_id" value="15""#,
            r#"key="identify_id" value="16""#,
            1,
        );
    text.replacen(
        "<plate>",
        &format!("<object id=\"4\">{object}</object>\n  <plate>"),
        1,
    )
    .replacen(
        r#"key="imex_parallel_mode" value="mc-copy""#,
        r#"key="imex_parallel_mode" value="primary""#,
        1,
    )
    .replacen(
        "</plate>",
        &format!("<model_instance>{instance}</model_instance>\n  </plate>"),
        1,
    )
}

pub(super) fn project(map: [&str; 4], ooze: &str, configure: impl Fn(&mut Value)) -> Vec<u8> {
    rewrite_archive(PROJECT, |name, text| match name {
        "3D/3dmodel.model" => Some(model_with_three_cubes(text)),
        "Metadata/model_settings.config" => Some(plate_with_three_filaments(text)),
        "Metadata/project_settings.config" => {
            let mut settings: Value = serde_json::from_str(text).unwrap();
            settings["physical_extruder_map"] = json!(map);
            settings["ooze_prevention"] = json!(ooze);
            settings["standby_temperature_delta"] = json!("0");
            settings["idle_temperature"] = json!(["0", "0", "0", "0"]);
            settings["enable_prime_tower"] = json!("0");
            settings["enable_pre_heating"] = json!("0");
            settings["wait_for_temp_on_wipe_tower"] = json!("0");
            settings["different_settings_to_system"] = json!([
                "enable_prime_tower;ooze_prevention;standby_temperature_delta;enable_pre_heating",
                "idle_temperature",
                "idle_temperature",
                "idle_temperature",
                "idle_temperature",
                "physical_extruder_map;wait_for_temp_on_wipe_tower"
            ]);
            configure(&mut settings);
            Some(settings.to_string())
        }
        _ => None,
    })
}

pub(super) fn assert_effective_settings(gcode: &str, map: [&str; 4], ooze: &str, idle: &str) {
    for (key, value) in [
        ("printer_model", "Xplorer IQEX"),
        ("print_sequence", "by layer"),
        ("filament_map", "1,2,3,4"),
        ("physical_extruder_map", &map.join(",")),
        ("ooze_prevention", ooze),
        ("idle_temperature", idle),
        ("standby_temperature_delta", "0"),
        ("enable_prime_tower", "0"),
        ("enable_pre_heating", "0"),
        ("wait_for_temp_on_wipe_tower", "0"),
    ] {
        let setting = format!("; {key} = {value}");
        assert!(gcode.lines().any(|line| line == setting), "{setting}");
    }
    assert!(
        gcode
            .lines()
            .any(|line| line == "SET_PRINT_MODE MODE=PRIMARY")
    );
}

fn assert_cooldown(map: [&str; 4], ooze: &str, heater_off: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let case = NativeCase::slice_live(
        &runner,
        &project(map, ooze, |_| {}),
        &format!("iqex-cooldown-{}-{ooze}-", map.join("")),
    );
    assert_effective_settings(&case.native, map, ooze, "0,0,0,0");

    let (_, last_layer) = case.native.split_once("\n;Z:1.1\n").unwrap();
    let last_layer = last_layer.split_once("\n;Z:1.3\n").unwrap().0;
    let (_, before_switch) = last_layer.split_once("\nT0\n").unwrap();
    let (before_switch, _) = before_switch.split_once("\nT2\n").unwrap();
    assert!(
        !before_switch
            .lines()
            .any(|line| matches!(line, "T0" | "T1"))
    );
    assert_eq!(
        before_switch.lines().any(|line| line == HEATER_OFF),
        heater_off
    );

    let (_, later) = case.native.split_once("\n;Z:1.3\n").unwrap();
    assert!(!later.lines().any(|line| line == "T0"));
    let later = later.split_once("\n;Z:1.5\n").unwrap().0;
    let (_, later) = later.split_once("\nT1\n").unwrap();
    let printing = between(
        later,
        "; printing object cube10-second.stl",
        "\n; stop printing object",
    );
    assert!(
        printing
            .lines()
            .any(|line| line.starts_with("G1 X") && line.contains(" E"))
    );
    if ooze == "0" {
        assert!(!case.native.lines().any(|line| line.ends_with(" ;cooldown")));
    }

    case.compare(ares_core::GenerationMetadata::default());
}

#[test]
fn imex_keeps_a_shared_heater_on_for_a_later_filament() {
    assert_cooldown(["0", "0", "2", "3"], "1", false);
}

#[test]
fn imex_turns_off_a_distinct_heater_at_last_use() {
    assert_cooldown(["0", "1", "2", "3"], "1", true);
}

#[test]
fn imex_without_ooze_prevention_does_not_cool_down() {
    assert_cooldown(["0", "1", "0", "3"], "0", false);
}
