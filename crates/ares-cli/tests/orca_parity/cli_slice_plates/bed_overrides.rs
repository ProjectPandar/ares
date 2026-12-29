use std::{ffi::OsString, fs, path::Path};

use serde_json::{Value, json};

use super::super::{
    cli_no_check::{inventory, run},
    export_3mf_sliced_rejection::rewrite_project,
};
use super::{compare, outputs};
use crate::runner::{OrcaRunner, repo_root};

type Edit<'a> = &'a dyn Fn(&str, &str) -> String;

const MK4: &str = "tests/parity/adaptive-cubic-bodies/mk4-stock.3mf";
const X1C: &str = "tests/parity/adaptive-cubic-bodies/x1c-stock.3mf";
const TWO_COLORS: &str = "tests/parity/interface-shells/two-region-prism.3mf";
const TWO_OBJECTS: &str = "tests/parity/by-object-wipe-tower/enabled-two-objects.3mf";
const AREA: &str = "--printable-area";
const HEIGHT: &str = "--printable-height";
const EXCLUDE: &str = "--bed-exclude-area";
const LARGER: &str = "0x0,375x0,375x315,0x315";
const SMALLER: &str = "0x0,220x0,220x190,0x190";
const CORNER: &str = "0x0,27x0,27x42,0x42";

#[test]
fn changed_exclusion_moves_the_saved_model_and_inactive_tower() {
    single(X1C, "1", &[EXCLUDE, CORNER]);
}

#[test]
fn larger_area_preserves_the_offset_from_the_plate_center() {
    single(MK4, "1", &[AREA, LARGER]);
}

#[test]
fn same_exclusion_keeps_the_original_pose() {
    single(X1C, "0", &[EXCLUDE, "0x0,18x0,18x28,0x28"]);
}

#[test]
fn moving_only_the_printable_origin_keeps_the_original_pose() {
    single(MK4, "1", &[AREA, "10x15,260x15,260x225,10x225"]);
}

#[test]
fn smaller_area_uses_the_retained_exclusion() {
    single(X1C, "0", &[AREA, SMALLER]);
}

/// The model and its wipe tower stand outside the new bed until the plate is centered on it.
#[test]
fn a_two_color_plate_moves_with_its_tower_onto_a_smaller_bed() {
    single(TWO_COLORS, "1", &[AREA, "0x0,100x0,100x100,0x100"]);
}

/// The second object stands beside the saved bed: only the first one moves to the new center.
#[test]
fn an_object_beside_the_saved_bed_stays_on_a_larger_bed() {
    let beside = |name: &str, text: &str| match name {
        "3D/3dmodel.model" => {
            let moved = text.replace(" 200 200 5\"", " 290 60 5\"");
            assert_ne!(moved, text);
            moved
        }
        _ => text.to_owned(),
    };
    let options = [AREA, "0x0,400x0,400x400,0x400"];
    verify(TWO_OBJECTS, "1", &options, FIRST, Some(&beside));
}

#[test]
fn shrinking_and_changing_the_exclusion_centers_the_bounds() {
    single(MK4, "1", &[AREA, SMALLER, EXCLUDE, CORNER]);
}

#[test]
fn growth_precedes_an_exclusion_change() {
    single(MK4, "0", &[AREA, LARGER, EXCLUDE, CORNER]);
}

#[test]
fn decreasing_height_precedes_xy_growth() {
    single(MK4, "1", &[AREA, LARGER, EXCLUDE, CORNER, HEIGHT, "200"]);
}

#[test]
fn increasing_height_alone_preserves_placement() {
    single(X1C, "1", &[HEIGHT, "260"]);
}

#[test]
fn decreasing_height_logs_even_when_the_model_is_centered() {
    single(MK4, "1", &[HEIGHT, "200"]);
}

#[test]
fn truncated_extents_and_offset_origin_use_the_current_bounding_box() {
    single(X1C, "1", &[AREA, "267.9x15,267.9x271.8,10x271.8,10x15"]);
}

#[test]
fn a_wide_exclusion_falls_back_on_one_axis() {
    single(MK4, "0", &[EXCLUDE, "0x0,210x0,210x20,0x20"]);
}

#[test]
fn disabled_arrangement_still_translates() {
    single(X1C, "1", &[EXCLUDE, CORNER, "--arrange", "0"]);
}

#[test]
fn forced_arrangement_follows_translation() {
    single(X1C, "1", &[EXCLUDE, CORNER, "--arrange", "1"]);
}

#[test]
fn reduced_dimensions_respect_the_log_destination() {
    single(MK4, "1", &[AREA, SMALLER, "--logfile", "bed.log"]);
}

#[test]
fn fatal_only_suppresses_the_reduced_size_log() {
    single(MK4, "1", &[AREA, SMALLER, "--debug", "0"]);
}

#[test]
fn saved_extent_uses_all_corners_in_either_order() {
    edited(
        "printable_area",
        json!(["250x0", "250x210", "0x210", "0x0"]),
        &[AREA, LARGER],
    );
}

#[test]
fn a_zero_saved_width_uses_only_the_new_width() {
    edited(
        "printable_area",
        json!(["0x0", "0x0", "0x210", "0x210"]),
        &[AREA, LARGER],
    );
}

#[test]
fn a_short_saved_area_uses_both_new_extents() {
    edited(
        "printable_area",
        json!(["0x0", "250x0", "250x210"]),
        &[AREA, LARGER],
    );
}

#[test]
fn an_absent_area_is_created_with_the_native_default() {
    edited("printable_area", Value::Null, &[AREA, LARGER]);
}

#[test]
fn an_absent_height_uses_the_current_height_in_the_reduction_log() {
    edited("printable_height", Value::Null, &[AREA, SMALLER]);
}

const TWO_PLATES: &str = "tests/parity/custom-gcode-overview/two-plates.3mf";
const BOTH: &[&str] = &["plate_1.gcode", "plate_2.gcode"];
const FIRST: &[&str] = &["plate_1.gcode"];
const SECOND: &[&str] = &["plate_2.gcode"];
const GROW_GRID: &str = "0x0,330x0,330x330,0x330";
const SHRINK_GRID: &str = "0x0,180x0,180x190,0x190";

#[test]
fn unchanged_grid_preserves_the_short_tower_vectors() {
    grid("0", &[], BOTH);
}

#[test]
fn offset_origin_preserves_both_world_positions() {
    grid("0", &[AREA, "10x15,230x15,230x235,10x235"], BOTH);
}

#[test]
fn larger_grid_moves_the_second_plate_origin() {
    grid("0", &[AREA, GROW_GRID], BOTH);
}

#[test]
fn larger_grid_keeps_the_selected_second_plate() {
    grid("2", &[AREA, GROW_GRID], SECOND);
}

#[test]
fn larger_grid_uses_the_first_local_shift_for_both_anchors() {
    grid("1", &[AREA, GROW_GRID], FIRST);
}

#[test]
fn growth_precedes_exclusion_on_both_plates() {
    grid("0", &[AREA, GROW_GRID, EXCLUDE, CORNER], BOTH);
}

#[test]
fn smaller_grid_centers_both_plates() {
    grid("0", &[AREA, SHRINK_GRID], BOTH);
}

#[test]
fn smaller_grid_preserves_the_empty_first_slot() {
    grid("2", &[AREA, SHRINK_GRID], SECOND);
}

#[test]
fn smaller_grid_uses_the_new_exclusion_on_each_plate() {
    grid("0", &[AREA, SHRINK_GRID, EXCLUDE, CORNER], BOTH);
}

#[test]
fn exclusion_extends_short_anchors_from_the_shifted_first_slot() {
    grid("0", &[EXCLUDE, CORNER], BOTH);
}

#[test]
fn exclusion_measures_an_empty_second_slot() {
    grid("1", &[EXCLUDE, CORNER], FIRST);
}

#[test]
fn exclusion_measures_an_empty_first_slot() {
    grid("2", &[EXCLUDE, CORNER], SECOND);
}

#[test]
fn reduced_height_moves_the_unloaded_anchor() {
    grid("1", &[HEIGHT, "200"], FIRST);
}

#[test]
fn increased_height_preserves_the_unloaded_anchor() {
    grid("1", &[HEIGHT, "300"], FIRST);
}

#[test]
fn disabled_packing_keeps_the_selected_grid_shift() {
    grid("1", &[EXCLUDE, CORNER, "--arrange", "0"], FIRST);
}

#[test]
fn forced_packing_combines_the_translated_plates() {
    grid("0", &[AREA, GROW_GRID, "--arrange", "1"], FIRST);
}

fn grid(selector: &str, options: &[&str], plates: &[&str]) {
    verify(TWO_PLATES, selector, options, plates, None);
}

fn single(source: &str, selector: &str, options: &[&str]) {
    verify(source, selector, options, &["plate_1.gcode"], None);
}

fn edited(key: &str, value: Value, options: &[&str]) {
    let edit = |name: &str, text: &str| {
        if name != "Metadata/project_settings.config" {
            return text.to_owned();
        }
        let mut config: Value = serde_json::from_str(text).unwrap();
        if value.is_null() {
            config.as_object_mut().unwrap().remove(key).unwrap();
        } else {
            config[key] = value.clone();
        }
        config.to_string()
    };
    verify(MK4, "1", options, FIRST, Some(&edit));
}

fn verify(source: &str, selector: &str, options: &[&str], plates: &[&str], edit: Option<Edit>) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("bed-overrides");
    let saved = root.join("saved.3mf");
    let export = [
        OsString::from("--export-3mf"),
        saved.clone().into_os_string(),
        repo_root().join(source).into_os_string(),
    ];
    let result = run(runner.bin(), &root, "resave", &export);
    assert!(result.status.success(), "{root:?}: {result:?}");
    let input = if let Some(edit) = edit {
        let bytes = rewrite_project(&fs::read(saved).unwrap(), edit);
        let path = root.join("edited.3mf");
        fs::write(&path, bytes).unwrap();
        path
    } else {
        saved
    };
    let mut argv: Vec<_> = ["--slice", selector, "--outputdir", "out"]
        .into_iter()
        .chain(options.iter().copied())
        .map(OsString::from)
        .collect();
    argv.push(input.into_os_string());
    fs::write(root.join("argv.json"), serde_json::to_vec(&argv).unwrap()).unwrap();
    let native = run(runner.bin(), &root, "native", &argv);
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    assert!(native.status.success(), "{root:?}: {native:?}");
    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    assert_eq!(ares.stdout, native.stdout, "{root:?}");
    assert_eq!(ares.stderr, native.stderr, "{root:?}");
    let expected = root.join("native/cwd");
    let actual = root.join("ares/cwd");
    let files = inventory(&expected);
    assert_eq!(inventory(&actual), files, "{root:?}");
    for path in files.iter().filter(|name| name.ends_with(".log")) {
        assert_eq!(
            fs::read_to_string(actual.join(path)).unwrap(),
            fs::read_to_string(expected.join(path)).unwrap(),
            "{path} in {root:?}"
        );
    }
    compare(
        &outputs(&expected, true, plates),
        &outputs(&actual, true, plates),
        false,
        &root,
    );
}
