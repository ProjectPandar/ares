//! Saved sliced 3MF export completes missing `FullPrintConfig` defaults for
//! `filament_options_with_variant` keys before expanding per-variant vectors
//! (`OrcaSlicer.cpp:4250-4259`, `PrintConfig.cpp:11402-11430`).

use std::{fs, io::Read, path::Path};

use serde_json::Value;
use zip::ZipArchive;

use crate::{
    case_support::invoke_cli,
    runner::{OrcaRunner, repo_root},
};

const FIXTURE: &str = "belt-placement/independent-heads-standard.3mf";

#[test]
fn saved_sliced_export_expands_missing_variant_defaults_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("saved-variant-defaults");
    let input = repo_root().join("tests/parity").join(FIXTURE);
    let args = [
        "--slice",
        "0",
        "--outputdir",
        "out",
        "--export-3mf",
        "e.3mf",
        input.to_str().unwrap(),
    ];
    let native = root.join("native/cwd");
    let ares = root.join("ares/cwd");
    for (cwd, bin) in [
        (&native, runner.bin().as_path()),
        (&ares, Path::new(env!("CARGO_BIN_EXE_ares"))),
    ] {
        fs::create_dir_all(cwd).unwrap();
        assert_eq!(invoke_cli(bin, cwd, &args), Some(0), "{cwd:?}");
    }
    let native_cfg = read_project_settings(&native.join("out/e.3mf"));
    let ares_cfg = read_project_settings(&ares.join("out/e.3mf"));
    assert_eq!(
        native_cfg["filament_pre_cooling_temperature"],
        serde_json::json!(["0", "0"]),
        "native expanded missing variant default"
    );
    assert_eq!(
        ares_cfg, native_cfg,
        "Metadata/project_settings.config mismatch against Native"
    );
}

fn read_project_settings(archive_path: &Path) -> Value {
    let file = fs::File::open(archive_path).unwrap();
    let mut zip = ZipArchive::new(file).unwrap();
    let mut entry = zip.by_name("Metadata/project_settings.config").unwrap();
    let mut text = String::new();
    entry.read_to_string(&mut text).unwrap();
    serde_json::from_str(&text).unwrap()
}
