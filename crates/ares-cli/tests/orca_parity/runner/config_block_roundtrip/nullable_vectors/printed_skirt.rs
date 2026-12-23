//! `Print::skirt_flow` (`Print.cpp:3089-3110`): the printed skirt takes the nozzle of the first
//! object's support filament through the grouped map, or the filament ID on other printers.

use serde_json::json;

use crate::{OrcaRunner, runner::native_api_cli::NativeCase};

use super::mixed_nozzle_diameter::input::{Shape, project};

fn compare_skirt(name: &str, project: &[u8], width: &str) {
    let runner = OrcaRunner::from_env()
        .unwrap()
        .expect("Native harness required");
    let case = NativeCase::slice_live(&runner, project, &format!("printed-skirt-{name}-"));
    let block = format!("; FEATURE: Skirt\n; LINE_WIDTH: {width}\n");
    let typed = format!(";TYPE:Skirt\n;WIDTH:{width}\n");
    assert!(
        case.native.contains(&block) || case.native.contains(&typed),
        "Native must print a {width} mm skirt: {:?}",
        case.root
    );
    case.compare(ares_core::GenerationMetadata::default());
}

fn skirt(update: serde_json::Value) -> serde_json::Value {
    let mut base = json!({
        "brim_type": "no_brim",
        "enable_prime_tower": "0",
        "enable_support": "0",
        "initial_layer_line_width": "100%",
        "raft_layers": "0",
        "skirt_height": "1",
        "skirt_loops": "2",
        "skirt_type": "combined",
    });
    base.as_object_mut()
        .unwrap()
        .extend(update.as_object().unwrap().clone());
    base
}

#[test]
fn printed_skirt_uses_the_mapped_support_nozzle() {
    let update = skirt(json!({"support_filament": "2"}));
    let project = project(Shape::Cubes(&[1, 3]), 0.12, update);
    compare_skirt("mapped", &project, "0.6");
}

#[test]
fn printed_skirt_uses_the_support_nozzle_on_other_vendors() {
    let update = skirt(json!({
        "support_filament": "2",
        "printer_model": "Custom Dual",
        "before_layer_change_gcode": "G92 E0",
    }));
    let project = project(Shape::Cubes(&[1, 3]), 0.12, update);
    compare_skirt("other-vendor", &project, "0.6");
}

#[test]
fn skirt_support_filament_zero_uses_the_first_nozzle() {
    let update = skirt(json!({"support_filament": "0"}));
    let project = project(Shape::Cubes(&[1, 3]), 0.12, update);
    compare_skirt("first-nozzle", &project, "0.4");
}

#[test]
fn by_object_per_object_skirt_uses_the_nozzle_of_the_grouped_map() {
    let update = skirt(json!({
        "print_sequence": "by object",
        "skirt_type": "per object",
        "support_filament": "1",
    }));
    let project = project(Shape::Spread, 0.12, update);
    compare_skirt("by-object", &project, "0.6");
}

#[test]
fn draft_shield_uses_the_mapped_support_nozzle() {
    let update = skirt(json!({"support_filament": "2", "draft_shield": "enabled"}));
    let project = project(Shape::Cubes(&[1, 3]), 0.12, update);
    compare_skirt("draft-shield", &project, "0.6");
}
