use std::fs;

use serde_json::json;

use super::{base_saved, compare_json, filament, root, write_project};
use crate::runner::OrcaRunner;

#[test]
fn short_variant_list_is_padded_before_matching() {
    let Some(_) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for (case_name, remove_variant_key) in [("short", false), ("absent", true)] {
        let root = root(&format!("list-{case_name}"));
        let project = root.path().join("project.3mf");
        write_project(&project, |saved| {
            base_saved(saved, ["Custom 1", "Custom 2", "Custom 3"], 3);
            if remove_variant_key {
                saved.remove("filament_extruder_variant");
            } else {
                saved.insert(
                    "filament_extruder_variant".into(),
                    json!(["Direct Drive High Flow"]),
                );
            }
            saved.insert("filament_self_index".into(), json!(["1", "2", "3"]));
            saved.insert("fan_max_speed".into(), json!(["10", "20", "30"]));
            saved.insert("nozzle_temperature".into(), json!(["210", "220", "230"]));
        });
        let case = root.path().join("case");
        fs::create_dir(&case).unwrap();
        let variants = if remove_variant_key {
            ["Direct Drive Standard", "Direct Drive High Flow"]
        } else {
            ["Direct Drive High Flow", "Direct Drive Standard"]
        };
        compare_json(
            &case,
            &project,
            &[(
                "third.json",
                filament(
                    "SynF",
                    &variants,
                    json!({"nozzle_temperature": ["231", "232"]}),
                ),
            )],
            ";;FILES".into(),
        );
    }
}

#[test]
fn missing_loaded_variant_key_uses_the_default_variant_name() {
    let Some(_) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = root("list-missing-loaded");
    let project = root.path().join("project.3mf");
    write_project(&project, |saved| {
        base_saved(saved, ["Custom 1", "Custom 2", "Custom 3"], 4);
        saved.insert(
            "filament_extruder_variant".into(),
            json!([
                "Bowden Standard",
                "Direct Drive Standard",
                "Direct Drive Standard",
                "Direct Drive High Flow"
            ]),
        );
        saved.insert("filament_self_index".into(), json!(["1", "1", "2", "3"]));
        saved.insert("fan_max_speed".into(), json!(["11", "12", "20", "30"]));
        saved.insert(
            "nozzle_temperature".into(),
            json!(["211", "212", "220", "230"]),
        );
    });
    let case = root.path().join("case");
    fs::create_dir(&case).unwrap();
    let mut first = filament("SynG", &[], json!({"nozzle_temperature": ["299"]}));
    first
        .as_object_mut()
        .unwrap()
        .remove("filament_extruder_variant");
    compare_json(
        &case,
        &project,
        &[
            ("first.json", first),
            (
                "third.json",
                filament(
                    "SynH",
                    &["Direct Drive High Flow", "Direct Drive Standard"],
                    json!({"nozzle_temperature": ["393", "394"]}),
                ),
            ),
        ],
        "{0};;{1}".into(),
    );
}

/// `PrintConfig.cpp:11409`: with one variant per filament the default stays a single value, which
/// then pads the filaments in front of the loaded one (`Config.hpp:687`).
#[test]
fn option_the_project_lacks_is_not_spread_with_one_variant_per_filament() {
    compare_lacking_options("single-variants", &["1", "2", "3"]);
}

/// `OrcaSlicer.cpp:3567-3570`: an option only the loaded filament has gets its default for every
/// variant of the project first.
#[test]
fn option_the_project_lacks_is_spread_over_every_variant() {
    compare_lacking_options("several-variants", &["1", "1", "2", "3"]);
}

fn compare_lacking_options(label: &str, self_index: &[&str]) {
    let Some(_) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let options = json!({
        "filament_max_volumetric_speed": ["7"],
        "filament_retract_lift_above": ["3"],
        "nozzle_temperature": ["231"],
    });
    for list in ["FILES", ";;FILES"] {
        let root = root(&format!("lacking-{label}"));
        let project = root.path().join("project.3mf");
        write_project(&project, |saved| {
            base_saved(
                saved,
                ["Custom 1", "Custom 2", "Custom 3"],
                self_index.len(),
            );
            let mut variants = vec!["Direct Drive Standard"; self_index.len()];
            if self_index.len() > 3 {
                variants[1] = "Direct Drive High Flow";
            }
            saved.insert("filament_extruder_variant".into(), json!(variants));
            saved.insert("filament_self_index".into(), json!(self_index));
            for key in options.as_object().unwrap().keys() {
                saved.remove(key);
            }
        });
        let case = root.path().join("case");
        fs::create_dir(&case).unwrap();
        let loaded = filament("SynI", &["Direct Drive Standard"], options.clone());
        compare_json(&case, &project, &[("loaded.json", loaded)], list.into());
    }
}
