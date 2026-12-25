use std::{fs, path::Path};

use super::saved_template::artifact_dir;
use crate::{
    case_support::{cli_no_check::inventory, invoke_cli},
    golden::compare_ordered_bytes_generator_only,
    native_wall_clock::result_comparison_bytes,
    runner::{OrcaRunner, repo_root},
};

const CREATED: &str = "[WARNING]: the parent path out is not there, create it!\n";
const FAILED: &str = "found slicing or export error for partplate 1\n";

#[test]
fn a_model_slice_creates_the_missing_directory() {
    for (model, selection) in [
        ("cube10.stl", "1"),
        ("cube10.stl", "0"),
        ("export-stl-direct/cube.obj", "1"),
        ("export-stl-direct/cube.amf", "1"),
    ] {
        compare(model, &["--slice", selection], "out", (0, CREATED));
    }
}

#[test]
fn an_assembly_creates_the_missing_directory() {
    for flags in [
        &["--assemble", "--slice", "1"][..],
        &["--assemble", "--slice", "0", "--arrange", "1"],
    ] {
        compare("cube10.stl", flags, "out", (0, CREATED));
    }
}

#[test]
fn a_model_slice_refuses_a_directory_without_a_parent() {
    for selection in ["1", "0"] {
        compare(
            "cube10.stl",
            &["--slice", selection],
            "missing/out",
            (156, FAILED),
        );
    }
}

#[test]
fn a_model_slice_refuses_a_file_as_directory() {
    let log = format!(
        "G-code export to occupied/plate_1.gcode failed.\nCannot open the file for writing.\n\n{FAILED}"
    );
    compare("cube10.stl", &["--slice", "1"], "occupied", (156, &log));
}

fn compare(model: &str, flags: &[&str], directory: &str, (exit, log): (i32, &str)) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = artifact_dir("model-parent-");
    let fixtures = repo_root().join("tests/parity");
    let presets = fixtures.join("direct-stl-process-compatibility");
    let settings = format!(
        "{};{}",
        presets.join("machine.json").display(),
        presets.join("process.json").display()
    );
    let filament = presets.join("filament.json");
    let input = fixtures.join(model);
    let options = [
        "--outputdir",
        directory,
        "--load-settings",
        &settings,
        "--load-filaments",
        filament.to_str().unwrap(),
        input.to_str().unwrap(),
    ];
    let args = [flags, &options].concat();
    let native = root.join("native/cwd");
    let ares = root.join("ares/cwd");
    for (cwd, bin) in [
        (&native, runner.bin().as_path()),
        (&ares, Path::new(env!("CARGO_BIN_EXE_ares"))),
    ] {
        fs::create_dir_all(cwd).unwrap();
        fs::write(cwd.join("occupied"), "").unwrap();
        assert_eq!(invoke_cli(bin, cwd, &args), Some(exit), "{cwd:?}");
        assert_eq!(
            fs::read_to_string(cwd.join("00000.log")).unwrap(),
            log,
            "{cwd:?}"
        );
    }
    assert_eq!(inventory(&native), inventory(&ares), "{root:?}");
    for channel in ["stdout.log", "stderr.log"] {
        assert_eq!(
            fs::read_to_string(root.join("native").join(channel)).unwrap(),
            fs::read_to_string(root.join("ares").join(channel)).unwrap(),
            "{channel}: {root:?}"
        );
    }
    if exit == 0 {
        let report = |cwd: &Path| {
            result_comparison_bytes(&fs::read(cwd.join(directory).join("result.json")).unwrap())
        };
        assert_eq!(report(&native), report(&ares), "{root:?}");
        let gcode = |cwd: &Path| fs::read(cwd.join(directory).join("plate_1.gcode")).unwrap();
        compare_ordered_bytes_generator_only(&gcode(&native), &gcode(&ares))
            .unwrap_or_else(|e| panic!("{root:?}: {e}"));
    }
}
