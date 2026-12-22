use std::fs;

use ares_core::{ConfigOverrides, GenerationMetadata, SliceError, SlicerContext};
use serde_json::json;

use super::super::input::settings_variant;
use super::{
    FOUR_PLA_PROJECT, NativeCase, OrcaRunner, TWO_FILAMENT_PROJECT, maps, plate_mode_variant,
};
use crate::runner::{application, stages};

const EMPTY_AMS: &str = "Empty ams filament in For-Match mode.";
const TPU_PROJECT: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/parity/filament-group-flush-mechanisms/h2c_auto_flush_tpu_and_two_pla.3mf"
));
const SEQUENTIAL_OBJECT_PROJECT: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/parity/filament-group-sequential/by-object.3mf"
));

struct Witness {
    label: &'static str,
    selector: &'static str,
    source: &'static [u8],
    stats: Option<[&'static str; 2]>,
    maps: [&'static str; 3],
}

const TWO: Witness = Witness {
    label: "two-original",
    selector: "1",
    source: TWO_FILAMENT_PROJECT,
    stats: None,
    maps: ["2,1", "0,0", "1,0"],
};
const RIGHT_ONE: Witness = Witness {
    label: "four-right1",
    selector: "0",
    source: FOUR_PLA_PROJECT,
    stats: Some(["Standard#1", "Standard#1"]),
    maps: ["2,2,2,1", "0,0,0,0", "1,1,1,0"],
};
const RIGHT_THREE: Witness = Witness {
    label: "four-right3",
    selector: "0",
    source: FOUR_PLA_PROJECT,
    stats: Some(["Standard#1", "Standard#3"]),
    maps: ["2,2,2,1", "0,0,0,0", "3,2,1,0"],
};
const TPU: Witness = Witness {
    label: "tpu",
    selector: "1",
    source: TPU_PROJECT,
    stats: None,
    maps: ["2,2,1", "0,0,0", "1,1,0"],
};
const SEQUENTIAL: Witness = Witness {
    label: "by-object",
    selector: "1",
    source: SEQUENTIAL_OBJECT_PROJECT,
    stats: None,
    maps: ["1,2", "0,1", "0,1"],
};

impl Witness {
    fn project(&self, mode: &str) -> Vec<u8> {
        let updates = if let Some(stats) = self.stats {
            json!({"filament_map_mode": mode, "extruder_nozzle_stats": stats})
        } else {
            json!({"filament_map_mode": mode})
        };
        let project = settings_variant(self.source, updates.as_object().unwrap());
        plate_mode_variant(&project, mode)
    }

    fn prefix(&self, mode: &str) -> String {
        format!("h2c-match-{}-{mode}-slice{}-", self.label, self.selector)
    }
}

#[test]
fn slice1_two_original_rejects_empty_ams() {
    compare_rejection(&TWO);
}

#[test]
fn slice0_four_right1_rejects_empty_ams() {
    compare_rejection(&RIGHT_ONE);
}

#[test]
fn slice0_four_right3_rejects_empty_ams() {
    compare_rejection(&RIGHT_THREE);
}

#[test]
fn slice1_tpu_rejects_empty_ams() {
    compare_rejection(&TPU);
}

#[test]
fn slice1_by_object_rejects_empty_ams() {
    compare_rejection(&SEQUENTIAL);
}

#[test]
fn slice1_two_original_flush_control() {
    compare_flush(&TWO);
}

#[test]
fn slice0_four_right1_flush_control() {
    compare_flush(&RIGHT_ONE);
}

#[test]
fn slice0_four_right3_flush_control() {
    compare_flush(&RIGHT_THREE);
}

fn runner() -> OrcaRunner {
    OrcaRunner::from_env()
        .unwrap()
        .expect("Native harness required")
}

fn compare_flush(witness: &Witness) {
    let project = witness.project("Auto For Flush");
    let case = NativeCase::slice_live_with_selector(
        &runner(),
        &project,
        &witness.prefix("flush"),
        witness.selector,
    );
    assert!(
        case.native
            .contains("\n; filament_map_mode = Auto For Flush\n")
    );
    assert_eq!(maps(&case.native), witness.maps);
    case.compare(GenerationMetadata::default());
}

fn compare_rejection(witness: &Witness) {
    let runner = runner();
    let project = witness.project("Auto For Match");
    let root = tempfile::Builder::new()
        .prefix(&witness.prefix("match"))
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let input = root.join("input.3mf");
    let out = root.join("native");
    fs::write(&input, &project).unwrap();
    fs::create_dir(&out).unwrap();
    let native = stages::run_live(
        runner.bin(),
        [
            "--slice".into(),
            witness.selector.into(),
            "--outputdir".into(),
            out.to_str().unwrap().into(),
            input.to_str().unwrap().into(),
        ],
        stages::Stage::Slice,
        &root,
    )
    .unwrap_err()
    .captured
    .unwrap();
    assert_eq!(native.code, Some(if cfg!(unix) { 156 } else { -100 }));
    assert_eq!(native.stdout, b"run found error, return -100, exit...\n");
    assert_eq!(native.stderr, format!("{EMPTY_AMS}\n").as_bytes());
    assert!(!out.join("plate_1.gcode").exists());

    let api = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(application::slice_project_plate_validated(
            &project,
            GenerationMetadata::default(),
            None,
            &ConfigOverrides::default(),
            SlicerContext::new(0),
        ));
    let output = root.join("ares.cli.gcode");
    let cli = application::cli_command()
        .args(["slice", "-o"])
        .arg(&output)
        .arg(&input)
        .output()
        .unwrap();
    fs::write(
        root.join("ares.api.error"),
        format!("{:?}\n", api.as_ref().err()),
    )
    .unwrap();
    fs::write(
        root.join("ares.cli.exit"),
        format!("{:?}\n", cli.status.code()),
    )
    .unwrap();
    fs::write(root.join("ares.cli.stdout"), &cli.stdout).unwrap();
    fs::write(root.join("ares.cli.stderr"), &cli.stderr).unwrap();
    assert!(!output.exists());
    assert_eq!(cli.status.code(), native.code, "{root:?}");
    assert_eq!(cli.stdout, native.stdout);
    assert_eq!(cli.stderr, native.stderr);
    assert!(
        matches!(api, Err(SliceError::Slicing { message, plate_index: 1, .. }) if message == EMPTY_AMS)
    );
}
