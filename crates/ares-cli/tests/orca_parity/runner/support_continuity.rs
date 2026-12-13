//! `ToolOrdering.cpp:1135-1211` continuity seeding: empty object layers below a
//! floating mesh keep their layer-change sections when the sandwiched
//! `LayerTools` entries are seeded with a neighbouring extruder.

use super::{CaseInputs, ExportedCase, OrcaRunner, application, repo_root};
use crate::{self as parity, presets::VendorProfiles};
use serde_json::json;

type Point = (f64, f64, f64);

fn quad(stl: &mut String, a: Point, b: Point, c: Point, d: Point) {
    for tri in [(a, b, c), (a, c, d)] {
        let (p, q, r) = tri;
        let u = (q.0 - p.0, q.1 - p.1, q.2 - p.2);
        let v = (r.0 - p.0, r.1 - p.1, r.2 - p.2);
        let n = (
            u.1 * v.2 - u.2 * v.1,
            u.2 * v.0 - u.0 * v.2,
            u.0 * v.1 - u.1 * v.0,
        );
        stl.push_str(&format!(
            " facet normal {} {} {}\n  outer loop\n",
            n.0, n.1, n.2
        ));
        for p in [p, q, r] {
            stl.push_str(&format!("   vertex {} {} {}\n", p.0, p.1, p.2));
        }
        stl.push_str("  endloop\n endfacet\n");
    }
}

fn box_stl(bounds: (Point, Point), name: &str) -> Vec<u8> {
    let ((x0, y0, z0), (x1, y1, z1)) = bounds;
    let mut stl = format!("solid {name}\n");
    quad(
        &mut stl,
        (x0, y0, z1),
        (x1, y0, z1),
        (x1, y1, z1),
        (x0, y1, z1),
    ); // top +z
    quad(
        &mut stl,
        (x0, y1, z0),
        (x1, y1, z0),
        (x1, y0, z0),
        (x0, y0, z0),
    ); // bottom -z
    quad(
        &mut stl,
        (x1, y0, z0),
        (x1, y0, z1),
        (x0, y0, z1),
        (x0, y0, z0),
    ); // front -y
    quad(
        &mut stl,
        (x0, y1, z0),
        (x0, y1, z1),
        (x1, y1, z1),
        (x1, y1, z0),
    ); // back +y
    quad(
        &mut stl,
        (x0, y0, z0),
        (x0, y0, z1),
        (x0, y1, z1),
        (x0, y1, z0),
    ); // left -x
    quad(
        &mut stl,
        (x1, y1, z0),
        (x1, y1, z1),
        (x1, y0, z1),
        (x1, y0, z0),
    ); // right +x
    stl.push_str(&format!("endsolid {name}\n"));
    stl.into_bytes()
}

type SettingPairs<'a> = (&'a [(&'a str, &'a str)], &'a [(&'a str, &'a str)]);

fn export_box_case(
    runner: &OrcaRunner,
    label: &str,
    stl_name: &str,
    stl: &[u8],
    settings: SettingPairs<'_>,
) -> ExportedCase {
    let (settings, array_settings) = settings;
    let profiles = VendorProfiles::load(
        &repo_root().join("OrcaSlicer/resources/profiles"),
        "Creality",
    )
    .unwrap();
    let selection =
        parity::select_printer(&profiles, "Creality", "Creality Ender-3 0.4 nozzle").unwrap();
    let machine = profiles.machine(&selection.printer).unwrap();
    let mut process = profiles.process(&selection.process).unwrap();
    parity::normalize_process_defaults(&machine, &mut process);
    for &(key, value) in settings {
        process.insert(key.into(), json!(value));
    }
    for &(key, value) in array_settings {
        process.insert(key.into(), json!([value]));
    }
    let mut filaments = selection
        .filaments
        .iter()
        .map(|name| profiles.filament(name).unwrap())
        .collect::<Vec<_>>();
    parity::normalize_filament_defaults(&mut filaments);
    let stl_path = runner.work.join(stl_name);
    std::fs::write(&stl_path, stl).unwrap();
    let exported = runner
        .export_case(
            &CaseInputs {
                label,
                machine: &machine,
                process: &process,
                filaments: &filaments,
            },
            &parity::smoke_overrides(),
            &stl_path,
        )
        .unwrap();
    for &(key, value) in settings {
        application::verify_value(&exported.project, key, &json!(value)).unwrap();
    }
    for &(key, value) in array_settings {
        application::verify_value(&exported.project, key, &json!([value])).unwrap();
    }
    exported
}

struct BoxCase<'a> {
    label: &'a str,
    stl_name: &'a str,
    stl: &'a [u8],
    settings: &'a [(&'a str, &'a str)],
    array_settings: &'a [(&'a str, &'a str)],
    expect_support: bool,
}

fn verify_complete_output(runner: &OrcaRunner, case: BoxCase<'_>) {
    let BoxCase {
        label,
        stl_name,
        stl,
        settings,
        array_settings,
        expect_support,
    } = case;
    let exported = export_box_case(runner, label, stl_name, stl, (settings, array_settings));
    let sliced = runner.slice_case(&exported).unwrap();
    let outcome = parity::compare_case(&sliced);
    if expect_support {
        let native = std::str::from_utf8(&sliced.reference).unwrap();
        assert!(
            crate::option_coverage::normal_support_output::has_support_extrusion(native),
            "{label}: reference must contain support extrusions"
        );
    }
    assert_eq!(outcome.status, "PASS", "{label}: {}", outcome.detail);
}

const FLOATING: (&str, &str) = ("independent_support_layer_height", "1");

fn verify_fixture_output(runner: &OrcaRunner, label: &str, fixture: &str, expect_support: bool) {
    let project = std::fs::read(
        repo_root()
            .join("tests/parity/support-continuity")
            .join(fixture),
    )
    .unwrap();
    let project_path = runner.work.join(fixture);
    std::fs::write(&project_path, &project).unwrap();
    let output_dir = runner.work.join("support-continuity").join(fixture);
    std::fs::create_dir_all(&output_dir).unwrap();
    let sliced = runner
        .slice_case(&ExportedCase {
            label: label.to_string(),
            project,
            project_path,
            output_dir,
        })
        .unwrap();
    let native = std::str::from_utf8(&sliced.reference).unwrap();
    if expect_support {
        assert!(
            crate::option_coverage::normal_support_output::has_support_extrusion(native),
            "{label}: reference must contain support extrusions"
        );
    }
    let outcome = parity::compare_case(&sliced);
    assert_eq!(outcome.status, "PASS", "{label}: {}", outcome.detail);
}

#[test]
fn floating_normal_support_independent_layers_preserve_complete_output() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    // Mesh floats above the plate; normal support with an independent
    // layer grid prints below it while the object grid below the mesh is empty.
    verify_fixture_output(
        &runner,
        "support-continuity/floating-indep1",
        "floating-indep1.3mf",
        true,
    );
}

#[test]
fn floating_normal_support_synchronized_layers_preserve_complete_output() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    verify_fixture_output(
        &runner,
        "support-continuity/floating-indep0",
        "floating-indep0.3mf",
        true,
    );
}

#[test]
fn raft_on_plate_preserves_complete_output() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let stl = box_stl(((-5.0, -5.0, 0.0), (5.0, 5.0, 10.0)), "plate_box");
    verify_complete_output(
        &runner,
        BoxCase {
            label: "support-continuity/raft-plate",
            stl_name: "plate_box.stl",
            stl: &stl,
            settings: &[
                ("enable_support", "1"),
                ("support_type", "normal(auto)"),
                ("support_style", "grid"),
                FLOATING,
                ("raft_layers", "3"),
                ("support_top_z_distance", "0.15"),
                ("support_bottom_z_distance", "0.2"),
                ("support_interface_top_layers", "3"),
                ("support_interface_bottom_layers", "-1"),
            ],
            array_settings: &[],
            expect_support: false,
        },
    );
}

fn verify_raft_smooth_tower(runner: &OrcaRunner, label: &str, max_layer_height: &str) {
    let stl = box_stl(((-5.0, -5.0, 0.0), (5.0, 5.0, 10.0)), "plate_box");
    verify_complete_output(
        runner,
        BoxCase {
            label,
            stl_name: "plate_box.stl",
            stl: &stl,
            settings: &[
                ("enable_support", "1"),
                ("support_type", "normal(auto)"),
                ("support_style", "grid"),
                FLOATING,
                ("raft_layers", "3"),
                ("support_top_z_distance", "0.15"),
                ("support_bottom_z_distance", "0.2"),
                ("support_interface_top_layers", "3"),
                ("support_interface_bottom_layers", "-1"),
                ("timelapse_type", "1"),
                ("enable_prime_tower", "1"),
            ],
            array_settings: &[("max_layer_height", max_layer_height)],
            expect_support: false,
        },
    );
}

#[test]
fn raft_smooth_tower_inserted_layers_preserve_complete_output() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    verify_raft_smooth_tower(&runner, "support-continuity/raft28-smooth-tower", "0.28");
}

#[test]
fn raft_smooth_tower_wider_max_layer_height_preserve_complete_output() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    verify_raft_smooth_tower(&runner, "support-continuity/raft36-smooth-tower", "0.36");
}

#[test]
fn raft_type1_smooth_tower_isolated_entries_preserve_complete_output() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    // Two-filament type1 tower with smooth timelapse over the same raft
    // inserts: every inserted entry is planned and must be scheduled.
    verify_fixture_output(
        &runner,
        "support-continuity/raft28-type1-smooth-tower",
        "raft28-type1-smooth-tower.3mf",
        false,
    );
}
