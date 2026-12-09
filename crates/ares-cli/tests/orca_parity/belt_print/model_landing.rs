use super::organic_support::{matches_reference, native_slice, project, reference};
use super::{rewrite_project, run_ares};
use serde_json::{Map, Value, json};
use std::fs;

#[path = "model_landing/hybrid_angles.rs"]
mod hybrid_angles;
#[path = "model_landing/organic.rs"]
mod organic;
#[path = "model_landing/painted.rs"]
mod painted;

const SHELF: &[u8] = include_bytes!("../../../../../tests/parity/belt-tree-support/slim-shelf.3mf");

#[tokio::test]
async fn slim_tree_can_land_on_a_model_shelf_without_losing_belt_support() {
    let Some(runner) = reference() else { return };
    let root = runner.work_dir();
    let model = root.join("slim-model-landing");
    let plate = root.join("slim-plate-only");
    let model_project = project(SHELF, &[("support_on_build_plate_only", "0")], false);
    let native_model = native_slice(&runner, &model, &model_project);
    let native_plate = native_slice(&runner, &plate, SHELF);
    let (over_shelf, right_wing) = landing_motion(&native_model);
    let (plate_over_shelf, plate_right_wing) = landing_motion(&native_plate);
    assert!(
        over_shelf,
        "Native did not print a shelf interface: {model:?}"
    );
    assert!(
        !plate_over_shelf,
        "plate-only Native printed a shelf interface: {plate:?}"
    );
    assert!(
        right_wing && plate_right_wing,
        "missing Native belt support: {root:?}"
    );
    matches_reference(&native_model, &model, &model_project).await;
    matches_reference(&native_plate, &plate, SHELF).await;
}

#[tokio::test]
async fn hybrid_tree_can_land_on_a_model_shelf_without_losing_belt_support() {
    let Some(runner) = reference() else { return };
    let root = runner.work_dir();
    let model = root.join("hybrid-model-landing");
    let plate = root.join("hybrid-plate-only");
    let model_project = hybrid_shelf("0", "1");
    let plate_project = hybrid_shelf("1", "1");
    let native_model = native_slice(&runner, &model, &model_project);
    let native_plate = native_slice(&runner, &plate, &plate_project);
    assert_eq!(landing_motion(&native_model), (true, true), "{model:?}");
    assert_eq!(landing_motion(&native_plate), (false, true), "{plate:?}");
    matches_reference(&native_model, &model, &model_project).await;
}

#[tokio::test]
async fn plate_only_hybrid_tree_prints_belt_support_without_landing_on_the_shelf() {
    let Some(runner) = reference() else { return };
    let work = runner.work_dir().join("hybrid-plate-only");
    let input = hybrid_shelf("1", "1");
    let native = native_slice(&runner, &work, &input);
    assert_eq!(landing_motion(&native), (false, true), "{work:?}");
    matches_reference(&native, &work, &input).await;
}

#[tokio::test]
async fn disabled_hybrid_tree_leaves_the_belt_shelf_without_support() {
    let Some(runner) = reference() else { return };
    let work = runner.work_dir().join("hybrid-support-off");
    let input = hybrid_shelf("0", "0");
    let native = native_slice(&runner, &work, &input);
    assert_no_support(&native);
    matches_reference(&native, &work, &input).await;
}

#[tokio::test]
async fn hybrid_lands_on_the_belt_shelf_with_an_unused_second_filament_slot() {
    let Some(runner) = reference() else { return };
    let root = runner.work_dir();
    let model = root.join("hybrid-model-two-slots");
    let plate = root.join("hybrid-plate-two-slots");
    let input = hybrid_shelf_two_slots("0", "1");
    let native = native_slice(&runner, &model, &input);
    let native_plate = native_slice(&runner, &plate, &hybrid_shelf_two_slots("1", "1"));
    assert_eq!(landing_motion(&native), (true, true), "{model:?}");
    assert_eq!(landing_motion(&native_plate), (false, true), "{plate:?}");
    assert_first_filament_only(&native);
    matches_reference(&native, &model, &input).await;
}

#[tokio::test]
async fn plate_only_hybrid_prints_belt_support_with_an_unused_second_filament_slot() {
    let Some(runner) = reference() else { return };
    let work = runner.work_dir().join("hybrid-plate-two-slots");
    let input = hybrid_shelf_two_slots("1", "1");
    let native = native_slice(&runner, &work, &input);
    assert_eq!(landing_motion(&native), (false, true), "{work:?}");
    assert_first_filament_only(&native);
    matches_reference(&native, &work, &input).await;
}

#[tokio::test]
async fn disabled_hybrid_leaves_the_two_slot_belt_shelf_without_support() {
    let Some(runner) = reference() else { return };
    let work = runner.work_dir().join("hybrid-off-two-slots");
    let input = hybrid_shelf_two_slots("0", "0");
    let native = native_slice(&runner, &work, &input);
    assert_no_support(&native);
    assert_first_filament_only(&native);
    matches_reference(&native, &work, &input).await;
}

#[test]
fn hybrid_belt_model_landing_rejects_a_second_used_filament() {
    let root = crate::artifacts::root_from_env().unwrap();
    let input = hybrid_shelf_two_slots("0", "1");
    for setting in ["solid_infill_filament", "support_interface_filament"] {
        assert_support_rejected(&root, setting, &project(&input, &[(setting, "2")], false));
    }
}

fn assert_support_rejected(root: &std::path::Path, scenario: &str, input: &[u8]) {
    let work = tempfile::Builder::new()
        .prefix(scenario)
        .tempdir_in(root)
        .unwrap()
        .keep();
    fs::create_dir(work.join("out")).unwrap();
    fs::write(work.join("input.3mf"), input).unwrap();
    let result = run_ares(&work);
    let stderr = String::from_utf8_lossy(&result.stderr);
    assert!(!result.status.success(), "{work:?}");
    assert!(
        stderr.contains("belt_printer: support"),
        "{work:?}: {stderr}"
    );
    assert!(
        fs::read_dir(work.join("out")).unwrap().next().is_none(),
        "{work:?}"
    );
}

fn assert_no_support(gcode: &str) {
    assert!(
        !gcode
            .lines()
            .any(|line| matches!(line, ";TYPE:Support" | ";TYPE:Support interface")),
        "Native printed support with support disabled"
    );
}

fn assert_first_filament_only(gcode: &str) {
    let (motion, metadata) = gcode.split_once("; CONFIG_BLOCK_START").unwrap();
    let tools: Vec<_> = motion
        .lines()
        .filter_map(|line| {
            line.split_whitespace()
                .next()?
                .strip_prefix('T')?
                .parse::<u32>()
                .ok()
        })
        .collect();
    assert!(
        !tools.is_empty() && tools.iter().all(|&tool| tool == 0),
        "{tools:?}"
    );
    let lengths: Vec<f64> = metadata
        .lines()
        .find_map(|line| line.strip_prefix("; filament used [mm] = "))
        .unwrap()
        .split(',')
        .map(|length| length.trim().parse().unwrap())
        .collect();
    assert!(
        matches!(lengths.as_slice(), [first, 0.0] if *first > 0.0),
        "{lengths:?}"
    );
}

fn hybrid_shelf_two_slots(plate_only: &str, enable_support: &str) -> Vec<u8> {
    rewrite_project(&hybrid_shelf(plate_only, enable_support), |name, bytes| {
        if name != "Metadata/project_settings.config" {
            return bytes;
        }
        let mut config: Map<String, Value> = serde_json::from_slice(&bytes).unwrap();
        for (key, value) in &mut config {
            if key.starts_with("filament_")
                && let Some([only]) = value.as_array().map(Vec::as_slice)
            {
                *value = json!([only, only]);
            }
        }
        config["filament_colour"][1] = json!("#0000FF");
        config["inherits_group"]
            .as_array_mut()
            .unwrap()
            .push(json!(""));
        config["flush_volumes_matrix"] = json!(["0", "280", "280", "0"]);
        config["flush_volumes_vector"] = json!(vec!["140"; 4]);
        serde_json::to_vec(&config).unwrap()
    })
}

fn hybrid_shelf(plate_only: &str, enable_support: &str) -> Vec<u8> {
    project(
        SHELF,
        &[
            ("support_style", "tree_hybrid"),
            ("support_on_build_plate_only", plate_only),
            ("enable_support", enable_support),
        ],
        false,
    )
}

fn landing_motion(gcode: &str) -> (bool, bool) {
    let motion = support_motion(gcode);
    (motion.shelf, motion.right)
}

#[derive(Default, Debug)]
struct SupportMotion {
    shelf: bool,
    right: bool,
    base_moves: usize,
    interface_moves: usize,
}

fn support_motion(gcode: &str) -> SupportMotion {
    support_motion_in(gcode, |_| true)
}

fn support_motion_in(gcode: &str, includes_x: impl Fn(f64) -> bool) -> SupportMotion {
    support_motion_at(gcode, includes_x, 0.0)
}

fn support_motion_at(
    gcode: &str,
    includes_x: impl Fn(f64) -> bool,
    offset_x: f64,
) -> SupportMotion {
    let mut xy = [0.0; 2];
    let mut role = "";
    let mut relative_e = false;
    let mut relative_xyz = false;
    let mut motion = SupportMotion::default();
    // GCode/MachineFrameTransform.cpp:20–57: Y is twice the model height
    // on this 30° X belt. Reversed X puts the shelf on the larger-X side.
    let on_shelf =
        |[x, y]: [f64; 2]| x > 115.0 + offset_x && x < 125.0 + offset_x && (6.0..8.0).contains(&y);
    for line in gcode
        .lines()
        .take_while(|line| *line != "; CONFIG_BLOCK_START")
    {
        if let Some(next_role) = line.strip_prefix(";TYPE:") {
            role = next_role;
        }
        let mut words = line.split(';').next().unwrap().split_ascii_whitespace();
        let Some(command) = words.next() else {
            continue;
        };
        match command {
            "M82" => relative_e = false,
            "M83" => relative_e = true,
            "G90" => relative_xyz = false,
            "G91" => relative_xyz = true,
            "G0" | "G1" | "G92" => {
                let start = xy;
                let extrudes = apply_move(words, &mut xy, relative_xyz && command != "G92");
                if command == "G92"
                    || !relative_e
                    || !extrudes
                    || start == xy
                    || !includes_x(start[0])
                    || !includes_x(xy[0])
                {
                    continue;
                }
                if role == "Support interface" {
                    motion.interface_moves += 1;
                    motion.shelf |= [start, xy].into_iter().all(on_shelf);
                } else if role == "Support" {
                    motion.base_moves += 1;
                    motion.right |= [start, xy]
                        .into_iter()
                        .all(|[x, _]| x > 92.0 + offset_x && x < 105.0 + offset_x);
                }
            }
            _ => {}
        }
    }
    motion
}

fn apply_move<'a>(words: impl Iterator<Item = &'a str>, xy: &mut [f64; 2], relative: bool) -> bool {
    let mut extrudes = false;
    for word in words {
        let (key, value) = word.split_at(1);
        if key == "E" {
            extrudes = value.parse::<f64>().is_ok_and(|e| e > 0.0);
        } else if let Some(axis) = ["X", "Y"].iter().position(|&axis| axis == key) {
            let value = value.parse::<f64>().unwrap();
            xy[axis] = if relative { xy[axis] + value } else { value };
        }
    }
    extrudes
}
