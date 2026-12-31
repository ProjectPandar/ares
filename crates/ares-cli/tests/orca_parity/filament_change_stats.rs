//! `Print::statistics_by_extruder()` (`ToolOrdering.cpp:212-258,3206-3290`,
//! `GCode.cpp:4740-4760,4836-4838`) against the Native `print_statistics.json`
//! probe. The probe patch is in `tools/chain-probe/print-statistics.patch`.
use std::io::{Cursor, Read, Write};

use ares_core::{ConfigOverrides, GenerationMetadata, ProcessedGCode, SlicerContext};
use serde_json::{Value, json};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use crate::runner::{self, OrcaRunner};

fn fixture(name: &str) -> std::path::PathBuf {
    runner::repo_root().join("tests/parity").join(name)
}

fn rewrite_project(source: &str, edit: impl FnOnce(&mut Value, &mut String)) -> Vec<u8> {
    let bytes = std::fs::read(fixture(source)).unwrap();
    let mut archive = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut entries = Vec::new();
    for index in 0..archive.len() {
        let mut file = archive.by_index(index).unwrap();
        let name = file.name().to_owned();
        let mut data = Vec::new();
        file.read_to_end(&mut data).unwrap();
        entries.push((name, data));
    }
    let mut config: Value = serde_json::from_slice(
        &entries
            .iter()
            .find(|(name, _)| name == "Metadata/project_settings.config")
            .unwrap()
            .1,
    )
    .unwrap();
    let mut model_settings = String::from_utf8(
        entries
            .iter()
            .find(|(name, _)| name == "Metadata/model_settings.config")
            .unwrap()
            .1
            .clone(),
    )
    .unwrap();
    edit(&mut config, &mut model_settings);
    let mut output = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, data) in entries {
        let data = match name.as_str() {
            "Metadata/project_settings.config" => serde_json::to_vec(&config).unwrap(),
            "Metadata/model_settings.config" => model_settings.as_bytes().to_vec(),
            _ => data,
        };
        output
            .start_file(&name, SimpleFileOptions::default())
            .unwrap();
        output.write_all(&data).unwrap();
    }
    output.finish().unwrap().into_inner()
}

fn ares(project: &[u8]) -> ProcessedGCode {
    tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap()
        .block_on(runner::application::slice_project_plate_processed(
            project,
            GenerationMetadata::default(),
            Some(1),
            &ConfigOverrides::default(),
            SlicerContext::new(0),
        ))
        .unwrap()
}

fn native(runner: &OrcaRunner, project: &[u8]) -> Value {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("input.3mf");
    std::fs::write(&input, project).unwrap();
    let (dump, _) = runner.print_statistics_reference(&input).unwrap().unwrap();
    dump["filament_change_stats"].clone()
}

fn assert_matches_native(label: &str, project: &[u8]) -> ProcessedGCode {
    let result = ares(project);
    let stats = &result.result.filament_change_stats;
    let ours = json!({
        "single": [stats.single.filament_flush_weight, stats.single.flush_filament_change_count, stats.single.filament_change_count],
        "best": [stats.best.filament_flush_weight, stats.best.flush_filament_change_count, stats.best.filament_change_count],
        "curr": [stats.curr.filament_flush_weight, stats.curr.flush_filament_change_count, stats.curr.filament_change_count],
    });
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return result;
    };
    let expected = native(&runner, project);
    assert_eq!(ours, expected, "{label}: filament change stats");
    result
}

const X2D: &str = "filament-group-flush-context/x2d_pla_three_objects_default_purge.3mf";
const X1C: &str = "bridge-fan-requests/x1c-two-filaments.3mf";
const H2C: &str = "filament-group-flush-mechanisms/h2c_auto_flush_four_pla.3mf";
const X1C_MIXED: &str = "mixed-filament-runtime/alternating.3mf";
const X2D_MIXED: &str = "filament-group-flush-context/x2d_pla_three_objects_default_purge.3mf";

fn manual_edit(maps: &[&str]) -> impl FnOnce(&mut Value, &mut String) {
    let maps = maps
        .iter()
        .map(|value| value.to_string())
        .collect::<Vec<_>>();
    let joined = maps.join(" ");
    move |config, model| {
        config["filament_map_mode"] = json!("Manual");
        config["filament_map"] = json!(maps);
        *model = model
            .replace(
                "key=\"filament_map_mode\" value=\"Auto For Flush\"",
                "key=\"filament_map_mode\" value=\"Manual\"",
            )
            .replace(
                "key=\"filament_maps\" value=\"1 1 1\"",
                &format!("key=\"filament_maps\" value=\"{joined}\""),
            );
    }
}

#[test]
fn auto_for_flush_matches_native() {
    let project = rewrite_project(X2D, |config, _| {
        config["filament_map_mode"] = json!("Auto For Flush");
    });
    let result = assert_matches_native("x2d auto", &project);
    assert!(
        result
            .result
            .filament_change_stats
            .curr
            .filament_change_count
            > 0
    );
}

#[test]
fn bad_manual_grouping_matches_native() {
    let project = rewrite_project(X2D, manual_edit(&["1", "1", "1"]));
    assert_matches_native("x2d bad manual", &project);
}

#[test]
fn best_manual_grouping_matches_native_and_is_optimal() {
    let auto = ares(&std::fs::read(fixture(X2D)).unwrap());
    let map = auto
        .result
        .filament_map
        .iter()
        .map(|value| value.to_string())
        .collect::<Vec<_>>();
    let refs = map.iter().map(String::as_str).collect::<Vec<_>>();
    let project = rewrite_project(X2D, manual_edit(&refs));
    let result = assert_matches_native("x2d best manual", &project);
    let stats = result.result.filament_change_stats;
    assert_eq!(
        stats.best, stats.curr,
        "best grouping by hand must equal optimal"
    );
}

#[test]
fn by_object_sums_objects_like_native() {
    let project = rewrite_project(X2D, |config, _| {
        config["print_sequence"] = json!("by object");
    });
    assert_matches_native("x2d by object", &project);
}

#[test]
fn four_filament_auto_for_flush_matches_native() {
    assert_matches_native("h2c four filaments", &std::fs::read(fixture(H2C)).unwrap());
}

#[test]
fn one_nozzle_puts_current_in_single_like_native() {
    let result = assert_matches_native("x1c one nozzle", &std::fs::read(fixture(X1C)).unwrap());
    let stats = result.result.filament_change_stats;
    assert_eq!(stats.curr, Default::default());
    assert_eq!(stats.best, Default::default());
    assert!(stats.single.filament_change_count > 0);
}

#[test]
fn mixed_components_use_pre_enforcement_sequences() {
    assert_matches_native("x1c mixed", &std::fs::read(fixture(X1C_MIXED)).unwrap());
    let project = rewrite_project(X2D_MIXED, |config, model| {
        config["filament_is_mixed"] = json!(["0", "0", "1"]);
        config["filament_mixed_components"] = json!(["", "", "1,2"]);
        config["filament_map_mode"] = json!("Manual");
        config["filament_map"] = json!(["1", "1", "1"]);
        *model = model
            .replace(
                "key=\"filament_map_mode\" value=\"Auto For Flush\"",
                "key=\"filament_map_mode\" value=\"Manual\"",
            )
            .replace(
                "key=\"filament_maps\" value=\"1 1 1\"",
                "key=\"filament_maps\" value=\"1 1 1\"",
            );
    });
    assert_matches_native("x2d mixed manual", &project);
}
