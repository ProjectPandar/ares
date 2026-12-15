use std::{fs, path::Path};

use super::saved_template::artifact_dir;
use crate::{
    case_support::{cli_no_check::inventory, export_3mf_sliced::invoke},
    golden::compare_ordered_bytes_generator_only,
    native_wall_clock::result_comparison_bytes,
    runner::{OrcaRunner, repo_root},
};

const SINGLE: &str = "adaptive-cubic-bodies/k1-adaptive.3mf";
const TWO: &str = "custom-gcode-overview/two-plates.3mf";
const CREATED: &str = "[WARNING]: the parent path out is not there, create it!\n";
const VENDOR: &str = "find_preset_vendor Could not find vendor for preset Creality Generic PLA\n";

#[test]
fn missing_parent_logs_creation() {
    compare(SINGLE, "1", ("out", false), &[], CREATED);
}

#[test]
fn existing_parent_needs_no_log() {
    compare(SINGLE, "1", ("out", true), &[], "");
}

#[test]
fn fatal_only_still_creates_the_parent() {
    compare(SINGLE, "1", ("out", false), &["--debug", "0"], "");
}

#[test]
fn redirected_error_includes_the_output_path() {
    compare(
        SINGLE,
        "1",
        ("other path", false),
        &["--debug", "1", "--logfile", "nested/custom.log"],
        "[WARNING]: the parent path other path is not there, create it!\n",
    );
}

#[test]
fn first_plate_creates_the_shared_directory_after_refresh() {
    compare(TWO, "0", ("out", false), &[], &format!("{VENDOR}{CREATED}"));
}

#[test]
fn earlier_vendor_error_already_created_the_parent() {
    compare(
        TWO,
        "1",
        ("out", false),
        &["--logfile", "out/refresh.log"],
        VENDOR,
    );
}

#[test]
fn loaded_filament_logs_creation_on_buffered_output() {
    let filament = repo_root().join("tests/parity/cli-explicit-machine-limits/filament.json");
    compare(
        SINGLE,
        "1",
        ("out", false),
        &["--load-filaments", filament.to_str().unwrap()],
        CREATED,
    );
}

#[test]
fn selected_template_error_follows_creation() {
    template_failure("1");
}

#[test]
fn all_plates_template_error_follows_creation() {
    template_failure("0");
}

fn template_failure(selection: &str) {
    run(
        ("gcode-parent-", SINGLE),
        &["--layer-change-gcode", "{unresolved_log_probe}"],
        &["--slice", selection, "--outputdir", "out"],
        false,
        (
            156,
            &format!("{CREATED}found slicing or export error for partplate 1\n"),
        ),
    );
}

fn compare(
    source: &str,
    selection: &str,
    (output, existing): (&str, bool),
    flags: &[&str],
    expected: &str,
) {
    let args = [&["--slice", selection, "--outputdir", output][..], flags].concat();
    run(
        ("gcode-parent-", source),
        &[],
        &args,
        existing,
        (0, expected),
    );
}

pub(super) fn run(
    (prefix, source): (&str, &str),
    save_flags: &[&str],
    flags: &[&str],
    existing: bool,
    (exit, expected): (i32, &str),
) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = artifact_dir(prefix);
    let save = root.join("save/cwd");
    fs::create_dir_all(&save).unwrap();
    let path = repo_root().join("tests/parity").join(source);
    let save_args = [
        &["--export-3mf", "saved.3mf"][..],
        save_flags,
        &[path.to_str().unwrap()],
    ]
    .concat();
    assert_eq!(invoke(runner.bin(), &save, &save_args), Some(0), "{root:?}");
    let input = fs::read(save.join("saved.3mf")).unwrap();
    let native = root.join("native/cwd");
    let ares = root.join("ares/cwd");
    let argv = [flags, &["input.3mf"]].concat();
    let directory = flags[3];
    for (cwd, bin) in [
        (&native, runner.bin().as_path()),
        (&ares, Path::new(env!("CARGO_BIN_EXE_ares"))),
    ] {
        fs::create_dir_all(cwd).unwrap();
        if existing {
            fs::create_dir(cwd.join(directory)).unwrap();
        }
        fs::write(cwd.join("input.3mf"), &input).unwrap();
        assert_eq!(invoke(bin, cwd, &argv), Some(exit), "{cwd:?}");
        assert_eq!(fs::read(cwd.join("input.3mf")).unwrap(), input);
    }
    let log = flags
        .windows(2)
        .find(|pair| pair[0] == "--logfile")
        .map_or("00000.log", |pair| pair[1]);
    for dir in [&native, &ares] {
        let file = dir.join(log);
        if expected.is_empty() {
            assert!(!file.exists(), "{file:?}");
        } else {
            assert_eq!(
                fs::read_to_string(&file).unwrap_or_else(|e| panic!("{file:?}: {e}")),
                expected,
                "{file:?}"
            );
        }
    }
    assert_eq!(inventory(&native), inventory(&ares), "{root:?}");
    for channel in ["stdout.log", "stderr.log"] {
        assert_eq!(
            fs::read(root.join("native").join(channel)).unwrap(),
            fs::read(root.join("ares").join(channel)).unwrap(),
            "{root:?}"
        );
    }
    let report = |dir: &Path| {
        result_comparison_bytes(&fs::read(dir.join(directory).join("result.json")).unwrap())
    };
    assert_eq!(report(&native), report(&ares), "{root:?}");
    if exit == 0 {
        for plate in 1..=if flags[1] == "0" { 2 } else { 1 } {
            let file = format!("{directory}/plate_{plate}.gcode");
            compare_ordered_bytes_generator_only(
                &fs::read(native.join(&file)).unwrap(),
                &fs::read(ares.join(&file)).unwrap(),
            )
            .unwrap_or_else(|e| panic!("{root:?}: {e}"));
        }
    } else {
        assert!(!native.join(directory).join("plate_1.gcode").exists());
    }
}
