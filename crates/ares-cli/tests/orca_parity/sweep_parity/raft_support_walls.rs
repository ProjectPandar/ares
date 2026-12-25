//! Raft, support crossing, fan and wall tool cases on the shared STL fixture.

use super::{compare_slice, temp_root};

use std::{ffi::OsString, fs, path::Path};

use serde_json::{Value, json};

use crate::{
    load_settings_cli::preset_files,
    runner::{OrcaRunner, repo_root, seeded_reference_enabled},
};

type Options<'a> = &'a [(&'a str, Value)];

fn fixture(name: &str) -> String {
    repo_root()
        .join("tests/parity/direct-stl-process-compatibility")
        .join(name)
        .to_str()
        .unwrap()
        .to_owned()
}

fn with_options(root: &Path, source: &str, name: &str, options: Options<'_>) -> String {
    let mut settings: Value = serde_json::from_slice(&fs::read(source).unwrap()).unwrap();
    for (key, value) in options {
        settings[*key] = value.clone();
    }
    let path = root.join(name);
    fs::write(&path, serde_json::to_vec(&settings).unwrap()).unwrap();
    path.to_str().unwrap().to_owned()
}

fn compare_models(
    runner: &OrcaRunner,
    root: &Path,
    [machine, process]: [&str; 2],
    filaments: &[String],
    models: &[&str],
) {
    let mut argv = [
        "--debug",
        "0",
        "--slice",
        "0",
        "--arrange",
        "1",
        "--outputdir",
        "out",
        "--load-settings",
        &format!("{machine};{process}"),
        "--load-filaments",
        &filaments.join(";"),
    ]
    .map(OsString::from)
    .to_vec();
    let data = repo_root().join("OrcaSlicer/tests/data");
    argv.extend(models.iter().map(|model| data.join(model).into_os_string()));
    compare_slice(runner, root, &argv);
}

fn compare(prefix: &str, machine: Options<'_>, process: Options<'_>, models: &[&str]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root(prefix);
    let machine = with_options(&root, &fixture("machine.json"), "machine.json", machine);
    let process = with_options(&root, &fixture("process.json"), "process.json", process);
    compare_models(
        &runner,
        &root,
        [&machine, &process],
        &[fixture("filament.json")],
        models,
    );
}

/// `generate_raft_base` offsets and unites plain polygons
/// (`SupportCommon.cpp:475-516`); one unit moves an arc centre.
#[test]
fn raft_base_polygons_keep_native_coordinates() {
    compare(
        "sweep-raft-polygons-",
        &[],
        &[("raft_layers", json!("3"))],
        &["extruder_idler.obj"],
    );
}

/// `first_layer_print_min/max` is the box of the first layer hull
/// (`GCode.cpp:3926-3933`), which the object islands join only with a brim or
/// when nothing else is printed (`Print.cpp:3863-3872,4649-4659`).
#[test]
fn first_layer_print_box_is_the_first_layer_hull() {
    let part = |value: &str| {
        format!("{{int({value}*1000)}}/{{int(({value}*1000-int({value}*1000))*1000000)}}")
    };
    let start = format!(
        "; min {} {} max {} {}\n",
        part("first_layer_print_min[0]"),
        part("first_layer_print_min[1]"),
        part("first_layer_print_max[0]"),
        part("first_layer_print_max[1]"),
    );
    compare(
        "sweep-first-layer-box-",
        &[("machine_start_gcode", json!(start))],
        &[("skirt_distance", json!("0")), ("raft_layers", json!("2"))],
        &["20mm_cube.obj"],
    );
}

/// The cooling buffer sorts and sums fan markers together with the moves
/// (`CoolingBuffer.cpp`), which decides the last digit of slowed feedrates.
#[test]
fn slowed_feedrates_count_fan_markers() {
    compare(
        "sweep-fan-marker-feedrate-",
        &[
            ("extruder_clearance_radius", json!("5")),
            ("extruder_clearance_height_to_rod", json!("200")),
            ("extruder_clearance_height_to_lid", json!("200")),
            ("z_hop", json!(["0.4"])),
        ],
        &[
            ("print_sequence", json!("by object")),
            ("raft_layers", json!("2")),
            ("reduce_crossing_wall", json!("1")),
        ],
        &["extruder_idler.obj", "V.obj"],
    );
}

/// `get_boundary` takes the support layer's own slices and those of the layer
/// below (`AvoidCrossingPerimeters.cpp:1122-1137`), not the paired object layer.
#[test]
fn support_crossing_boundary_uses_support_slices() {
    compare(
        "sweep-support-boundary-",
        &[],
        &[
            ("enable_support", json!("1")),
            ("reduce_crossing_wall", json!("1")),
        ],
        &["extruder_idler.obj"],
    );
}

#[test]
fn tree_support_crossing_boundary_uses_support_slices() {
    compare(
        "sweep-tree-support-boundary-",
        &[],
        &[
            ("enable_support", json!("1")),
            ("support_type", json!("tree(auto)")),
            ("reduce_crossing_wall", json!("1")),
        ],
        &["extruder_idler.obj"],
    );
}

/// A routed travel that collapses to its start writes no XY move, so the layer
/// Z stays pending (`Polyline::append`, `GCode::travel_to`).
#[test]
fn collapsed_support_travel_keeps_layer_z_pending() {
    compare(
        "sweep-collapsed-travel-z-",
        &[("z_hop", json!(["0.4"]))],
        &[
            ("enable_support", json!("1")),
            ("raft_layers", json!("2")),
            ("reduce_crossing_wall", json!("1")),
        ],
        &["extruder_idler.obj", "V.obj"],
    );
}

/// `Polyline3::append` drops a repeated point (`Polyline.cpp:798-812`), which
/// lets the arc fitter keep one arc over a gap fill group.
#[test]
fn gap_fill_groups_drop_repeated_points_before_arcs() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("sweep-gap-fill-repeated-point-");
    let presets = preset_files(&root, "Elegoo", "Elegoo Centauri Carbon 0.4 nozzle");
    let process = with_options(
        &root,
        &presets[1],
        "process-gap-fill.json",
        &[
            ("enable_prime_tower", json!("0")),
            ("detect_narrow_internal_solid_infill", json!("0")),
            ("internal_solid_filament_id", json!("2")),
            ("top_surface_filament_id", json!("2")),
            ("bottom_surface_filament_id", json!("2")),
        ],
    );
    compare_models(
        &runner,
        &root,
        [&presets[0], &process],
        &[presets[2].clone(), presets[2].clone()],
        &["texture_import/two_color_sphere/test_two_color_sphere_textured.obj"],
    );
}

/// Each half of a split wall collection goes to the island of its own first
/// point before seam placement (`GCode.cpp:7212-7248`). Fuzzy skin puts outer
/// starts outside their slice.
#[test]
fn split_wall_halves_choose_their_own_island() {
    if !seeded_reference_enabled() {
        return;
    }
    compare_two_filaments(
        "sweep-split-wall-island-",
        &[
            ("outer_wall_filament_id", json!("2")),
            ("enable_prime_tower", json!("0")),
            ("fuzzy_skin", json!("all")),
            ("fuzzy_skin_noise_type", json!("billow")),
            ("fuzzy_skin_persistence", json!("0.3")),
        ],
        &[],
        "extruder_idler_quads.obj",
    );
}

fn compare_two_filaments(
    prefix: &str,
    process: Options<'_>,
    second_filament: Options<'_>,
    model: &str,
) {
    let runner = OrcaRunner::from_env().unwrap().unwrap();
    let root = temp_root(prefix);
    let process = with_options(&root, &fixture("process.json"), "process.json", process);
    let second = with_options(
        &root,
        &fixture("filament_2.json"),
        "filament-second.json",
        second_filament,
    );
    compare_models(
        &runner,
        &root,
        [&fixture("machine.json"), &process],
        &[fixture("filament_1.json"), second],
        &[model],
    );
}

/// Only an all-inner wall collection takes the inner wall filament
/// (`ToolOrdering.cpp:144-165`), so a soluble one leaves mixed walls overridable.
#[test]
fn soluble_inner_wall_filament_keeps_mixed_walls_overridable() {
    if OrcaRunner::from_env().unwrap().is_none() {
        return;
    }
    compare_two_filaments(
        "sweep-soluble-inner-wall-",
        &[
            ("flush_into_objects", json!("1")),
            ("enable_prime_tower", json!("1")),
            ("inner_wall_filament_id", json!("2")),
            ("sparse_infill_filament_id", json!("2")),
        ],
        &[("filament_soluble", json!(["1"]))],
        "20mm_cube.obj",
    );
}

/// `point_to_gcode` adds the origin before it subtracts the extruder offset
/// (`GCode.cpp:11644-11648`); a route waypoint on half a micron shows the order.
#[test]
fn route_waypoints_subtract_the_extruder_offset_last() {
    compare(
        "sweep-route-extruder-offset-",
        &[("extruder_offset", json!(["0.3x0.1"]))],
        &[("reduce_crossing_wall", json!("1"))],
        &["extruder_idler.obj"],
    );
}

/// Gap fill takes the filament of the surface it fills (`region_filament`,
/// `ToolOrdering.cpp:144-159`), so a soluble bottom surface with gap fill is
/// never used to wipe.
#[test]
fn gap_fill_in_a_soluble_surface_keeps_its_filament() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("sweep-soluble-gap-fill-");
    let process = with_options(
        &root,
        &fixture("process.json"),
        "process.json",
        &[
            ("flush_into_objects", json!("1")),
            ("enable_prime_tower", json!("1")),
            ("sparse_infill_filament_id", json!("3")),
            ("bottom_surface_filament_id", json!("2")),
            ("wall_generator", json!("classic")),
            ("gap_fill_target", json!("everywhere")),
            ("filter_out_gap_fill", json!("0")),
        ],
    );
    let filament = |name: &str, soluble: &str| {
        with_options(
            &root,
            &fixture("filament_2.json"),
            &format!("{name}.json"),
            &[
                ("name", json!(name)),
                ("filament_soluble", json!([soluble])),
            ],
        )
    };
    compare_models(
        &runner,
        &root,
        [&fixture("machine.json"), &process],
        &[
            fixture("filament_1.json"),
            filament("second", "1"),
            filament("third", "0"),
        ],
        &["V.obj"],
    );
}
