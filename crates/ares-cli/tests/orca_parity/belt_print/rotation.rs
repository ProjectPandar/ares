use serde_json::{Value, json};

const STANDARD: &[u8] = include_bytes!("../../../../../tests/parity/belt-placement/across.3mf");
const STOCK: &[u8] = include_bytes!("../../../../../tests/parity/belt-placement/across-stock.3mf");

#[test]
fn slices_standard_belt_at_zero_degrees_about_x() {
    compare("standard-x-zero", STANDARD, "x", "0");
}

#[test]
fn slices_standard_belt_at_zero_degrees_about_y() {
    compare("standard-y-zero", STANDARD, "y", "0");
}

#[test]
fn slices_stock_belt_at_zero_degrees_about_x() {
    compare("stock-x-zero", STOCK, "x", "0");
}

#[test]
fn slices_stock_belt_at_zero_degrees_about_y() {
    compare("stock-y-zero", STOCK, "y", "0");
}

#[test]
fn slices_standard_belt_without_rotation_and_preserves_configured_angle() {
    compare("standard-no-rotation", STANDARD, "none", "45");
}

#[test]
fn slices_stock_belt_without_rotation_and_preserves_configured_angle() {
    compare("stock-no-rotation", STOCK, "none", "45");
}

#[test]
fn slices_standard_belt_with_in_plane_z_rotation() {
    compare("standard-z-spin", STANDARD, "z", "45");
}

#[test]
fn slices_stock_belt_with_in_plane_z_rotation() {
    compare("stock-z-spin", STOCK, "z", "45");
}

#[test]
fn preserves_standard_belt_slicing_at_forty_five_degrees() {
    compare("standard-x-tilted", STANDARD, "x", "45");
}

#[test]
fn preserves_stock_belt_slicing_at_forty_five_degrees() {
    compare("stock-x-tilted", STOCK, "x", "45");
}

#[test]
fn slices_standard_belt_at_half_turn_about_x() {
    compare("standard-x-half-turn", STANDARD, "x", "180");
}

#[test]
fn slices_standard_belt_at_negative_half_turn_about_x() {
    compare("standard-x-negative-half-turn", STANDARD, "x", "-180");
}

#[test]
fn slices_standard_belt_at_half_turn_about_y() {
    compare("standard-y-half-turn", STANDARD, "y", "180");
}

#[test]
fn belt_single_filament_config_block_matches_native() {
    let input = super::rewrite_project(STANDARD, |member, bytes| {
        if member != "Metadata/project_settings.config" {
            return bytes;
        }
        let mut config: Value = serde_json::from_slice(&bytes).unwrap();
        config["belt_slice_rotation"] = json!("x");
        config["belt_slice_rotation_angle"] = json!("45");
        serde_json::to_vec(&config).unwrap()
    });
    super::compare_project_with_checks(
        "standard-x45-config-block",
        input,
        |_| {},
        |actual| {
            let text = std::str::from_utf8(actual).unwrap();
            assert!(text.contains("; filament_retract_length_nc = 10\n"));
            assert!(!text.contains("pellet_flow_coefficient"));
            assert!(!text.contains("compatible_process_expression_group"));
        },
    );
}

fn compare(name: &str, source: &[u8], axis: &str, angle: &str) {
    let input = super::rewrite_project(source, |member, bytes| {
        if member != "Metadata/project_settings.config" {
            return bytes;
        }
        let mut config: Value = serde_json::from_slice(&bytes).unwrap();
        config["belt_slice_rotation"] = json!(axis);
        config["belt_slice_rotation_angle"] = json!(angle);
        serde_json::to_vec(&config).unwrap()
    });
    super::compare_project_with_native(name, input, |native| {
        let (body, _) = native.split_once("; CONFIG_BLOCK_START\n").unwrap();
        assert!(body.contains(&format!(
            "; belt_slice_rotation = {axis}\n; belt_slice_rotation_angle = {angle}.0\n"
        )));
        let (_, executable) = body.split_once("; EXECUTABLE_BLOCK_START\n").unwrap();
        let mut outer_wall = false;
        assert!(executable.lines().any(|line| {
            if let Some(role) = line.strip_prefix(";TYPE:") {
                outer_wall = role == "Outer wall";
            }
            outer_wall && super::multi_filament::extrudes(line)
        }));
    });
}
