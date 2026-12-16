use std::{ffi::OsString, fs, path::Path};

use super::super::export_3mf_sliced_rejection::rewrite_project;
use crate::{
    OrcaRunner,
    case_support::{
        cli_no_check::{inventory, run},
        direct_stl_slice::normalized_gcode,
    },
    runner::repo_root,
};

const FIXTURE: &str = "tests/parity/adaptive-cubic-bodies/k1-stock.3mf";
const MODEL: &str = "3D/3dmodel.model";
const FORMAT: &str = "part_{scale[0]}.gcode";
const EXPECTED: &str = "out/plate_1.gcode/part_x:55.000000000000007% y:55.000000000000007% z:55.000000000000007%.gcode";

#[test]
fn non_integer_object_scale_filename_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();

    let first = root.join("first-resave");
    let first_argv = [
        OsString::from("--filename-format"),
        OsString::from(FORMAT),
        OsString::from("--export-3mf"),
        OsString::from("base.3mf"),
        repo_root().join(FIXTURE).into_os_string(),
    ];
    let first_output = run(runner.bin(), &first, "native", &first_argv);
    assert_eq!(
        first_output.status.code(),
        Some(0),
        "first resave at {first:?}"
    );

    let rewritten = rewrite_project(
        &fs::read(first.join("native/cwd/base.3mf")).unwrap(),
        |name, xml| {
            if name != MODEL {
                return xml.to_owned();
            }
            let item = xml.lines().find(|line| line.contains("<item ")).unwrap();
            let (before, rest) = item.split_once("transform=\"").unwrap();
            let (_, after) = rest.split_once('"').unwrap();
            let patched = format!(
                "{before}transform=\"0.55 0 0 0 0.55 0 0 0 0.55 110 110 2.089999974\"{after}"
            );
            xml.replace(item, &patched)
        },
    );

    let second = root.join("second-resave");
    fs::create_dir_all(second.join("cwd")).unwrap();
    fs::write(second.join("cwd/rewritten.3mf"), &rewritten).unwrap();
    let second_argv = [
        "--filename-format",
        FORMAT,
        "--export-3mf",
        "witness.3mf",
        "rewritten.3mf",
    ]
    .map(OsString::from);
    let second_output = run(runner.bin(), &second, "native", &second_argv);
    assert_eq!(
        second_output.status.code(),
        Some(0),
        "second resave at {second:?}"
    );
    let witness = fs::read(second.join("native/cwd/witness.3mf")).unwrap();

    let slice = root.join("slice");
    let prepare = || {
        let cwd = slice.join("cwd");
        fs::create_dir_all(cwd.join("out/plate_1.gcode")).unwrap();
        fs::write(cwd.join("saved.3mf"), &witness).unwrap();
    };
    let slice_argv = ["--slice", "1", "--outputdir", "out", "saved.3mf"].map(OsString::from);

    prepare();
    let native = run(runner.bin(), &slice, "native", &slice_argv);
    assert_eq!(native.status.code(), Some(0), "Native at {slice:?}");

    prepare();
    let ares = run(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &slice,
        "ares",
        &slice_argv,
    );
    assert_eq!(
        ares.status.code(),
        native.status.code(),
        "exit at {slice:?}"
    );
    assert_eq!(ares.stdout, native.stdout, "stdout at {slice:?}");
    assert_eq!(ares.stderr, native.stderr, "stderr at {slice:?}");

    let native_cwd = slice.join("native/cwd");
    let ares_cwd = slice.join("ares/cwd");
    let native_files = inventory(&native_cwd);
    assert!(
        native_files.iter().any(|path| path == EXPECTED),
        "missing {EXPECTED} in {native_files:?}"
    );
    assert_eq!(
        inventory(&ares_cwd),
        native_files,
        "output inventory at {native_cwd:?}"
    );
    super::saved_routes::compare_report(&native_cwd, &ares_cwd, true);
    assert_eq!(
        normalized_gcode(&ares_cwd.join(EXPECTED)),
        normalized_gcode(&native_cwd.join(EXPECTED)),
        "G-code at {native_cwd:?}"
    );
}
