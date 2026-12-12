use super::{
    Axis, extract_extrusions, fixture, fixture_on, matches_reference, native_slice, reference,
};
use serde_json::{Map, Value, json};

const ACROSS: &[u8] = include_bytes!("../../../../../../tests/parity/belt-placement/across.3mf");
const ALONG: &[u8] = include_bytes!("../../../../../../tests/parity/belt-placement/along.3mf");

#[test]
fn prints_manual_default_support_without_paint_with_two_slots_on_belt_copies() {
    copies(ACROSS, "default", 2, 1, &[]);
}

#[test]
fn prints_manual_grid_support_without_paint_with_two_slots_on_belt_copies() {
    copies(ACROSS, "grid", 2, 1, &[]);
}

#[test]
fn prints_manual_snug_support_without_paint_with_two_slots_on_belt_copies() {
    copies(ACROSS, "snug", 2, 1, &[]);
}

#[test]
fn prints_manual_default_support_without_paint_on_the_second_slot() {
    copies(ACROSS, "default", 2, 2, &[]);
}

#[test]
fn prints_manual_default_support_without_paint_with_three_slots() {
    copies(ACROSS, "default", 3, 1, &[]);
}

#[test]
fn prints_manual_default_support_without_paint_with_both_slots_used() {
    copies(
        ACROSS,
        "default",
        2,
        1,
        &[("internal_solid_filament_id", "2")],
    );
}

#[test]
fn prints_manual_default_support_without_paint_with_two_slots_along_the_belt() {
    copies(ALONG, "default", 2, 1, &[]);
}

#[test]
fn prints_manual_default_support_without_paint_with_two_slots_and_purge_tower_on() {
    copies(ACROSS, "default", 2, 1, &[("enable_belt_purge_tower", "1")]);
}

#[test]
fn prints_manual_default_support_without_paint_with_two_slots_on_a_single_placement() {
    let edits = [
        ("support_type", "normal(manual)"),
        ("support_style", "default"),
        ("enable_belt_purge_tower", "0"),
    ];
    check(configure_slots_in(fixture(Axis::X, "0", &edits), 2, 1));
}

fn copies(input: &[u8], style: &str, slots: usize, object_slot: u32, extra: &[(&str, &str)]) {
    let mut edits = vec![
        ("support_type", "normal(manual)"),
        ("support_style", style),
        ("enable_belt_purge_tower", "0"),
    ];
    edits.extend(extra.iter().copied());
    check(configure_slots_in(
        fixture_on(input, Axis::X, "0", &edits),
        slots,
        object_slot,
    ));
}

fn check(input: Vec<u8>) {
    let Some(runner) = reference() else { return };
    let work = runner.work_dir();
    let native = native_slice(&runner, work, &input);
    let extrusions = extract_extrusions(&native);
    assert!(
        extrusions.base.is_empty() && extrusions.interface.is_empty(),
        "manual support without paint must not print support in {work:?}"
    );
    matches_reference(&native, work);
}

fn configure_slots_in(input: Vec<u8>, slots: usize, object_slot: u32) -> Vec<u8> {
    super::super::rewrite_project(&input, |name, bytes| match name {
        "Metadata/project_settings.config" => {
            let mut config: Map<String, Value> = serde_json::from_slice(&bytes).unwrap();
            configure_slots(&mut config, slots);
            serde_json::to_vec(&config).unwrap()
        }
        "Metadata/model_settings.config" if object_slot != 1 => {
            let text = String::from_utf8(bytes).unwrap();
            let setting = "<metadata key=\"extruder\" value=\"1\"/>";
            assert_eq!(text.matches(setting).count(), 1);
            text.replace(
                setting,
                &format!("<metadata key=\"extruder\" value=\"{object_slot}\"/>"),
            )
            .into_bytes()
        }
        _ => bytes,
    })
}

fn configure_slots(config: &mut Map<String, Value>, slots: usize) {
    for (key, value) in config.iter_mut() {
        if key.starts_with("filament_")
            && let Some([only]) = value.as_array().map(Vec::as_slice)
        {
            *value = json!(vec![only.clone(); slots]);
        }
    }
    let matrix = (0..slots)
        .flat_map(|i| (0..slots).map(move |j| if i == j { "0" } else { "280" }))
        .collect::<Vec<_>>();
    let starts = (0..slots)
        .map(|i| format!("; filament start {i}"))
        .collect::<Vec<_>>();
    for (key, value) in [
        (
            "change_filament_gcode",
            json!("; swap [previous_extruder] -> [next_extruder]"),
        ),
        (
            "filament_colour",
            json!(["#ff0000", "#0000ff", "#00ff00"][..slots]),
        ),
        ("filament_start_gcode", json!(starts)),
        ("flush_volumes_matrix", json!(matrix)),
        ("flush_volumes_vector", json!(vec!["140"; slots * 2])),
        ("inherits_group", json!(vec![""; slots + 2])),
    ] {
        config.insert(key.to_owned(), value);
    }
}
