//! `GCode.cpp:3768-3769`: the persistent placeholder parser is
//! seeded with `initial_filament_id` and
//! `initial_no_support_filament_id` before any custom G-code
//! runs, so a `layer_change_gcode` template reads them at
//! every layer.
#![cfg(target_os = "linux")]

use std::{
    fs,
    io::{Cursor, Read, Write},
    path::PathBuf,
};

use ares_core::GenerationMetadata;
use serde_json::{Value, json};

use crate::{
    OrcaRunner, golden,
    runner::{application::cli_command, stages},
};

fn project(
    fixture: &[u8],
    marker: &str,
    is_support: Option<Value>,
    second_filament: bool,
) -> Vec<u8> {
    let mut input = zip::ZipArchive::new(Cursor::new(fixture)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let mut file = input.by_index(index).unwrap();
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).unwrap();
        if file.name() == "Metadata/project_settings.config" {
            let mut settings: Value = serde_json::from_slice(&bytes).unwrap();
            settings["layer_change_gcode"] = json!(marker);
            if let Some(is_support) = &is_support {
                settings["filament_is_support"] = is_support.clone();
            }
            bytes = serde_json::to_vec(&settings).unwrap();
        }
        if second_filament && file.name() == "Metadata/model_settings.config" {
            let mut xml = String::from_utf8(bytes).unwrap();
            xml = xml.replace(
                "key=\"extruder\" value=\"1\"",
                "key=\"extruder\" value=\"2\"",
            );
            xml = xml.replace(
                "key=\"extruder\" value=\"3\"",
                "key=\"extruder\" value=\"2\"",
            );
            bytes = xml.into_bytes();
        }
        output
            .start_file(file.name(), zip::write::SimpleFileOptions::DEFAULT)
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}

fn check(name: &str, project: &[u8], expected_line: &str, whole_file: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root: PathBuf = tempfile::Builder::new()
        .prefix(name)
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let input = root.join("input.3mf");
    fs::write(&input, project).unwrap();
    let native_dir = root.join("native");
    fs::create_dir(&native_dir).unwrap();
    stages::run_live(
        runner.bin(),
        [
            "--slice".to_owned(),
            "1".to_owned(),
            "--outputdir".to_owned(),
            native_dir.to_str().unwrap().to_owned(),
            input.to_str().unwrap().to_owned(),
        ],
        stages::Stage::Slice,
        &root,
    )
    .unwrap();
    let native = fs::read(native_dir.join("plate_1.gcode")).unwrap();
    let native_text = String::from_utf8(native.clone()).unwrap();
    assert!(
        native_text.lines().any(|line| line == expected_line),
        "native marker line {expected_line:?} missing"
    );
    let cli_path = root.join("ares.cli.gcode");
    let cli = cli_command()
        .args(["slice", "--plate", "1", "-o"])
        .arg(&cli_path)
        .arg(&input)
        .output()
        .unwrap();
    fs::write(root.join("ares.cli.stdout"), &cli.stdout).unwrap();
    fs::write(root.join("ares.cli.stderr"), &cli.stderr).unwrap();
    let cli_bytes = fs::read(&cli_path).unwrap_or_default();
    let comparison = golden::compare_ordered_bytes_generator_only(&native, &cli_bytes);
    fs::write(
        root.join("comparison.json"),
        serde_json::to_vec_pretty(&serde_json::json!({
            "cli_code": cli.status.code(),
            "cli_comparison": comparison,
        }))
        .unwrap(),
    )
    .unwrap();
    assert!(cli.status.success(), "CLI at {root:?}");
    if whole_file {
        comparison.unwrap_or_else(|error| panic!("CLI at {root:?}: {error}"));
    } else {
        let cli_text = String::from_utf8_lossy(&cli_bytes);
        assert!(
            cli_text.lines().any(|line| line == expected_line),
            "CLI marker line {expected_line:?} missing at {root:?}"
        );
    }
    let api = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(crate::runner::application::slice_project_plate_validated(
            project,
            GenerationMetadata::default(),
            Some(1),
            &ares_core::ConfigOverrides::default(),
            ares_core::SlicerContext::new(0),
        ));
    let api_bytes = api.unwrap_or_else(|error| panic!("API at {root:?}: {error:?}"));
    if whole_file {
        golden::compare_ordered_bytes_generator_only(&native, &api_bytes)
            .unwrap_or_else(|error| panic!("API at {root:?}: {error}"));
    }
    assert_eq!(api_bytes, cli_bytes, "API/CLI raw equality at {root:?}");
}

const STOCK_FIXTURE: &[u8] =
    include_bytes!("../../../../tests/parity/sparse-pattern-solid-anchor/mk4-stock.3mf");
const X2D_FIXTURE: &[u8] = include_bytes!(
    "../../../../tests/parity/filament-group-flush-mechanisms/x2d_pla_auto_map_first_filament_head1_only.3mf"
);

#[test]
fn layer_change_initial_filament_id_on_stock_project() {
    check(
        "initial-filament-id-stock-",
        &project(
            STOCK_FIXTURE,
            ";LCX fid=[initial_filament_id]\n",
            None,
            false,
        ),
        ";LCX fid=0",
        true,
    );
}

#[test]
fn layer_change_initial_no_support_filament_id_on_stock_project() {
    check(
        "initial-no-support-filament-id-stock-",
        &project(
            STOCK_FIXTURE,
            ";LCX fid=[initial_no_support_filament_id]\n",
            None,
            false,
        ),
        ";LCX fid=0",
        true,
    );
}

#[test]
fn layer_change_initial_extruder_control_on_stock_project() {
    check(
        "initial-extruder-control-stock-",
        &project(STOCK_FIXTURE, ";LCX ie=[initial_extruder]\n", None, false),
        ";LCX ie=0",
        true,
    );
}

#[test]
fn layer_change_initial_ids_on_second_filament_project() {
    check(
        "initial-ids-second-filament-",
        &project(
            X2D_FIXTURE,
            ";LCX i=[initial_filament_id] ns=[initial_no_support_filament_id]\n",
            None,
            true,
        ),
        ";LCX i=1 ns=1",
        true,
    );
}

#[test]
fn layer_change_initial_ids_control_on_second_filament_project() {
    check(
        "initial-ids-control-second-filament-",
        &project(
            X2D_FIXTURE,
            ";LCX cf=[current_filament_id] ce=[current_extruder_id] ie=[initial_extruder] nse=[initial_no_support_extruder] it=[initial_tool] nst=[initial_no_support_tool] pn=[plate_number]\n",
            None,
            true,
        ),
        ";LCX cf=1 ce=0 ie=1 nse=1 it=1 nst=1 pn=01",
        true,
    );
}

#[test]
fn layer_change_initial_ids_distinguish_non_support_on_support_first_project() {
    // The first filament is marked as a support filament in the
    // project settings (a GUI-reachable saved value), so the
    // initial filament is the support filament while the first
    // non-support filament is the second one.
    check(
        "initial-ids-support-first-",
        &project(
            X2D_FIXTURE,
            ";LCX i=[initial_filament_id] ns=[initial_no_support_filament_id]\n",
            Some(json!(["1", "0", "0"])),
            false,
        ),
        ";LCX i=0 ns=1",
        false,
    );
}

#[test]
fn bbl_reselection_support_first_project() {
    // The initial filament is the support filament (slot 0) while
    // the BBL filament-start render selects the first non-support
    // filament (slot 1). The start sequence re-selects the initial
    // filament before the spaghetti-detector open and the first
    // layer (`GCode.cpp:4516-4520`), so the writer is on it at the
    // first layer-change render and the whole file matches.
    check(
        "bbl-reselection-support-first-",
        &project(
            X2D_FIXTURE,
            ";LCX cf=[current_filament_id] ce=[current_extruder_id] ie=[initial_extruder] nse=[initial_no_support_extruder] pn=[plate_number]\n",
            Some(json!(["1", "0", "0"])),
            false,
        ),
        ";LCX cf=0 ce=0 ie=0 nse=1 pn=01",
        true,
    );
}

#[test]
fn bbl_reselection_stock_control_project() {
    check(
        "bbl-reselection-stock-control-",
        &project(
            X2D_FIXTURE,
            ";LCX cf=[current_filament_id] ce=[current_extruder_id] ie=[initial_extruder] nse=[initial_no_support_extruder] pn=[plate_number]\n",
            None,
            false,
        ),
        ";LCX cf=0 ce=0 ie=0 nse=0 pn=01",
        true,
    );
}
