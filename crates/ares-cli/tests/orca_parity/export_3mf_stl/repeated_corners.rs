use std::{fs, path::Path};

use super::{ARCHIVE, archive_members, run_export};
use crate::{OrcaRunner, load_settings_cli::preset_files, runner::repo_root};

#[test]
fn clean_order_matches_native() {
    compare("clean");
}

#[test]
fn swapped_order_matches_native() {
    compare("clean-last-swapped");
}

#[test]
fn removes_repeated_corner_at_tail() {
    compare("repeat-tail");
}

#[test]
fn moves_last_facet_into_deleted_slot() {
    compare("repeat-middle");
}

#[test]
fn rechecks_repeated_corner_moved_from_tail() {
    compare("repeat-chain");
}

fn compare(case: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let presets = preset_files(root, "BBL", "Bambu Lab X1 Carbon 0.4 nozzle");
    let settings = presets[..2].join(";");
    let source = repo_root().join(format!(
        "tests/parity/stl-exact-repeated-corners/{case}.stl"
    ));
    let native = root.join("native");
    let ares = root.join("ares");
    for dir in [&native, &ares] {
        fs::create_dir(dir).unwrap();
        fs::copy(&source, dir.join("model.stl")).unwrap();
    }
    let args = [
        "--load-settings",
        &settings,
        "--load-filaments",
        &presets[2],
        "--arrange",
        "0",
        "--export-3mf",
        ARCHIVE,
        "model.stl",
    ];
    run_export(runner.bin(), &native, &args);
    run_export(Path::new(env!("CARGO_BIN_EXE_ares")), &ares, &args);
    let model_members = |dir: &Path| {
        let mut members = archive_members(&dir.join(ARCHIVE));
        members.retain(|(name, _)| name.ends_with(".model"));
        members.sort_unstable_by(|a, b| a.0.cmp(&b.0));
        assert_eq!(members.len(), 2);
        members
    };
    let expected = model_members(&native);
    let actual = model_members(&ares);
    for ((name, expected), (actual_name, actual)) in expected.iter().zip(&actual) {
        assert_eq!(name, actual_name);
        assert!(
            expected == actual,
            "{case}: {name} differs (Native {} bytes, Ares {} bytes) in {}",
            expected.len(),
            actual.len(),
            root.display()
        );
    }
}
