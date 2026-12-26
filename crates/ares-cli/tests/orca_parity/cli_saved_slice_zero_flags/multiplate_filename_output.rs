use std::{fs, path::Path};

use crate::case_support::export_3mf_sliced::invoke;
use crate::runner::{OrcaRunner, repo_root};

use super::{TWO_PLATES, normalized_gcode, normalized_report};

const MK4_STOCK: &str = "tests/parity/adaptive-cubic-bodies/mk4-stock.3mf";

struct FilenameCase<'a> {
    label: &'a str,
    fixture: &'static str,
    selector: &'a str,
    format: &'a str,
    plate_dirs: &'a [u32],
    expected_exit: i32,
}

#[test]
fn multiplate_slice_zero_resolves_plate_directories_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    for case in [
        FilenameCase {
            label: "both-dirs",
            fixture: TWO_PLATES,
            selector: "0",
            format: "{input_filename_base}_p{plate_number}_{plate_name}.gcode",
            plate_dirs: &[1, 2],
            expected_exit: 0,
        },
        FilenameCase {
            label: "plate2-dir-only",
            fixture: TWO_PLATES,
            selector: "0",
            format: "{input_filename_base}_p{plate_number}.gcode",
            plate_dirs: &[2],
            expected_exit: 0,
        },
        FilenameCase {
            label: "plate2-dir-bad-fmt",
            fixture: TWO_PLATES,
            selector: "0",
            format: "{no_such_var}",
            plate_dirs: &[2],
            expected_exit: 156,
        },
    ] {
        compare_case(&runner, &root.join(case.label), &case);
    }
}

#[test]
fn relative_subdirectory_filename_format_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    for case in [
        FilenameCase {
            label: "single-subdir",
            fixture: MK4_STOCK,
            selector: "1",
            format: "sub_{layer_height}/out.gcode",
            plate_dirs: &[1],
            expected_exit: 0,
        },
        FilenameCase {
            label: "single-subdir-no-ext",
            fixture: MK4_STOCK,
            selector: "1",
            format: "sub_{layer_height}/out",
            plate_dirs: &[1],
            expected_exit: 0,
        },
        FilenameCase {
            label: "trailing-slash",
            fixture: MK4_STOCK,
            selector: "1",
            format: "sub/",
            plate_dirs: &[1],
            expected_exit: 0,
        },
        FilenameCase {
            label: "missing-grandparent",
            fixture: MK4_STOCK,
            selector: "1",
            format: "a/b/out.gcode",
            plate_dirs: &[1],
            expected_exit: 156,
        },
        FilenameCase {
            label: "multiplate-subdir",
            fixture: TWO_PLATES,
            selector: "0",
            format: "dir_p{plate_number}/out.gcode",
            plate_dirs: &[1, 2],
            expected_exit: 0,
        },
    ] {
        compare_case(&runner, &root.join(case.label), &case);
    }
}

fn compare_case(runner: &OrcaRunner, root: &Path, case: &FilenameCase<'_>) {
    let resave_cwd = root.join("resave/cwd");
    fs::create_dir_all(&resave_cwd).unwrap();
    let source = repo_root().join(case.fixture);
    let source_str = source.to_str().unwrap();
    let resave_exit = invoke(
        runner.bin(),
        &resave_cwd,
        &[
            "--filename-format",
            case.format,
            "--export-3mf",
            "saved.3mf",
            source_str,
        ],
    );
    assert_eq!(resave_exit, Some(0), "resave failed at {root:?}");
    let saved = resave_cwd.join("saved.3mf");

    let native_cwd = root.join("native/cwd");
    let ares_cwd = root.join("ares/cwd");
    for cwd in [&native_cwd, &ares_cwd] {
        fs::create_dir_all(cwd.join("out")).unwrap();
        fs::copy(&saved, cwd.join("input.3mf")).unwrap();
        for plate in case.plate_dirs {
            fs::create_dir_all(cwd.join("out").join(format!("plate_{plate}.gcode"))).unwrap();
        }
    }
    let argv = ["--slice", case.selector, "--outputdir", "out", "input.3mf"];
    let native_exit = invoke(runner.bin(), &native_cwd, &argv);
    let ares_exit = invoke(Path::new(env!("CARGO_BIN_EXE_ares")), &ares_cwd, &argv);
    assert_eq!(native_exit, Some(case.expected_exit), "{root:?}");
    assert_eq!(ares_exit, native_exit, "{root:?}");

    let native_art = native_cwd.parent().unwrap();
    let ares_art = ares_cwd.parent().unwrap();
    for log in ["stdout.log", "stderr.log"] {
        assert_eq!(
            normalize_paths(&fs::read(ares_art.join(log)).unwrap(), &ares_cwd),
            normalize_paths(&fs::read(native_art.join(log)).unwrap(), &native_cwd),
            "{log} at {root:?}"
        );
    }

    let native_out = native_cwd.join("out");
    let ares_out = ares_cwd.join("out");
    let native_files = recursive_files(&native_out);
    let ares_files = recursive_files(&ares_out);
    assert_eq!(ares_files, native_files, "file inventory at {root:?}");
    assert_eq!(
        normalized_report(&ares_out),
        normalized_report(&native_out),
        "result.json at {root:?}"
    );
    for rel in &native_files {
        if rel.ends_with(".gcode") {
            assert_eq!(
                normalized_gcode(&ares_out.join(rel)),
                normalized_gcode(&native_out.join(rel)),
                "gcode {rel} at {root:?}"
            );
        }
    }
    if case.expected_exit != 0 {
        assert_eq!(
            normalize_paths(&fs::read(ares_cwd.join("00000.log")).unwrap(), &ares_cwd),
            normalize_paths(
                &fs::read(native_cwd.join("00000.log")).unwrap(),
                &native_cwd
            ),
            "00000.log at {root:?}"
        );
    }
}

fn normalize_paths(bytes: &[u8], cwd: &Path) -> String {
    String::from_utf8_lossy(bytes).replace(cwd.to_str().unwrap(), "<CWD>")
}

fn recursive_files(root: &Path) -> Vec<String> {
    let mut out = Vec::new();
    collect_files(root, root, &mut out);
    out.sort_unstable();
    out
}

fn collect_files(base: &Path, dir: &Path, out: &mut Vec<String>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            collect_files(base, &path, out);
        } else {
            out.push(
                path.strip_prefix(base)
                    .unwrap()
                    .to_string_lossy()
                    .into_owned(),
            );
        }
    }
}
