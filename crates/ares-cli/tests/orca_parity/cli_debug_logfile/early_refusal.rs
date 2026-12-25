use std::{fs, path::Path};

use super::{inventory, saved_template::artifact_dir};
use crate::{
    case_support::invoke_cli,
    native_wall_clock::result_comparison_bytes,
    runner::{OrcaRunner, repo_root},
};

const PROFILES: &str = "OrcaSlicer/resources/profiles/BBL";

#[test]
fn clone_objects_with_a_saved_project_is_logged_for_every_selection() {
    let filament = repo_root()
        .join(PROFILES)
        .join("filament/Bambu PLA Basic @BBL X1C.json");
    for selection in ["1", "0"] {
        compare(
            &[
                "--slice",
                selection,
                "--clone-objects",
                "2",
                "--load-filaments",
                filament.to_str().unwrap(),
            ],
            254,
        );
    }
}

#[test]
fn refresh_refusal_is_logged_with_both_exports() {
    let process = repo_root()
        .join(PROFILES)
        .join("process/0.16mm Optimal @BBL X1C.json");
    compare(
        &[
            "--uptodate",
            "--uptodate-settings",
            process.to_str().unwrap(),
            "--export-3mf",
            "export.3mf",
            "--export-settings",
            "settings.json",
        ],
        251,
    );
}

fn compare(flags: &[&str], exit: i32) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = artifact_dir("early-refusal-");
    let input = repo_root().join("tests/parity/adaptive-cubic-bodies/x1c-stock.3mf");
    let args = [flags, &["--outputdir", "out", input.to_str().unwrap()]].concat();
    let native = root.join("native/cwd");
    let ares = root.join("ares/cwd");
    for (cwd, bin) in [
        (&native, runner.bin().as_path()),
        (&ares, Path::new(env!("CARGO_BIN_EXE_ares"))),
    ] {
        fs::create_dir_all(cwd.join("out")).unwrap();
        assert_eq!(invoke_cli(bin, cwd, &args), Some(exit), "{cwd:?}");
    }
    assert_eq!(
        inventory(&native),
        ["00000.log", "out/", "out/result.json"],
        "{root:?}"
    );
    assert_eq!(inventory(&native), inventory(&ares), "{root:?}");
    for channel in ["cwd/00000.log", "stdout.log", "stderr.log"] {
        assert_eq!(
            fs::read_to_string(root.join("native").join(channel)).unwrap(),
            fs::read_to_string(root.join("ares").join(channel)).unwrap(),
            "{channel}: {root:?}"
        );
    }
    let report =
        |cwd: &Path| result_comparison_bytes(&fs::read(cwd.join("out/result.json")).unwrap());
    assert_eq!(report(&native), report(&ares), "{root:?}");
}
