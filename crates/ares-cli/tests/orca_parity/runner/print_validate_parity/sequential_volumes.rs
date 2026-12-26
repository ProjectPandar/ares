use serde_json::json;

use crate::artifacts;

use super::{compare_cli_run, patch_project_settings};

#[test]
fn by_object_per_extruder_collision_volume_matches_native() {
    let dir = tempfile::Builder::new()
        .prefix("byobj-per-ext-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap();
    let project = dir.path().join("project.3mf");
    patch_project_settings(
        "tests/parity/belt-placement/independent-heads-standard.3mf",
        &project,
        |cfg| {
            cfg.insert("print_sequence".to_owned(), json!("by object"));
            cfg.insert("extruder_clearance_radius".to_owned(), json!("5"));
            cfg.insert("bed_exclude_volume_mode".to_owned(), json!("per_extruder"));
            cfg.insert(
                "extruder_bed_exclude_volumes".to_owned(),
                json!(["0..50;0x0,250x0,250x250,0x250", ""]),
            );
        },
    );
    let input = project.to_str().unwrap();
    compare_cli_run(
        "byobj-per-ext-run-",
        &[
            "--slice",
            "0",
            "--arrange",
            "0",
            "--outputdir",
            "out",
            input,
        ],
        193,
        true,
    );
}

#[test]
fn by_object_toolhead_offset_collision_volume_matches_native() {
    let dir = tempfile::Builder::new()
        .prefix("byobj-offset-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap();
    let project = dir.path().join("project.3mf");
    patch_project_settings(
        "tests/parity/belt-placement/independent-heads-standard.3mf",
        &project,
        |cfg| {
            cfg.insert("print_sequence".to_owned(), json!("by object"));
            cfg.insert("extruder_clearance_radius".to_owned(), json!("5"));
            cfg.insert(
                "bed_exclude_volume_mode".to_owned(),
                json!("toolhead_offset"),
            );
            cfg.insert(
                "bed_exclude_volumes".to_owned(),
                json!("0..50;0x0,250x0,250x250,0x250"),
            );
        },
    );
    let input = project.to_str().unwrap();
    compare_cli_run(
        "byobj-offset-run-",
        &[
            "--slice",
            "0",
            "--arrange",
            "0",
            "--outputdir",
            "out",
            input,
        ],
        193,
        true,
    );
}

#[test]
fn by_object_multi_extruder_shared_and_per_extruder_h2c_match_native() {
    let dir = tempfile::Builder::new()
        .prefix("byobj-h2c-manual-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap();
    for (name, mode, shared, per_ext) in [
        (
            "shared.3mf",
            "shared",
            Some("0..50;0x0,350x0,350x350,0x350"),
            None,
        ),
        (
            "per-ext.3mf",
            "per_extruder",
            None,
            Some(vec![
                "0..50;0x0,350x0,350x350,0x350",
                "0..50;0x0,350x0,350x350,0x350",
            ]),
        ),
    ] {
        let project = dir.path().join(name);
        patch_project_settings(
            "tests/parity/bbl-type1-tower/h2c-0.6-two-heads.3mf",
            &project,
            |cfg| {
                cfg.insert("print_sequence".to_owned(), json!("by object"));
                cfg.insert("enable_prime_tower".to_owned(), json!("0"));
                cfg.insert("extruder_clearance_radius".to_owned(), json!("5"));
                cfg.insert("bed_exclude_volume_mode".to_owned(), json!(mode));
                if let Some(shared) = shared {
                    cfg.insert("bed_exclude_volumes".to_owned(), json!(shared));
                }
                if let Some(per_ext) = per_ext {
                    cfg.insert("extruder_bed_exclude_volumes".to_owned(), json!(per_ext));
                }
            },
        );
        let input = project.to_str().unwrap();
        compare_cli_run(
            "byobj-h2c-manual-run-",
            &[
                "--slice",
                "0",
                "--arrange",
                "0",
                "--outputdir",
                "out",
                input,
            ],
            193,
            true,
        );
    }
}

#[test]
fn by_object_bbl_auto_map_collision_volumes_match_native() {
    let dir = tempfile::Builder::new()
        .prefix("byobj-h2c-auto-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap();
    for (name, per_ext) in [
        (
            "all-blocked.3mf",
            vec![
                "0..50;0x0,350x0,350x350,0x350",
                "0..50;0x0,350x0,350x350,0x350",
            ],
        ),
        ("one-free.3mf", vec!["0..50;0x0,350x0,350x350,0x350", ""]),
    ] {
        let project = dir.path().join(name);
        patch_project_settings(
            "tests/parity/bbl-type1-tower/h2c-0.6-two-heads.3mf",
            &project,
            |cfg| {
                cfg.insert("print_sequence".to_owned(), json!("by object"));
                cfg.insert("enable_prime_tower".to_owned(), json!("0"));
                cfg.insert("extruder_clearance_radius".to_owned(), json!("5"));
                cfg.insert("filament_map_mode".to_owned(), json!("Auto For Flush"));
                cfg.insert("bed_exclude_volume_mode".to_owned(), json!("per_extruder"));
                cfg.insert("extruder_bed_exclude_volumes".to_owned(), json!(per_ext));
            },
        );
        let input = project.to_str().unwrap();
        compare_cli_run(
            "byobj-h2c-auto-run-",
            &[
                "--slice",
                "0",
                "--arrange",
                "0",
                "--outputdir",
                "out",
                input,
            ],
            193,
            true,
        );
    }
}
