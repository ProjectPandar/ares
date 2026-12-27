use std::{fs, path::Path};

use ares_core::{ConfigOverrides, GenerationMetadata, SlicerContext};
use serde_json::{Value, json};

use crate::{OrcaRunner, golden, native_wall_clock::result_comparison_bytes, runner::stages};

const ACROSS: &[u8] = include_bytes!("../../../../../../tests/parity/belt-placement/across.3mf");
const BOTH_PLATES: &[u8] = include_bytes!(
    "../../../../../../tests/parity/belt-brim-fallback/auto-brim-on-both-plates.3mf"
);
const ARGS: [&str; 5] = ["--slice", "1", "--outputdir", "out", "input.3mf"];

#[tokio::test]
async fn matches_multi_placement_auto_brim_with_an_idle_second_slot_through_cli_and_api() {
    compare(
        "multi-placement-auto-brim-idle-slot",
        project(2, "auto_brim"),
    )
    .await;
}

#[tokio::test]
async fn matches_multi_placement_auto_brim_with_one_configured_slot_through_cli_and_api() {
    compare(
        "multi-placement-auto-brim-one-slot",
        project(1, "auto_brim"),
    )
    .await;
}

async fn compare(label: &str, input: Vec<u8>) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped(
            "multi-placement belt brim parity requires Native OrcaSlicer",
        );
        return;
    };
    let work = runner.work_dir().join(format!("belt-brim-{label}"));
    let out = work.join("out");
    fs::create_dir_all(&out).unwrap();
    fs::write(work.join("input.3mf"), &input).unwrap();
    stages::run(
        runner.bin(),
        ARGS.map(str::to_owned),
        stages::Stage::Slice,
        &work,
    )
    .unwrap();
    fs::rename(&out, work.join("native")).unwrap();
    let native = fs::read(work.join("native/plate_1.gcode")).unwrap();
    assert!(
        native
            .windows(b";TYPE:Brim".len())
            .any(|window| window == b";TYPE:Brim")
    );
    fs::create_dir(&out).unwrap();
    let result = super::super::run_ares(&work);
    assert!(result.status.success(), "Ares exited in {work:?}");
    let cli = fs::read(out.join("plate_1.gcode")).unwrap();
    golden::compare_ordered_bytes_generator_only(&native, &cli)
        .unwrap_or_else(|error| panic!("CLI: {error}; {work:?}"));
    let api = crate::runner::application::slice_project_plate_validated(
        &input,
        GenerationMetadata::deterministic(2026, 1, 1, 0, 0, 0),
        None,
        &ConfigOverrides::default(),
        SlicerContext::new(0),
    )
    .await
    .unwrap_or_else(|error| panic!("public API: {error:?}; {work:?}"));
    golden::compare_ordered_bytes_generator_only(&native, &api)
        .unwrap_or_else(|error| panic!("public API: {error}; {work:?}"));
}

#[test]
fn auto_brim_both_plates_arrange_slice_all_matches_native() {
    let Some((code, files)) = compare_arrange(
        "auto-brim-both-plates-arrange-slice-all",
        &["--arrange", "1", "--slice", "0"],
    ) else {
        return;
    };
    assert_eq!(code, 0);
    assert_eq!(files, ["plate_1.gcode"]);
}

#[test]
fn auto_brim_both_plates_arrange_slice_one_matches_native() {
    let Some((code, files)) = compare_arrange(
        "auto-brim-both-plates-arrange-slice-one",
        &["--arrange", "1", "--slice", "1"],
    ) else {
        return;
    };
    assert_eq!(code, 0);
    assert_eq!(files, ["plate_1.gcode"]);
}

#[test]
fn auto_brim_both_plates_arrange_slice_two_matches_native() {
    let Some((code, files)) = compare_arrange(
        "auto-brim-both-plates-arrange-slice-two",
        &["--arrange", "1", "--slice", "2"],
    ) else {
        return;
    };
    assert_eq!(code, 0);
    assert_eq!(files, ["plate_2.gcode"]);
}

#[test]
fn auto_brim_both_plates_arrange_repetitions_two_matches_native() {
    let Some((code, files)) = compare_arrange(
        "auto-brim-both-plates-arrange-repetitions",
        &["--arrange", "1", "--repetitions", "2", "--slice", "0"],
    ) else {
        return;
    };
    assert_eq!(code, 254);
    assert!(files.is_empty());
}

fn compare_arrange(label: &str, extra: &[&str]) -> Option<(i32, Vec<String>)> {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped(
            "multi-placement belt brim parity requires Native OrcaSlicer",
        );
        return None;
    };
    let work = runner.work_dir().join(label);
    let out = work.join("out");
    fs::create_dir_all(&out).unwrap();
    fs::write(work.join("input.3mf"), BOTH_PLATES).unwrap();
    let mut args = extra
        .iter()
        .map(|arg| (*arg).to_owned())
        .collect::<Vec<_>>();
    args.extend([
        "--outputdir".to_owned(),
        "out".to_owned(),
        "input.3mf".to_owned(),
    ]);
    let native = stages::run(runner.bin(), args.clone(), stages::Stage::Slice, &work);
    let native_code = match native {
        Ok(()) => 0,
        Err(error) => error
            .captured
            .as_ref()
            .and_then(|captured| captured.code)
            .unwrap_or(-1),
    };
    let native_dir = work.join("native");
    fs::rename(&out, &native_dir).unwrap();
    fs::create_dir(&out).unwrap();
    let borrowed = args.iter().map(String::as_str).collect::<Vec<_>>();
    let ares = super::super::run_ares_with_args(&work, &borrowed);
    assert_eq!(
        ares.status.code().unwrap_or(-1),
        native_code,
        "{work:?}: {}",
        String::from_utf8_lossy(&ares.stderr)
    );
    let report = |dir: &Path| result_comparison_bytes(&fs::read(dir.join("result.json")).unwrap());
    assert_eq!(report(&native_dir), report(&out), "{work:?}");
    let files = |dir: &Path| {
        let mut names = fs::read_dir(dir)
            .unwrap()
            .filter_map(|entry| {
                let path = entry.unwrap().path();
                (path.extension()? == "gcode")
                    .then(|| path.file_name().unwrap().to_string_lossy().into_owned())
            })
            .collect::<Vec<_>>();
        names.sort_unstable();
        names
    };
    let native_files = files(&native_dir);
    assert_eq!(files(&out), native_files, "{work:?}");
    for name in &native_files {
        golden::compare_ordered_bytes_generator_only(
            &fs::read(native_dir.join(name)).unwrap(),
            &fs::read(out.join(name)).unwrap(),
        )
        .unwrap_or_else(|error| panic!("{name}: {error}; {work:?}"));
    }
    Some((native_code, native_files))
}

fn project(slots: usize, brim_type: &str) -> Vec<u8> {
    super::super::rewrite_project(ACROSS, |member, bytes| {
        if member != "Metadata/project_settings.config" {
            return bytes;
        }
        let mut config: serde_json::Map<String, Value> = serde_json::from_slice(&bytes).unwrap();
        if slots > 1 {
            super::super::multi_filament::configure_filaments(&mut config, slots);
        }
        config.extend(
            [
                ("brim_type", json!(brim_type)),
                ("brim_width", json!("4")),
                ("enable_support", json!("0")),
                ("enforce_support_layers", json!("0")),
                ("raft_layers", json!("0")),
                ("draft_shield", json!("disabled")),
            ]
            .into_iter()
            .map(|(key, value)| (key.to_owned(), value)),
        );
        serde_json::to_vec(&config).unwrap()
    })
}
