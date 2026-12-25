#![cfg(target_os = "linux")]
//! Pre-1.5.9 3MF plate-grid translation (`OrcaSlicer.cpp:1780-1784, 4447-4456, 4602-4620`,
//! `PartPlate.cpp:6020-6033, 6423-6442, 7490-7534`, `semver.c:175-218`).

#[path = "old_plate_grid/fixtures.rs"]
mod fixtures;
#[path = "old_plate_grid/thumbnails.rs"]
mod thumbnails;

use serde_json::{Value, json};

use self::fixtures::{
    Placement, ProjectSpec, build_project, machine_preset_json, multi_instance_old_project,
    run_matrix,
};

const OLD_BBS: &str = "BambuStudio-01.04.02.13";
const P2_CENTER: &[Placement] = &[
    Placement::on(1, 110.0, 110.0),
    Placement::on(2, 375.2, 110.0),
];

fn route_args(route: &str) -> Vec<String> {
    match route {
        "info" => vec!["--info"],
        "inspect_mesh" => vec!["--inspect-mesh"],
        "slice_0" => vec!["--slice", "0", "--outputdir", "out"],
        "slice_1" => vec!["--slice", "1", "--outputdir", "out"],
        "slice_2" => vec!["--slice", "2", "--outputdir", "out"],
        "export_3mf" => vec!["--export-3mf", "o.3mf", "--outputdir", "out"],
        "slice_0_export_3mf" => vec!["--slice", "0", "--export-3mf", "out/o.3mf"],
        "slice_2_export_3mf" => vec!["--slice", "2", "--export-3mf", "out/o.3mf"],
        "arrange_1_export_3mf" => vec![
            "--arrange",
            "1",
            "--export-3mf",
            "o.3mf",
            "--outputdir",
            "out",
        ],
        "arrange_1_slice_0" => vec!["--arrange", "1", "--slice", "0", "--outputdir", "out"],
        "export_stl" => vec!["--export-stl", "--outputdir", "out"],
        "export_settings" => vec!["--export-settings", "out/s.json"],
        _ => panic!("unknown route {route}"),
    }
    .into_iter()
    .map(str::to_owned)
    .collect()
}

fn old_project(placements: &[Placement], locked_plates: &[u32]) -> Vec<u8> {
    build_project(&ProjectSpec {
        application: Some(OLD_BBS),
        orca_tag: None,
        placements,
        locked_plates,
        empty_settings: false,
        settings_patch: &[],
    })
}

fn version_case(
    app: &str,
    orca: Option<&str>,
    empty_settings: bool,
    settings_patch: &[(&str, Value)],
) -> Vec<u8> {
    build_project(&ProjectSpec {
        application: Some(app),
        orca_tag: orca,
        placements: P2_CENTER,
        locked_plates: &[],
        empty_settings,
        settings_patch,
    })
}

#[test]
fn old_plate_grid_version_gate_matches_native() {
    let cases = vec![
        (
            "orca_158",
            version_case("OrcaSlicer-1.5.8", None, false, &[]),
        ),
        (
            "orca_159",
            version_case("OrcaSlicer-1.5.9", None, false, &[]),
        ),
        (
            "orca_159_beta",
            version_case("OrcaSlicer-1.5.9-beta", None, false, &[]),
        ),
        (
            "orca_tag_158_over_bbs26",
            version_case("BambuStudio-02.06.00.51", Some("1.5.8"), false, &[]),
        ),
        (
            "orca_tag_242_over_bbs14",
            version_case(OLD_BBS, Some("2.4.2"), false, &[]),
        ),
        ("bbs_140213", old_project(P2_CENTER, &[])),
        (
            "bbs_150008",
            version_case("BambuStudio-01.05.00.08", None, false, &[]),
        ),
        (
            "bbs_150009",
            version_case("BambuStudio-01.05.00.09", None, false, &[]),
        ),
        (
            "bbs_150061",
            version_case("BambuStudio-01.05.00.61", None, false, &[]),
        ),
        (
            "bbs_bad_ver",
            version_case("BambuStudio-bad", None, false, &[]),
        ),
        ("bbs_empty_cfg", version_case(OLD_BBS, None, true, &[])),
        (
            "orca_221_beta_wrapping",
            version_case(
                "OrcaSlicer-2.2.1-beta",
                None,
                false,
                &[("enable_wrapping_detection", json!("1"))],
            ),
        ),
    ];

    let mut rows = Vec::new();
    for (name, _) in &cases {
        if *name == "orca_221_beta_wrapping" {
            rows.push((*name, "export_settings", route_args("export_settings")));
            continue;
        }
        rows.push((*name, "export_3mf", route_args("export_3mf")));
        if matches!(*name, "orca_158" | "orca_159" | "bbs_150008" | "bbs_150061") {
            rows.push((*name, "slice_2", route_args("slice_2")));
        }
    }
    run_matrix("old-plate-grid-ver-", cases, &[], &rows);
}

#[test]
fn old_plate_grid_two_plate_routes_match_native() {
    let p2_right = [
        Placement::on(1, 110.0, 110.0),
        Placement::on(2, 479.6, 110.0),
    ];
    let p2_left = [
        Placement::on(1, 110.0, 110.0),
        Placement::on(2, 269.5, 110.0),
    ];
    let p2_gap = [
        Placement::on(1, 110.0, 110.0),
        Placement::on(2, 259.6, 110.0),
    ];
    let p2_outer = [
        Placement::on(1, 110.0, 110.0),
        Placement::on(2, 489.6, 110.0),
    ];

    let cases = vec![
        ("p2_center", old_project(P2_CENTER, &[])),
        ("p2_right_border", old_project(&p2_right, &[])),
        ("p2_left_border", old_project(&p2_left, &[])),
        ("p2_gap_only", old_project(&p2_gap, &[])),
        ("p2_outer_flip", old_project(&p2_outer, &[])),
        ("p2_locked_border", old_project(&p2_right, &[2])),
        ("multi_inst_old", multi_instance_old_project()),
    ];

    let mut rows = Vec::new();
    for route in [
        "info",
        "inspect_mesh",
        "slice_0",
        "slice_1",
        "slice_2",
        "export_3mf",
        "slice_0_export_3mf",
        "slice_2_export_3mf",
        "export_stl",
    ] {
        rows.push(("p2_center", route, route_args(route)));
    }
    for route in ["slice_0", "slice_1", "slice_2", "export_3mf", "export_stl"] {
        rows.push(("p2_right_border", route, route_args(route)));
    }
    for route in ["slice_0", "slice_2", "export_3mf"] {
        rows.push(("p2_left_border", route, route_args(route)));
    }
    for route in ["slice_0", "export_3mf"] {
        rows.push(("p2_gap_only", route, route_args(route)));
    }
    for route in ["export_3mf", "export_stl"] {
        rows.push(("p2_outer_flip", route, route_args(route)));
    }
    for route in ["arrange_1_slice_0", "arrange_1_export_3mf"] {
        rows.push(("p2_locked_border", route, route_args(route)));
    }
    for route in ["info", "export_3mf", "export_stl"] {
        rows.push(("multi_inst_old", route, route_args(route)));
    }

    let observations = run_matrix("old-plate-grid-p2-", cases, &[], &rows);
    for (fixture, route, obs) in &observations {
        if fixture == "p2_left_border" && matches!(route.as_str(), "slice_0" | "slice_2") {
            assert_eq!(obs.rc, Some(206));
            let (_, json) = obs.result_json.as_ref().expect("result.json");
            assert_eq!(json["return_code"], json!(-50));
            assert!(
                obs.files.iter().all(|f| !f.ends_with(".gcode")),
                "left border failure must not write G-code: {:?}",
                obs.files
            );
        }
    }
}

#[test]
fn old_plate_grid_three_and_five_plate_borders_match_native() {
    let p3 = [
        Placement::on(1, 110.0, 110.0),
        Placement::on(2, 479.6, 110.0),
        Placement::on(3, 110.0, -259.6),
    ];
    let p5 = [
        Placement::on(1, 110.0, 110.0),
        Placement::on(2, 479.6, 110.0),
        Placement::on(3, 744.8, 110.0),
        Placement::on(4, 110.0, -259.6),
        Placement::on(5, 479.6, -259.6),
    ];
    let p5_outer = [
        Placement::on(1, 110.0, 110.0),
        Placement::on(2, 489.6, 110.0),
        Placement::on(3, 754.0, 110.0),
        Placement::on(4, 110.0, -269.6),
        Placement::on(5, 489.6, -269.6),
    ];

    let cases = vec![
        ("p3_border", old_project(&p3, &[])),
        ("p5_border", old_project(&p5, &[])),
        ("p5_outer_flip", old_project(&p5_outer, &[])),
    ];

    let mut rows = Vec::new();
    for fixture in ["p3_border", "p5_border"] {
        for route in ["slice_0", "slice_1", "slice_2", "export_3mf", "export_stl"] {
            rows.push((fixture, route, route_args(route)));
        }
    }
    rows.push(("p5_outer_flip", "export_3mf", route_args("export_3mf")));
    run_matrix("old-plate-grid-p35-", cases, &[], &rows);
}

#[test]
fn old_plate_grid_bed_change_and_omitted_instances_match_native() {
    let presets = [
        (
            "larger_256.json",
            machine_preset_json("Test larger 256", 256),
        ),
        (
            "smaller_180.json",
            machine_preset_json("Test smaller 180", 180),
        ),
    ];
    let wt_old = version_case(
        OLD_BBS,
        None,
        false,
        &[
            ("enable_prime_tower", json!("1")),
            ("timelapse_type", json!("1")),
            ("wipe_tower_x", json!(["30", "30"])),
            ("wipe_tower_y", json!(["180", "180"])),
        ],
    );
    let stale_old = [
        Placement::on(1, 110.0, 110.0),
        Placement::on(2, 479.6, 110.0).listed(Some(1)),
    ];

    let cases = vec![
        ("p2_center_old", old_project(P2_CENTER, &[])),
        ("p2_wt_old", wt_old),
        ("old_stale_plate1", old_project(&stale_old, &[])),
    ];

    let with_machine = |machine: &str, base: &str, extra: &[&str]| {
        let mut args = vec!["--load-settings".to_owned(), format!("{{IN}}/{machine}")];
        args.extend(extra.iter().map(|arg| (*arg).to_owned()));
        args.extend(route_args(base));
        args
    };

    let rows = vec![
        (
            "p2_center_old",
            "larger_256_export",
            with_machine("larger_256.json", "export_3mf", &[]),
        ),
        (
            "p2_center_old",
            "smaller_180_export",
            with_machine("smaller_180.json", "export_3mf", &[]),
        ),
        (
            "p2_wt_old",
            "smaller_180_export",
            with_machine("smaller_180.json", "export_3mf", &[]),
        ),
        ("old_stale_plate1", "export_3mf", route_args("export_3mf")),
        (
            "old_stale_plate1",
            "slice_0_export_3mf",
            route_args("slice_0_export_3mf"),
        ),
    ];
    run_matrix("old-plate-grid-bed-", cases, &presets, &rows);
}

#[test]
fn old_plate_grid_current_version_omitted_instance_bed_change_matches_native() {
    let presets = [
        (
            "larger_256.json",
            machine_preset_json("Test larger 256", 256),
        ),
        (
            "smaller_180.json",
            machine_preset_json("Test smaller 180", 180),
        ),
    ];
    let current_omitted = [
        Placement::on(1, 110.0, 110.0),
        Placement::on(2, 374.0, 110.0).listed(None),
    ];
    let v250_omitted = build_project(&ProjectSpec {
        application: Some("OrcaSlicer-2.5.0"),
        orca_tag: None,
        placements: &current_omitted,
        locked_plates: &[],
        empty_settings: false,
        settings_patch: &[],
    });
    let with_machine = |machine: &str| {
        let mut args = vec!["--load-settings".to_owned(), format!("{{IN}}/{machine}")];
        args.extend(route_args("export_3mf"));
        args
    };
    let rows = vec![
        (
            "v250_omitted",
            "larger_256_export",
            with_machine("larger_256.json"),
        ),
        (
            "v250_omitted",
            "smaller_180_export",
            with_machine("smaller_180.json"),
        ),
    ];
    run_matrix(
        "old-plate-grid-omitted-",
        vec![("v250_omitted", v250_omitted)],
        &presets,
        &rows,
    );
}
