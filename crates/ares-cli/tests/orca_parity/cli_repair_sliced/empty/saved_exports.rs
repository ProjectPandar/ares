use std::{ffi::OsString, fs, path::Path};

use super::super::super::export_3mf::archive_members;
use super::{OrcaRunner, compare_stderr, inventory, result_comparison_bytes, run, save_fixture};

macro_rules! saved_mesh {
    ($case:ident, $input:literal, $stl:literal) => {
        mod $case {
            use super::compare;

            #[test]
            fn export_3mf_with_repair() {
                compare(
                    $input,
                    &["--export-3mf", "saved.3mf"],
                    "out/saved.3mf",
                    true,
                );
            }

            #[test]
            fn export_3mf_without_repair() {
                compare(
                    $input,
                    &["--export-3mf", "saved.3mf"],
                    "out/saved.3mf",
                    false,
                );
            }

            #[test]
            fn export_stl_with_repair() {
                compare($input, &["--export-stl"], concat!("out/stl/", $stl), true);
            }

            #[test]
            fn export_stl_without_repair() {
                compare($input, &["--export-stl"], concat!("out/stl/", $stl), false);
            }

            #[test]
            fn export_stls_with_repair() {
                compare(
                    $input,
                    &["--export-stls", "parts"],
                    concat!("parts/", $stl),
                    true,
                );
            }

            #[test]
            fn export_stls_without_repair() {
                compare(
                    $input,
                    &["--export-stls", "parts"],
                    concat!("parts/", $stl),
                    false,
                );
            }
        }
    };
}

saved_mesh!(
    duplicate_minimal,
    "duplicate-minimal.stl",
    "obj_1_duplicate-minimal.stl"
);
saved_mesh!(
    duplicate_original,
    "duplicate-original.3mf",
    "obj_1_overhang.stl"
);
saved_mesh!(mirror_minimal, "mirror-minimal.3mf", "obj_1_overhang.stl");

fn compare(name: &str, action: &[&str], file: &str, repair: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let saved = save_fixture(&runner, root, name);
    let mut args = vec![
        OsString::from("--debug"),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
    ];
    args.extend(action.iter().map(OsString::from));
    args.push(saved.into_os_string());
    let control = run(runner.bin(), root, "control", &args);
    assert_eq!(control.status.code(), Some(0), "{root:?}");
    let native = if repair {
        args.insert(0, "--repair".into());
        let native = run(runner.bin(), root, "native", &args);
        assert_eq!(native.status.code(), control.status.code(), "{root:?}");
        assert_eq!(native.stdout, control.stdout, "{root:?}");
        assert_eq!(native.stderr, control.stderr, "{root:?}");
        compare_files(&root.join("control/cwd"), &root.join("native/cwd"), file);
        native
    } else {
        control
    };
    let actual = run(Path::new(env!("CARGO_BIN_EXE_ares")), root, "ares", &args);
    assert_eq!(actual.status.code(), native.status.code(), "{root:?}");
    assert_eq!(actual.stdout, native.stdout, "{root:?}");
    compare_stderr(&native.stderr, &actual.stderr);
    let expected = root.join(if repair { "native/cwd" } else { "control/cwd" });
    compare_files(&expected, &root.join("ares/cwd"), file);
}

fn compare_files(expected: &Path, actual: &Path, file: &str) {
    let mut paths = vec!["out/", "out/result.json", file];
    if file.starts_with("parts/") {
        paths.push("parts/");
    } else if file.starts_with("out/stl/") {
        paths.push("out/stl/");
    }
    paths.sort_unstable();
    assert_eq!(inventory(expected), paths, "{expected:?}");
    assert_eq!(inventory(actual), paths, "{actual:?}");
    let report =
        |dir: &Path| result_comparison_bytes(&fs::read(dir.join("out/result.json")).unwrap());
    assert_eq!(report(actual), report(expected), "{actual:?}");
    let expected = expected.join(file);
    let actual = actual.join(file);
    if file.ends_with(".3mf") {
        let members = archive_members(&expected);
        assert_eq!(members.len(), 9);
        assert!(
            archive_members(&actual) == members,
            "archive members differ at {actual:?}"
        );
    } else {
        assert!(
            fs::read(&actual).unwrap() == fs::read(expected).unwrap(),
            "STL differs at {actual:?}"
        );
    }
}
