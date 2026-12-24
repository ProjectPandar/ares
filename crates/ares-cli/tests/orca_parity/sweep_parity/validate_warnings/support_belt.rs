use super::project_case;

use serde_json::json;

use crate::runner::OrcaRunner;

#[test]
fn support_pattern_and_enforcer_warnings_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for (label, values, expected) in [
        (
            "organic-two-walls",
            json!({"enable_support":"1","support_type":"tree(auto)","support_style":"organic","tree_support_wall_count":"2","support_base_pattern":"rectilinear"}),
            "For Organic supports, two walls are supported only with the Hollow/Default base pattern.",
        ),
        (
            "organic-two-walls-hollow",
            json!({"enable_support":"1","support_type":"tree(auto)","support_style":"organic","tree_support_wall_count":"2","support_base_pattern":"hollow"}),
            "",
        ),
        (
            "organic-two-walls-default",
            json!({"enable_support":"1","support_type":"tree(auto)","support_style":"organic","tree_support_wall_count":"2","support_base_pattern":"default"}),
            "",
        ),
        (
            "organic-lightning",
            json!({"enable_support":"1","support_type":"tree(auto)","support_style":"default","support_base_pattern":"lightning"}),
            "The Lightning base pattern is not supported by this support type; Rectilinear will be used instead.",
        ),
        (
            "normal-lightning",
            json!({"enable_support":"1","support_type":"normal(auto)","support_base_pattern":"lightning"}),
            "The Lightning base pattern is not supported by this support type; Rectilinear will be used instead.",
        ),
        (
            "normal-hollow",
            json!({"enable_support":"1","support_type":"normal(auto)","support_base_pattern":"hollow"}),
            "The Hollow base pattern is not supported by this support type; Rectilinear will be used instead.",
        ),
    ] {
        project_case(
            &runner,
            label,
            "tests/parity/semm-ramming/R1.3mf",
            |config| {
                for (key, value) in values.as_object().unwrap() {
                    config[key] = value.clone();
                }
            },
            &[expected],
        );
    }
    project_case(
        &runner,
        "enforcer",
        "tests/parity/saved-nonordinary-volumes/enforcer.3mf",
        |_| {},
        &["Support enforcers are used but support is not enabled. Please enable support."],
    );
}

#[test]
fn rotated_support_copies_keep_warning_order() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    project_case(
        &runner,
        "rot-organic-both",
        "tests/parity/sweep-parity/rot-organic-both.3mf",
        |_| {},
        &[
            "For Organic supports, two walls are supported only with the Hollow/Default base pattern.",
            "The Lightning base pattern is not supported by this support type; Rectilinear will be used instead.",
        ],
    );
}

#[test]
fn belt_brim_and_purge_warnings_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for (label, values, expected) in [
        (
            "belt-steep",
            json!({"brim_type":"outer_only","brim_width":"2","belt_slice_rotation_angle":"90"}),
            "The belt is too steep for a brim, so no brim will be generated.",
        ),
        (
            "belt-flat",
            json!({"brim_type":"outer_only","brim_width":"2","belt_slice_rotation_angle":"0"}),
            "A brim is only generated when the belt is tilted. Set a belt tilt angle, or remove the brim setting.",
        ),
        (
            "belt-gap",
            json!({"brim_type":"outer_only","brim_width":"2","belt_slice_rotation_angle":"45","leading_brim_length":"5","brim_object_gap":"0.2"}),
            "Brim-object gap separates the leading brim from the object's leading edge, which is the edge it is meant to anchor. Set the gap to 0 when using leading brim length.",
        ),
        (
            "belt-multi-leading",
            json!({"brim_type":"outer_only","brim_width":"2","leading_brim_length":"5","brim_object_gap":"0","belt_slice_rotation_angle":"45"}),
            "Leading brim length extends ahead of each object along the belt, and Arrange does not reserve that space. Leave room between objects.",
        ),
        (
            "belt-fixed-leading",
            json!({"belt_printer":"0","brim_type":"leading_edge_only"}),
            "\"Leading edge only\" brim applies to belt printers. On this printer it is printed as an ordinary outer brim.",
        ),
    ] {
        let source = if label == "belt-multi-leading" {
            "tests/parity/belt-placement/across-brim.3mf"
        } else {
            "tests/parity/belt-placement/along.3mf"
        };
        project_case(
            &runner,
            label,
            source,
            |config| {
                for (key, value) in values.as_object().unwrap() {
                    config[key] = value.clone();
                }
            },
            &[expected],
        );
    }
    project_case(
        &runner,
        "belt-purge-by-object",
        "tests/parity/belt-placement/by-object.3mf",
        |config| {
            for (key, value) in config.as_object_mut().unwrap() {
                if key.starts_with("filament_") && value.as_array().is_some_and(|v| v.len() == 1) {
                    let only = value[0].clone();
                    *value = json!([only.clone(), only]);
                }
            }
            config["filament_colour"] = json!(["#ff0000", "#0000ff"]);
            config["filament_start_gcode"] = json!(["; filament start 0", "; filament start 1"]);
            config["flush_volumes_matrix"] = json!(["0", "280", "280", "0"]);
            config["flush_volumes_vector"] = json!(["140", "140", "140", "140"]);
            config["inherits_group"] = json!(["", "", "", ""]);
            config["change_filament_gcode"] =
                json!("; swap [previous_extruder] -> [next_extruder]");
            config["internal_solid_filament_id"] = json!("2");
            config["enable_belt_purge_tower"] = json!("1");
            config["disable_m73"] = json!("1");
        },
        &[
            "The belt purge tower is not generated in \"By object\" print sequence; filament changes will not be purged.",
        ],
    );
    project_case(
        &runner,
        "belt-purge-missing",
        "tests/parity/belt-placement/independent-heads-standard.3mf",
        |config| config["enable_belt_purge_tower"] = json!("1"),
        &[
            "The belt purge tower is enabled but the project has no purge tower object; filament changes will not be purged. Open the project in the application to generate the tower.",
        ],
    );
}

#[test]
fn combined_warning_order_with_motion_and_shrinkage_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    project_case(
        &runner,
        "combined-order",
        "tests/parity/semm-ramming/R1.3mf",
        |config| {
            config["wipe_tower_x"] = json!(["80"]);
            config["wipe_tower_y"] = json!(["120"]);
            config["filament_diameter"] = json!(["1.75", "2.0"]);
            config["enable_pressure_advance"] = json!(["1", "1"]);
            config["adaptive_pressure_advance"] = json!(["1", "1"]);
            config["adaptive_pressure_advance_model"] = json!(["0,0,0\n0,0,0", "0,0,0\n0,0,0"]);
            config["wall_sequence"] = json!("outer wall/inner wall");
            config["default_acceleration"] = json!("1000");
            config["filament_shrink"] = json!(["100%", "95%"]);
        },
        &[
            "Prime tower is too close to others, and collisions may be caused.",
            "Different nozzle diameters and different filament diameters may not work well when the prime tower is enabled.",
            "The precise wall option will be ignored for outer-inner or inner-outer-inner wall sequences.",
            "Adaptive pressure advance is enabled for one or more extruders, but no measurements have been entered",
            "The acceleration setting exceeds the printer's maximum acceleration",
            "Filament shrinkage will not be used because filament shrinkage for the used filaments does not match.",
        ],
    );
}
