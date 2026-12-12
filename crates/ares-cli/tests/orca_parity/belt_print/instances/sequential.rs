use std::fs;

use ares_core::{ConfigOverrides, GenerationMetadata, SliceError, SlicerContext};
use serde_json::{Map, Value, json};

use super::{ARGS, OrcaRunner, result_code, run_ares, stages, write_input};
use crate::runner::native_api_cli::NativeCase;

const COPIES: &[u8] = include_bytes!("../../../../../../tests/parity/belt-placement/across.3mf");
pub(super) const DISTINCT: &[u8] =
    include_bytes!("../../../../../../tests/parity/belt-placement/by-object.3mf");
// IdeaFormer IR3 V2 0.4 machine and 0.20 mm Standard process overrides.
const STOCK: &str =
    include_str!("../../../../../../tests/parity/belt-placement/ir3-v2-sequential-settings.json");

#[test]
fn prints_belt_copies_sequentially_at_their_own_layer_heights() {
    compare("belt-sequential-copies-", COPIES, false);
}

#[test]
fn prints_distinct_belt_models_sequentially() {
    compare("belt-sequential-distinct-", DISTINCT, false);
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

#[test]
fn prints_belt_copies_sequentially_with_a_second_configured_unused_slot() {
    compare_two_slot_sequentially("belt-sequential-two-slots-", COPIES, false, false);
}

#[test]
fn prints_stock_belt_copies_sequentially_with_a_second_configured_unused_slot() {
    compare_two_slot_sequentially("belt-sequential-stock-two-slots-", COPIES, true, false);
}

#[test]
fn prints_belt_copies_sequentially_on_the_second_configured_slot_only() {
    compare_two_slot_sequentially("belt-sequential-second-slot-", COPIES, false, true);
}

fn compare_two_slot_sequentially(label: &str, input: &[u8], stock: bool, second_slot_only: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("belt sequential printing requires Native OrcaSlicer");
        return;
    };
    let edited = super::super::rewrite_project(input, |member, bytes| {
        if member == "Metadata/project_settings.config" {
            let mut config: Map<String, Value> = serde_json::from_slice(&bytes).unwrap();
            if stock {
                config.extend(serde_json::from_str::<Map<String, Value>>(STOCK).unwrap());
            }
            super::super::multi_filament::configure_filaments(&mut config, 2);
            config.insert("print_sequence".into(), json!("by object"));
            serde_json::to_vec(&config).unwrap()
        } else if member == "Metadata/model_settings.config" && second_slot_only {
            let model = String::from_utf8(bytes.to_vec()).unwrap();
            let object_setting = "<metadata key=\"name\" value=\"cube10.stl\"/>\n    <metadata key=\"extruder\" value=\"1\"/>";
            assert_eq!(model.matches(object_setting).count(), 1);
            model
                .replace(
                    object_setting,
                    "<metadata key=\"name\" value=\"cube10.stl\"/>\n    <metadata key=\"extruder\" value=\"2\"/>",
                )
                .into_bytes()
        } else {
            bytes.to_vec()
        }
    });
    let work = runner.work_dir();
    let edited_path = work.join("input.3mf");
    let resaved_path = work.join("resaved.3mf");
    fs::write(&edited_path, &edited).unwrap();
    stages::run(
        runner.bin(),
        [
            "--export-3mf".to_owned(),
            resaved_path.to_str().unwrap().to_owned(),
            edited_path.to_str().unwrap().to_owned(),
        ],
        stages::Stage::Export,
        work,
    )
    .unwrap();
    let resaved = fs::read(&resaved_path).unwrap();
    NativeCase::slice_live(&runner, &resaved, label).compare(GenerationMetadata::default());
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
