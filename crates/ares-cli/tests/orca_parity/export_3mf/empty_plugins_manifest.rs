use std::fs;
use std::io::Read;
use std::path::Path;
use std::process::Command;

use serde_json::{Value, json};
use zip::ZipArchive;

use crate::{
    OrcaRunner,
    runner::{repo_root, stages},
};

/// The CLI installs no capability resolver, so `save_to_json` keeps the
/// serialized empty manifest (`Config.cpp:1592-1602`). Only the plater save
/// erases it (docs/architecture/web-save-empty-plugins-manifest.md).
#[test]
fn cli_export_keeps_the_empty_plugins_manifest_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let work = runner.work_dir();
    let input = repo_root().join("tests/parity/mesh-edge-pairing/cube-control.3mf");
    let input = input.to_str().unwrap();
    const FLAGS: [&str; 5] = ["--arrange", "0", "--orient", "0", "--export-3mf"];
    stages::run(
        runner.bin(),
        FLAGS
            .into_iter()
            .chain(["native.3mf", input])
            .map(str::to_owned),
        stages::Stage::Export,
        work,
    )
    .unwrap();
    let ares = Command::new(env!("CARGO_BIN_EXE_ares"))
        .current_dir(work)
        .args(FLAGS)
        .args(["ares.3mf", input])
        .output()
        .unwrap();
    assert!(ares.status.success(), "Ares export at {work:?}: {ares:?}");

    let native = settings(&work.join("native.3mf"));
    let parsed: Value = serde_json::from_slice(&native).unwrap();
    assert_eq!(parsed["plugins"], json!([]), "Native at {work:?}");
    assert!(
        settings(&work.join("ares.3mf")) == native,
        "project_settings.config differs at {work:?}"
    );
}

fn settings(path: &Path) -> Vec<u8> {
    let mut archive = ZipArchive::new(fs::File::open(path).unwrap()).unwrap();
    let mut bytes = Vec::new();
    archive
        .by_name("Metadata/project_settings.config")
        .unwrap()
        .read_to_end(&mut bytes)
        .unwrap();
    bytes
}
