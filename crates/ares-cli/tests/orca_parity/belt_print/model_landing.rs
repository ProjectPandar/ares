use super::organic_support::{matches_reference, native_slice, project, reference};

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
    assert!(
        !native
            .lines()
            .any(|line| matches!(line, ";TYPE:Support" | ";TYPE:Support interface")),
        "Native printed support with support disabled: {work:?}"
    );
    matches_reference(&native, &work, &input).await;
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
    let mut xy = [0.0; 2];
    let mut role = "";
    let mut relative_e = false;
    let mut relative_xyz = false;
    let mut shelf = false;
    let mut right = false;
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
                if command == "G92" || !relative_e || !extrudes || start == xy {
                    continue;
                }
                // GCode/MachineFrameTransform.cpp:20–57: Y is twice the model
                // height on this 30° X belt. Reverse X puts the 3 mm shelf on
                // the larger-X side and the wing with no shelf on the other.
                if role == "Support interface" {
                    shelf |= [start, xy]
                        .into_iter()
                        .all(|[x, y]| x > 115.0 && x < 125.0 && (6.0..8.0).contains(&y));
                } else if role == "Support" {
                    right |= [start, xy].into_iter().all(|[x, _]| x > 92.0 && x < 105.0);
                }
            }
            _ => {}
        }
    }
    (shelf, right)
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
