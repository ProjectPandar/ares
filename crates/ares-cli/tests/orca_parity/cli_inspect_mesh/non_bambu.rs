use std::{fs, path::Path};

use super::super::cli_no_check::{inventory, run};
use super::{
    FA_N2SUP, MALFORMED, OTHER_EMPTY, OTHER_NONEMPTY, OTHER_UNKNOWN, PRUSA_EMPTY, PRUSA_NONEMPTY,
    compare_summary, root,
};
use crate::{native_wall_clock::result_comparison_bytes, runner::OrcaRunner};

pub(super) fn normalized_inspect_log(root: &Path, engine: &str) -> String {
    let log = fs::read_to_string(root.join(engine).join("cwd/00000.log")).unwrap();
    let mut normalized = String::new();
    for line in log.lines() {
        if let Some(rest) = line.strip_prefix("load_from_json: parse ")
            && let Some((_, tail)) = rest.rsplit_once("_temp_3.config got ")
        {
            normalized.push_str("load_from_json: parse <TEMP_CONFIG> got ");
            normalized.push_str(tail);
        } else {
            normalized.push_str(line);
        }
        normalized.push('\n');
    }
    normalized
}

#[test]
fn cli_inspect_mesh_grounds_non_bambu_geometry_imports() {
    for (name, filename, input) in [
        (
            "three-mf-prusa-nonempty",
            "prusa-nonempty.3mf",
            PRUSA_NONEMPTY,
        ),
        ("three-mf-prusa-empty", "prusa-empty.3mf", PRUSA_EMPTY),
        (
            "three-mf-other-unknown",
            "other-unknown-project-config.3mf",
            OTHER_UNKNOWN,
        ),
        ("three-mf-other-empty", "other-empty.3mf", OTHER_EMPTY),
        (
            "three-mf-malformed",
            "malformed-project-config.3mf",
            MALFORMED,
        ),
        (
            "three-mf-other-nonempty",
            "other-nonempty.3mf",
            OTHER_NONEMPTY,
        ),
    ] {
        compare_summary(name, filename, input, 1, Some(12));
    }
}

#[test]
fn cli_info_grounds_non_bambu_geometry_import() {
    compare_flag_summary(
        "info-three-mf-prusa-nonempty",
        "--info",
        "prusa-nonempty.3mf",
        PRUSA_NONEMPTY,
    );
}

#[test]
fn cli_inspect_paint_grounds_non_bambu_geometry_import() {
    compare_flag_summary(
        "inspect-paint-three-mf-prusa-nonempty",
        "--inspect-paint",
        "prusa-nonempty.3mf",
        PRUSA_NONEMPTY,
    );
}

#[test]
fn cli_inspect_mesh_arranges_non_bambu_saved_project_like_native() {
    compare_summary("fa-n2sup", "fa-n2sup.3mf", FA_N2SUP, 2, None);
}

fn compare_flag_summary(name: &str, flag: &str, filename: &str, input: &[u8]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = root(name);
    let input_path = root.join(filename);
    fs::write(&input_path, input).unwrap();
    let args = [flag.into(), input_path.into()];
    let native = run(runner.bin(), &root, "native", &args);
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &args);
    assert_eq!(native.status.code(), Some(0), "{root:?}");
    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    assert_eq!(
        ares.stdout, native.stdout,
        "{flag} stdout differs: {root:?}"
    );
    assert_eq!(
        ares.stderr, native.stderr,
        "{flag} stderr differs: {root:?}"
    );
    assert_eq!(
        inventory(&root.join("ares/cwd")),
        inventory(&root.join("native/cwd")),
        "{flag} files differ: {root:?}"
    );
    assert_eq!(
        result_comparison_bytes(&fs::read(root.join("ares/cwd/result.json")).unwrap()),
        result_comparison_bytes(&fs::read(root.join("native/cwd/result.json")).unwrap()),
        "{flag} result.json differs: {root:?}"
    );
}
