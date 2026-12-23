//! `PrintConfig.cpp:148-155`: the nozzle of a filament follows `filament_map`. In the default map
//! `1,2,2,2` the third filament prints with the second nozzle, 0.6 mm wide.

use std::fs;

use serde_json::{Value, json};

use crate::{
    OrcaRunner,
    runner::{application, native_api_cli::NativeCase, stages},
};

#[path = "mixed_nozzle_diameter/input.rs"]
pub(super) mod input;
use input::{Shape, project};

/// The complete output must match; `present` are Native lines that show the case is exercised.
fn compare(name: &str, project: &[u8], present: &[&str]) {
    let runner = OrcaRunner::from_env()
        .unwrap()
        .expect("Native harness required");
    let case = NativeCase::slice_live(&runner, project, &format!("mixed-nozzle-{name}-"));
    for line in present {
        assert!(
            case.native.lines().any(|native| native == *line),
            "Native must print {line:?}: {:?}",
            case.root
        );
    }
    case.compare(ares_core::GenerationMetadata::default());
}

/// Both programs must refuse the project with the same message.
fn compare_refusal(project: &[u8], message: &str) {
    let runner = OrcaRunner::from_env()
        .unwrap()
        .expect("Native harness required");
    let root = runner.work_dir();
    let input = root.join("input.3mf");
    let output = root.join("native");
    let gcode = root.join("ares.gcode");
    fs::write(&input, project).unwrap();
    fs::create_dir(&output).unwrap();
    let native = stages::run_live(
        runner.bin(),
        [
            "--slice",
            "0",
            "--outputdir",
            output.to_str().unwrap(),
            input.to_str().unwrap(),
        ]
        .map(str::to_owned),
        stages::Stage::Slice,
        root,
    )
    .unwrap_err()
    .captured
    .unwrap();
    assert_eq!(
        String::from_utf8(native.stderr.clone()).unwrap(),
        format!("{message}\n")
    );
    let ares = application::cli_command()
        .args(["slice", "-o"])
        .arg(&gcode)
        .arg(&input)
        .output()
        .unwrap();
    assert_eq!(ares.status.code(), native.code);
    assert_eq!(ares.stderr, native.stderr);
    assert!(!output.join("plate_1.gcode").exists() && !gcode.exists());
}

fn with(mut base: Value, update: Value) -> Value {
    base.as_object_mut()
        .unwrap()
        .extend(update.as_object().unwrap().clone());
    base
}

fn wide_walls() -> Value {
    json!({"outer_wall_line_width": "110%", "inner_wall_line_width": "110%"})
}

fn supported() -> Value {
    json!({
        "enable_support": "1",
        "support_filament": "3",
        "support_interface_filament": "3",
        "support_line_width": "100%",
        "support_threshold_angle": "50",
    })
}

#[test]
fn infill_uses_the_mapped_nozzle() {
    let project = project(Shape::Cubes(&[1, 3]), 0.12, json!({}));
    compare("infill", &project, &[]);
}

#[test]
fn percentage_wall_widths_use_the_mapped_nozzle() {
    let project = project(Shape::Cubes(&[1, 3]), 0.12, wide_walls());
    compare(
        "walls",
        &project,
        &["; LINE_WIDTH: 0.44", "; LINE_WIDTH: 0.66"],
    );
}

#[test]
fn reversed_nozzles_use_the_mapped_nozzle() {
    let update = with(wide_walls(), json!({"nozzle_diameter": ["0.6", "0.4"]}));
    let project = project(Shape::Cubes(&[1, 3]), 0.12, update);
    compare(
        "reversed",
        &project,
        &["; LINE_WIDTH: 0.44", "; LINE_WIDTH: 0.66"],
    );
}

#[test]
fn combined_infill_height_uses_the_mapped_nozzle() {
    let update = json!({
        "infill_combination": "1",
        "initial_layer_print_height": "0.2",
        "layer_height": "0.2",
    });
    let project = project(Shape::Cubes(&[1, 3]), 0.3, update);
    compare("combined-infill", &project, &["; LAYER_HEIGHT: 0.6"]);
}

#[test]
fn locked_zag_widths_use_the_mapped_nozzle() {
    let update = json!({
        "sparse_infill_pattern": "lockedzag",
        "skin_infill_line_width": "100%",
        "skeleton_infill_line_width": "100%",
    });
    let project = project(Shape::Cubes(&[3]), 0.5, update);
    compare("locked-zag", &project, &["; FEATURE: Sparse infill"]);
}

#[test]
fn interlocking_beams_use_the_mapped_nozzles() {
    let update = json!({
        "interlocking_beam": "1",
        "interlocking_boundary_avoidance": "1",
        "nozzle_diameter": ["0.6", "0.4"],
        "outer_wall_line_width": "105%",
    });
    let project = project(Shape::Joined, 0.3, update);
    compare(
        "interlocking",
        &project,
        &["; LINE_WIDTH: 0.42", "; LINE_WIDTH: 0.63"],
    );
}

#[test]
fn raft_uses_the_mapped_support_nozzle() {
    let update = with(supported(), json!({"raft_layers": "2"}));
    let project = project(Shape::Cubes(&[3]), 0.12, update);
    compare("raft", &project, &["; LINE_WIDTH: 0.6"]);
}

#[test]
fn normal_support_uses_the_mapped_support_nozzle() {
    let update = with(
        supported(),
        json!({"support_type": "normal(auto)", "line_width": "100%", "support_line_width": "0"}),
    );
    let project = project(Shape::Overhang, 0.3, update);
    compare("normal-support", &project, &["; LINE_WIDTH: 0.6"]);
}

#[test]
fn slim_tree_support_uses_the_mapped_support_nozzle() {
    let update = with(supported(), json!({"support_style": "tree_slim"}));
    let project = project(Shape::Overhang, 0.3, update);
    compare("slim-support", &project, &["; LINE_WIDTH: 0.6"]);
}

#[test]
fn automatic_tree_support_width_uses_the_mapped_support_nozzle() {
    let update = with(
        supported(),
        json!({"support_style": "tree_slim", "line_width": "0", "support_line_width": "0"}),
    );
    let project = project(Shape::Overhang, 0.3, update);
    compare("automatic-support", &project, &["; LINE_WIDTH: 0.6"]);
}

#[test]
fn organic_support_uses_the_mapped_support_nozzle() {
    let project = project(Shape::Overhang, 0.3, supported());
    compare("organic-support", &project, &["; LINE_WIDTH: 0.6"]);
}

#[test]
fn organic_tip_validation_accepts_the_mapped_width() {
    let update = with(
        supported(),
        json!({"nozzle_diameter": ["0.6", "0.4"], "tree_support_tip_diameter": "0.5"}),
    );
    let project = project(Shape::Overhang, 0.3, update);
    compare("organic-tip", &project, &["; LINE_WIDTH: 0.4"]);
}

#[test]
fn organic_tip_validation_refuses_the_mapped_width() {
    let update = with(supported(), json!({"tree_support_tip_diameter": "0.5"}));
    let project = project(Shape::Overhang, 0.3, update);
    compare_refusal(
        &project,
        "Organic support tree tip diameter must not be smaller than support material extrusion width.",
    );
}

#[test]
fn bridge_width_validation_uses_the_mapped_nozzle() {
    let update = json!({"bridge_line_width": "60%"});
    let project = project(Shape::Cubes(&[3]), 0.12, update);
    compare("bridge", &project, &[]);
}

#[test]
fn brim_uses_the_nozzle_of_the_grouped_map() {
    let update = json!({"brim_type": "outer_only", "initial_layer_line_width": "100%"});
    let project = project(Shape::Cubes(&[1, 3]), 0.12, update);
    compare(
        "brim",
        &project,
        &["; FEATURE: Brim", "; filament_map = 2,2,1,2"],
    );
}

#[test]
fn by_object_brim_uses_the_nozzle_of_the_grouped_map() {
    let update = json!({
        "brim_type": "outer_only",
        "initial_layer_line_width": "100%",
        "print_sequence": "by object",
    });
    let project = project(Shape::Spread, 0.12, update);
    compare("by-object", &project, &["; FEATURE: Brim"]);
}

#[test]
fn first_tree_support_layer_uses_the_mapped_support_nozzle() {
    let update = with(
        supported(),
        json!({
            "initial_layer_line_width": "100%",
            "support_style": "tree_slim",
            "support_top_z_distance": "0",
        }),
    );
    let project = project(Shape::Overhang, 0.12, update);
    compare("first-support-layer", &project, &["; LINE_WIDTH: 0.6"]);
}

#[test]
fn elephant_foot_compensation_uses_the_mapped_nozzle() {
    let update = json!({"elefant_foot_compensation": "0.3", "initial_layer_line_width": "100%"});
    let project = project(Shape::Ridge, 0.12, update);
    compare("elephant-foot", &project, &[]);
}

#[test]
fn curled_perimeters_use_the_mapped_nozzle() {
    let update = json!({
        "outer_wall_line_width": "110%",
        "overhang_1_4_speed": ["60", "60", "60", "60", "60"],
        "slow_down_layer_time": ["0", "0", "0", "0"],
        "slowdown_for_curled_perimeters": ["1", "1", "1", "1", "1"],
    });
    let project = project(Shape::Overhang, 0.3, update);
    compare("curled", &project, &["G1 F840"]);
}

#[test]
fn ironing_uses_the_mapped_nozzle() {
    let update = json!({"ironing_type": "top", "ironing_inset": "0"});
    let project = project(Shape::Cubes(&[3]), 0.12, update);
    compare("ironing", &project, &["; FEATURE: Ironing"]);
}

#[test]
fn vertical_shells_use_the_mapped_nozzle() {
    let update = json!({
        "brim_type": "no_brim",
        "inner_wall_line_width": "110%",
        "internal_solid_infill_line_width": "100%",
    });
    let project = project(Shape::Stepped, 0.5, update);
    compare("shells", &project, &["; LINE_WIDTH: 0.6"]);
}

fn painted() -> Value {
    with(
        wide_walls(),
        json!({
            "fuzzy_skin": "none",
            "fuzzy_skin_mode": "displacement",
            "fuzzy_skin_noise_type": "ripple",
        }),
    )
}

#[test]
fn painted_fuzzy_skin_and_seams_use_the_mapped_nozzle() {
    let project = project(Shape::Painted, 0.12, painted());
    compare("fuzzy", &project, &["; filament_map = 2,2,1,2"]);
}

#[test]
fn nearest_seam_uses_the_nozzle_of_the_grouped_map() {
    let update = with(painted(), json!({"seam_position": "nearest"}));
    let project = project(Shape::Painted, 0.12, update);
    compare("nearest-seam", &project, &["; filament_map = 2,2,1,2"]);
}

#[test]
fn wall_avoiding_travel_uses_the_nozzle_of_the_grouped_map() {
    let update = with(
        wide_walls(),
        json!({
            "reduce_crossing_wall": "1",
            "reduce_infill_retraction": "0",
            "sparse_infill_pattern": "grid",
        }),
    );
    let project = project(Shape::Cubes(&[1, 3]), 0.3, update);
    compare("travel", &project, &["; filament_map = 2,2,1,2"]);
}

#[test]
fn identity_map_keeps_the_nozzle_of_each_filament() {
    let update = json!({"filament_map": ["1", "2", "1", "1"]});
    let project = project(Shape::Cubes(&[1, 3]), 0.12, update);
    compare("identity-map", &project, &[]);
}

#[test]
fn other_vendor_ignores_the_filament_map() {
    let update = with(
        wide_walls(),
        json!({"printer_model": "Custom Dual", "before_layer_change_gcode": "G92 E0"}),
    );
    let project = project(Shape::Cubes(&[1, 3]), 0.12, update);
    compare("other-vendor", &project, &[";WIDTH:0.44"]);
}
