use std::{
    fs,
    io::{Cursor, Read, Write},
};

use ares_core::{ConfigOverrides, GenerationMetadata, SliceError, SlicerContext};
use regex::Regex;
use serde_json::{Map, Value, json};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use super::{ARGS, OrcaRunner, result_code, run_ares, stages, write_input};
use crate::runner::native_api_cli::NativeCase;

const COPIES: &[u8] = include_bytes!("../../../../../../tests/parity/belt-placement/across.3mf");
pub(super) const DISTINCT: &[u8] =
    include_bytes!("../../../../../../tests/parity/belt-placement/by-object.3mf");
const CANTILEVER: &[u8] =
    include_bytes!("../../../../../../tests/parity/belt-tree-support/hybrid-cantilever.3mf");
// IdeaFormer IR3 V2 0.4 machine and 0.20 mm Standard process overrides.
const STOCK: &str =
    include_str!("../../../../../../tests/parity/belt-placement/ir3-v2-sequential-settings.json");

#[path = "sequential/multi_filament.rs"]
mod multi_filament;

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

fn compare_custom_gcode(sequence: &str, kind: &str, prefix: &str) {
    let input = custom_gcode_project(sequence, kind);
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped(
            "belt custom G-code printing requires Native OrcaSlicer",
        );
        return;
    };
    NativeCase::slice_live(&runner, &input, prefix).compare(GenerationMetadata::default());
}

fn custom_gcode_project(sequence: &str, kind: &str) -> Vec<u8> {
    let input = with_settings(DISTINCT, |config| {
        config.insert("print_sequence".into(), json!(sequence));
    });
    let event = match kind {
        "pause" => r#"<layer top_z="103.116" type="1" extruder="1" color="" extra="GUI pause"/>"#,
        "custom" => {
            r#"<layer top_z="103.116" type="4" extruder="1" color="" extra="M117 GUI custom"/>"#
        }
        "color" => r##"<layer top_z="103.116" type="0" extruder="1" color="#00FF00" extra=""/>"##,
        _ => panic!("unknown custom G-code kind: {kind}"),
    };
    let xml = format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<custom_gcodes_per_layer><plate><plate_info id=\"1\"/>{event}<mode value=\"SingleExtruder\"/></plate></custom_gcodes_per_layer>"
    );
    let mut reader = ZipArchive::new(Cursor::new(input)).unwrap();
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..reader.len() {
        let mut member = reader.by_index(index).unwrap();
        let name = member.name().to_owned();
        let mut bytes = Vec::new();
        member.read_to_end(&mut bytes).unwrap();
        writer
            .start_file(name, SimpleFileOptions::default())
            .unwrap();
        writer.write_all(&bytes).unwrap();
    }
    writer
        .start_file(
            "Metadata/custom_gcode_per_layer.xml",
            SimpleFileOptions::default(),
        )
        .unwrap();
    writer.write_all(xml.as_bytes()).unwrap();
    writer.finish().unwrap().into_inner()
}

fn support_project(sequence: &str) -> Vec<u8> {
    let first_mesh = support_mesh(1);
    let second_mesh = support_mesh(3);
    let input = super::super::rewrite_project(DISTINCT, |member, bytes| match member {
        "3D/Objects/cube10.stl_1.model" => first_mesh.clone(),
        "3D/Objects/block.stl_2.model" => second_mesh.clone(),
        _ => bytes,
    });
    with_settings(&input, |config| {
        config.insert("print_sequence".into(), json!(sequence));
        config.insert("enable_support".into(), json!("1"));
        config.insert("support_type".into(), json!("normal(auto)"));
        config.insert("support_style".into(), json!("grid"));
        config.insert("support_on_build_plate_only".into(), json!("0"));
        config.insert("brim_type".into(), json!("no_brim"));
        config.insert("brim_width".into(), json!("0"));
    })
}

fn support_mesh(object_id: usize) -> Vec<u8> {
    let mut archive = ZipArchive::new(Cursor::new(CANTILEVER)).unwrap();
    let mut bytes = Vec::new();
    archive
        .by_name("3D/Objects/cube10.stl_1.model")
        .unwrap()
        .read_to_end(&mut bytes)
        .unwrap();
    let mesh = String::from_utf8(bytes).unwrap();
    let mesh = Regex::new(r#"z="(-?\d+(?:\.\d+)?)""#)
        .unwrap()
        .replace_all(&mesh, |captures: &regex::Captures<'_>| {
            format!("z=\"{:.6}\"", captures[1].parse::<f64>().unwrap() * 0.4)
        })
        .into_owned();
    mesh.replacen(
        "<object id=\"1\"",
        &format!("<object id=\"{object_id}\""),
        1,
    )
    .into_bytes()
}

fn compare(label: &str, input: &[u8], stock: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("belt sequential printing requires Native OrcaSlicer");
        return;
    };
    let input = with_settings(input, |config| {
        config.insert("print_sequence".into(), json!("by object"));
        if stock {
            config.extend(serde_json::from_str::<Map<String, Value>>(STOCK).unwrap());
        }
    });
    let native = NativeCase::slice_live(&runner, &input, label);
    let next = native
        .native
        .lines()
        .find(|line| {
            line.starts_with("; printing object ")
                && (line.contains(" id:1 ") || line.ends_with(" copy 1"))
        })
        .unwrap();
    let before = native.native.split_once(next).unwrap().0;
    let (before_layer, next_layer) = before.rsplit_once(";LAYER_CHANGE\n").unwrap();
    assert!(next_layer.contains("\n;HEIGHT:-"));
    let (_, after_wipe) = before_layer.rsplit_once(";WIPE_END\n").unwrap();
    let travels = after_wipe
        .lines()
        .filter(|line| line.starts_with("G1 "))
        .collect::<Vec<_>>();
    assert_eq!(travels.len(), if stock { 1 } else { 3 }, "{travels:?}");
    assert!(
        travels
            .iter()
            .all(|line| { line.starts_with("G1 X") && line.contains(" Y") && line.contains(" Z") })
    );
    native.compare(GenerationMetadata::default());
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
