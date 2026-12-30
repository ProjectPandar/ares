use std::fs;

use ares_core::{ConfigOverrides, GenerationMetadata, SliceError, SlicerContext};
use serde_json::{Map, Value, json};

use super::{ARGS, OrcaRunner, result_code, run_ares, stages, write_input};
use crate::runner::native_api_cli::NativeCase;

const COPIES: &[u8] = include_bytes!("../../../../../../tests/parity/belt-placement/across.3mf");
pub(super) const DISTINCT: &[u8] =
    include_bytes!("../../../../../../tests/parity/belt-placement/by-object.3mf");
const INDEPENDENT_PARTS_FIRST: &[u8] =
    include_bytes!("../../../../../../tests/parity/belt-placement/independent-parts-first.3mf");
const INDEPENDENT_PARTS_BOTH: &[u8] =
    include_bytes!("../../../../../../tests/parity/belt-placement/independent-parts-both.3mf");
const INDEPENDENT_PARTS_ALIGNED: &[u8] =
    include_bytes!("../../../../../../tests/parity/belt-placement/independent-parts-aligned.3mf");
const CANTILEVER: &[u8] =
    include_bytes!("../../../../../../tests/parity/belt-tree-support/hybrid-cantilever.3mf");
const SINGLE_TWO_SLOTS: &[u8] = include_bytes!(
    "../../../../../../tests/parity/belt-placement/ir3-v2-single-part-two-slots.3mf"
);
// IdeaFormer IR3 V2 0.4 machine and 0.20 mm Standard process overrides.
const STOCK: &str =
    include_str!("../../../../../../tests/parity/belt-placement/ir3-v2-sequential-settings.json");

#[path = "sequential/helpers.rs"]
mod helpers;
#[path = "sequential/multi_filament.rs"]
mod multi_filament;
use helpers::{compare, compare_arranged, compare_custom_gcode, support_project};

#[test]
fn prints_belt_copies_sequentially_at_their_own_layer_heights() {
    compare("belt-sequential-copies-", COPIES, false);
}

#[test]
fn prints_distinct_belt_models_sequentially() {
    compare("belt-sequential-distinct-", DISTINCT, false);
}

#[test]
fn prints_by_object_belt_models_with_an_unused_configured_slot() {
    let input = with_settings(DISTINCT, |config| {
        super::super::multi_filament::configure_filaments(config, 2);
        config.insert("print_sequence".into(), json!("by object"));
    });
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("belt sequential printing requires Native OrcaSlicer");
        return;
    };
    NativeCase::slice_live(&runner, &input, "belt-sequential-unused-slot-")
        .compare(GenerationMetadata::default());
}

#[test]
fn by_object_belt_brim_second_object_reopens_the_fan_band() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped(
            "belt By-object fan band printing requires Native OrcaSlicer",
        );
        return;
    };
    for (label, project) in [
        ("independent-parts-first", INDEPENDENT_PARTS_FIRST),
        ("independent-parts-both", INDEPENDENT_PARTS_BOTH),
        ("independent-parts-aligned", INDEPENDENT_PARTS_ALIGNED),
    ] {
        let input = with_settings(&duplicate_belt_item(project), |config| {
            config.insert("print_sequence".into(), json!("by object"));
            config.insert("extruder_clearance_radius".into(), json!("1"));
            config.insert("extruder_clearance_max_radius".into(), json!("1"));
            config.insert("extruder_clearance_height_to_rod".into(), json!("300"));
            config.insert("extruder_clearance_height_to_lid".into(), json!("300"));
            config.insert("enable_prime_tower".into(), json!("1"));
            config.insert("skirt_loops".into(), json!("2"));
            config.insert("brim_type".into(), json!("outer_only"));
            config.insert("brim_width".into(), json!("3"));
        });
        compare_arranged(
            &runner,
            &format!("belt-band-second-object-{label}-"),
            &input,
        );
    }
}

#[test]
fn prints_by_object_belt_models_with_an_active_brim() {
    let input = with_settings(DISTINCT, |config| {
        config.insert("print_sequence".into(), json!("by object"));
        config.insert("brim_type".into(), json!("outer_only"));
        config.insert("brim_width".into(), json!("2"));
        config.insert("brim_object_gap".into(), json!("0"));
    });
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped(
            "belt By-object active-brim printing requires Native OrcaSlicer",
        );
        return;
    };
    NativeCase::slice_live(&runner, &input, "belt-sequential-active-brim-")
        .compare(GenerationMetadata::default());
}

#[test]
fn prints_by_object_belt_models_with_spiral_mode() {
    let input = with_settings(DISTINCT, |config| {
        config.insert("print_sequence".into(), json!("by object"));
        config.insert("spiral_mode".into(), json!("1"));
        config.insert("enable_support".into(), json!("0"));
        config.insert("brim_type".into(), json!("no_brim"));
        config.insert("brim_width".into(), json!("0"));
    });
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped(
            "belt By-object spiral-mode printing requires Native OrcaSlicer",
        );
        return;
    };
    NativeCase::slice_live(&runner, &input, "belt-sequential-spiral-")
        .compare(GenerationMetadata::default());
}

#[test]
fn prints_by_object_belt_models_with_pause_gcode() {
    compare_custom_gcode("by object", "pause", "belt-sequential-pause-");
}

#[test]
fn prints_by_object_belt_models_with_custom_gcode() {
    compare_custom_gcode("by object", "custom", "belt-sequential-custom-");
}

#[test]
fn prints_by_object_belt_models_with_color_change_gcode() {
    compare_custom_gcode("by object", "color", "belt-sequential-color-");
}

#[test]
fn prints_by_layer_belt_models_with_pause_gcode() {
    compare_custom_gcode("by layer", "pause", "belt-layer-pause-");
}

#[test]
fn prints_by_layer_belt_models_with_custom_gcode() {
    compare_custom_gcode("by layer", "custom", "belt-layer-custom-");
}

#[test]
fn prints_by_layer_belt_models_with_color_change_gcode() {
    compare_custom_gcode("by layer", "color", "belt-layer-color-");
}

#[test]
fn prints_by_object_belt_models_without_custom_gcode() {
    let input = with_settings(DISTINCT, |config| {
        config.insert("print_sequence".into(), json!("by object"));
    });
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped(
            "belt By-object custom G-code control requires Native OrcaSlicer",
        );
        return;
    };
    NativeCase::slice_live(&runner, &input, "belt-sequential-no-custom-")
        .compare(GenerationMetadata::default());
}

#[test]
fn prints_by_layer_belt_models_without_custom_gcode() {
    let input = with_settings(DISTINCT, |config| {
        config.insert("print_sequence".into(), json!("by layer"));
    });
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped(
            "belt By-layer custom G-code control requires Native OrcaSlicer",
        );
        return;
    };
    NativeCase::slice_live(&runner, &input, "belt-layer-no-custom-")
        .compare(GenerationMetadata::default());
}

#[test]
fn prints_by_object_belt_models_with_generated_support() {
    let input = support_project("by object");
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped(
            "belt By-object support printing requires Native OrcaSlicer",
        );
        return;
    };
    NativeCase::slice_live(&runner, &input, "belt-sequential-support-")
        .compare(GenerationMetadata::default());
}

#[test]
fn prints_by_layer_belt_models_with_generated_support() {
    let input = support_project("by layer");
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped(
            "belt By-layer support printing requires Native OrcaSlicer",
        );
        return;
    };
    NativeCase::slice_live(&runner, &input, "belt-layer-support-")
        .compare(GenerationMetadata::default());
}

#[test]
fn prints_stock_ir3_v2_copies_sequentially_without_a_redundant_lift() {
    compare("belt-sequential-stock-copies-", COPIES, true);
}

#[test]
fn prints_distinct_models_sequentially_on_stock_ir3_v2() {
    compare("belt-sequential-stock-distinct-", DISTINCT, true);
}

#[test]
fn restates_first_point_after_belt_filament_change() {
    compare_motion_prefix(
        one_object_two_filaments_layer_project(true),
        "belt-layer-restates-first-point-",
    );
}

#[test]
fn belt_off_control_omits_belt_first_point_duplicate() {
    native_only(
        one_object_two_filaments_layer_project(false),
        "cartesian-layer-restates-first-point-",
        |native| {
            assert!(!native.contains("G1 X93.948 Y1.152 Z101.96\nG1 X93.948 Y1.152 Z101.96"));
        },
    );
}

#[test]
fn reports_no_printable_placements_on_an_empty_belt_plate() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("empty belt plate requires Native OrcaSlicer");
        return;
    };
    let input = super::super::rewrite_project(COPIES, |member, bytes| {
        if member == "3D/3dmodel.model" {
            let model = String::from_utf8(bytes).unwrap();
            assert_eq!(model.matches("printable=\"1\"").count(), 2);
            model
                .replace("printable=\"1\"", "printable=\"0\"")
                .into_bytes()
        } else {
            bytes
        }
    });
    let work = runner.work_dir();
    let out = write_input(work, &input);
    let native = stages::run_live(
        runner.bin(),
        ARGS.map(str::to_owned),
        stages::Stage::Slice,
        work,
    )
    .unwrap_err();
    let expected_exit = Some(if cfg!(unix) { 206 } else { -50 });
    assert_eq!(native.captured.unwrap().code, expected_exit, "{work:?}");
    assert_eq!(result_code(&out), -50, "{work:?}");
    assert!(!out.join("plate_1.gcode").exists(), "{work:?}");
    fs::rename(&out, work.join("native")).unwrap();
    fs::create_dir(&out).unwrap();

    let api = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(crate::runner::application::slice_project_plate_validated(
            &input,
            GenerationMetadata::default(),
            Some(1),
            &ConfigOverrides::default(),
            SlicerContext::new(0),
        ));
    let cli = run_ares(work);
    assert!(
        matches!(api, Err(SliceError::NoSuitableObjects(_))),
        "{work:?}: API {api:?}; CLI {}",
        cli.status,
    );
    assert_eq!(cli.status.code(), expected_exit, "{work:?}");
    assert_eq!(result_code(&out), -50, "{work:?}");
    assert!(!out.join("plate_1.gcode").exists(), "{work:?}");
}

pub(super) fn with_settings(input: &[u8], edit: impl Fn(&mut Map<String, Value>)) -> Vec<u8> {
    super::super::rewrite_project(input, |member, bytes| {
        if member != "Metadata/project_settings.config" {
            return bytes;
        }
        let mut config = serde_json::from_slice(&bytes).unwrap();
        edit(&mut config);
        serde_json::to_vec(&config).unwrap()
    })
}

fn duplicate_belt_item(input: &[u8]) -> Vec<u8> {
    super::super::rewrite_project(input, |member, bytes| match member {
        "3D/3dmodel.model" => {
            let text = String::from_utf8(bytes).unwrap();
            let item = r#"<item objectid="3" p:UUID="00000003-b1ec-4553-aec9-835e5b724bb4" transform="1 0 0 0 1 0 0 0 1 155 100 0" printable="1"/>"#;
            assert_eq!(text.matches(item).count(), 1);
            let copy = item
                .replace("00000003", "0000000f")
                .replace("155 100 0", "195.0 100 0");
            text.replace(item, &format!("{item}{copy}")).into_bytes()
        }
        "Metadata/model_settings.config" => {
            let text = String::from_utf8(bytes).unwrap();
            let instance = r#"    <model_instance>
      <metadata key="object_id" value="3"/>
      <metadata key="instance_id" value="0"/>
      <metadata key="identify_id" value="14"/>
    </model_instance>"#;
            assert_eq!(text.matches(instance).count(), 1);
            let copy = instance
                .replace("instance_id\" value=\"0", "instance_id\" value=\"1")
                .replace("identify_id\" value=\"14", "identify_id\" value=\"514");
            text.replace(instance, &format!("{instance}\n{copy}"))
                .into_bytes()
        }
        _ => bytes,
    })
}

fn compare_motion_prefix(input: Vec<u8>, prefix: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped(
            "belt multi-filament printing requires Native OrcaSlicer",
        );
        return;
    };
    NativeCase::slice_live(&runner, &input, prefix)
        .compare_prefix_and_maps(GenerationMetadata::default());
}

fn native_only(input: Vec<u8>, prefix: &str, check: impl FnOnce(&str)) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped(
            "belt multi-filament printing requires Native OrcaSlicer",
        );
        return;
    };
    let native = NativeCase::slice_live(&runner, &input, prefix);
    check(&native.native);
}

fn one_object_two_filaments_layer_project(belt: bool) -> Vec<u8> {
    with_settings(SINGLE_TWO_SLOTS, |config| {
        config.insert("print_sequence".into(), json!("by layer"));
        config.insert("internal_solid_filament_id".into(), json!("2"));
        if !belt {
            config.insert("belt_printer".into(), json!("0"));
        }
    })
}
