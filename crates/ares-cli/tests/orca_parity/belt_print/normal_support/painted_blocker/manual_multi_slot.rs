use super::super::{extract_extrusions, matches_reference, native_slice, reference};
use super::{SnugPaint, paint_snug, single_placement};
use crate::object_emission_cases::belt_print::rewrite_project;
use serde_json::{Map, Value, json};

#[test]
fn prints_manual_snug_with_painted_enforcer_and_two_slots_on_belt() {
    let Some(runner) = reference() else { return };
    let work = runner
        .work_dir()
        .join("belt-manual-snug-painted-enforcer-two-slots");
    let native = native_slice(&runner, &work, &two_slot_painted_manual("snug"));
    let support = extract_extrusions(&native);
    assert!(!support.base.is_empty() && !support.interface.is_empty());
    matches_reference(&native, &work);
}

#[test]
fn prints_manual_grid_with_painted_enforcer_and_two_slots_on_belt() {
    let Some(runner) = reference() else { return };
    let work = runner
        .work_dir()
        .join("belt-manual-grid-painted-enforcer-two-slots");
    let native = native_slice(&runner, &work, &two_slot_painted_manual("grid"));
    let support = extract_extrusions(&native);
    assert!(!support.base.is_empty() && !support.interface.is_empty());
    matches_reference(&native, &work);
}

fn two_slot_painted_manual(style: &str) -> Vec<u8> {
    let project = single_placement(&[("support_type", "normal(manual)"), ("support_style", style)]);
    let painted = paint_snug(&project, SnugPaint::Enforcer);
    rewrite_project(&painted, |name, bytes| match name {
        "Metadata/project_settings.config" => {
            let mut config: Map<String, Value> = serde_json::from_slice(&bytes).unwrap();
            for (key, value) in config.iter_mut() {
                if key.starts_with("filament_")
                    && let Some([only]) = value.as_array().map(Vec::as_slice)
                {
                    *value = json!(vec![only.clone(); 2]);
                }
            }
            for (key, value) in [
                (
                    "change_filament_gcode",
                    json!("; swap [previous_extruder] -> [next_extruder]"),
                ),
                ("filament_colour", json!(["#ff0000", "#00ff00"])),
                (
                    "filament_start_gcode",
                    json!(["; filament start 0", "; filament start 1"]),
                ),
                ("flush_volumes_matrix", json!(["0", "280", "280", "0"])),
                ("flush_volumes_vector", json!(["140", "140", "140", "140"])),
                ("inherits_group", json!(["", "", "", ""])),
            ] {
                config.insert(key.to_owned(), value);
            }
            serde_json::to_vec(&config).unwrap()
        }
        _ => bytes,
    })
}
