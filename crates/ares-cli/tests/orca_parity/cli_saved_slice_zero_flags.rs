#![cfg(target_os = "linux")]

#[path = "cli_saved_slice_zero_flags/multiplate_filename_output.rs"]
mod multiplate_filename_output;

use std::{fs, path::Path};

use serde_json::Value;

use crate::case_support::export_3mf_sliced::invoke;
use crate::runner::OrcaRunner;

const TWO_PLATES: &str = "tests/parity/custom-gcode-overview/two-plates.3mf";
const WARNING: &str = "tests/parity/spiral-vase-admission/two-object-by-object-apart.3mf";

struct Case<'a> {
    fixture: &'static str,
    label: &'a str,
    flags: &'a [&'a str],
    outdir: bool,
    expected_exit: i32,
    block_statistics: bool,
}

#[test]
fn saved_selector_zero_statistics_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    for case in [
        Case {
            fixture: TWO_PLATES,
            label: "stats-out",
            flags: &["--export-statistics", "--outputdir", "out"],
            outdir: true,
            expected_exit: 0,
            block_statistics: false,
        },
        Case {
            fixture: TWO_PLATES,
            label: "strict-stats-out",
            flags: &["--strict", "--export-statistics", "--outputdir", "out"],
            outdir: true,
            expected_exit: 0,
            block_statistics: false,
        },
        Case {
            fixture: TWO_PLATES,
            label: "stats-cwd",
            flags: &["--export-statistics"],
            outdir: false,
            expected_exit: 0,
            block_statistics: false,
        },
    ] {
        compare(&runner, root, case);
    }
}

#[test]
fn saved_selector_zero_strict_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    for case in [
        Case {
            fixture: TWO_PLATES,
            label: "strict-out",
            flags: &["--strict", "--outputdir", "out"],
            outdir: true,
            expected_exit: 0,
            block_statistics: false,
        },
        Case {
            fixture: TWO_PLATES,
            label: "strict-cwd",
            flags: &["--strict"],
            outdir: false,
            expected_exit: 0,
            block_statistics: false,
        },
    ] {
        compare(&runner, root, case);
    }
}

#[test]
fn saved_selector_zero_warning_flags_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    for case in [
        Case {
            fixture: WARNING,
            label: "strict-out",
            flags: &["--strict", "--outputdir", "out"],
            outdir: true,
            expected_exit: 156,
            block_statistics: false,
        },
        Case {
            fixture: WARNING,
            label: "strict-stats-out",
            flags: &["--strict", "--export-statistics", "--outputdir", "out"],
            outdir: true,
            expected_exit: 156,
            block_statistics: false,
        },
        Case {
            fixture: WARNING,
            label: "stats-out",
            flags: &["--export-statistics", "--outputdir", "out"],
            outdir: true,
            expected_exit: 0,
            block_statistics: false,
        },
        Case {
            fixture: WARNING,
            label: "strict-cwd",
            flags: &["--strict"],
            outdir: false,
            expected_exit: 156,
            block_statistics: false,
        },
    ] {
        compare(&runner, root, case);
    }
}

#[test]
fn saved_selector_zero_statistics_write_failure_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    compare(
        &runner,
        root,
        Case {
            fixture: TWO_PLATES,
            label: "stats-write-failure",
            flags: &["--export-statistics", "--outputdir", "out"],
            outdir: true,
            expected_exit: 231,
            block_statistics: true,
        },
    );
}

fn compare(runner: &OrcaRunner, root: &Path, case: Case<'_>) {
    let Case {
        fixture,
        label,
        flags,
        outdir,
        expected_exit,
        block_statistics,
    } = case;
    let case_root = root.join(label);
    let source = crate::runner::repo_root().join(fixture);
    let native_cwd = case_root.join("native/cwd");
    let ares_cwd = case_root.join("ares/cwd");
    for cwd in [&native_cwd, &ares_cwd] {
        fs::create_dir_all(cwd).unwrap();
        fs::copy(&source, cwd.join("project.3mf")).unwrap();
        if outdir {
            let out = cwd.join("out");
            fs::create_dir(&out).unwrap();
            if block_statistics {
                fs::create_dir(out.join("plate_1.statistics.json")).unwrap();
            }
        }
    }
    let mut argv = vec!["--debug", "0", "--slice", "0"];
    argv.extend_from_slice(flags);
    argv.push("project.3mf");
    let ares_bin = Path::new(env!("CARGO_BIN_EXE_ares"));
    assert_eq!(
        invoke(runner.bin(), &native_cwd, &argv),
        Some(expected_exit),
        "{label} Native exit"
    );
    let ares_exit = invoke(ares_bin, &ares_cwd, &argv);
    assert_eq!(ares_exit, Some(expected_exit), "{label} Ares exit");
    let expected_stdout: &[u8] = match expected_exit {
        0 => b"",
        156 => b"run found error, return -100, exit...\n",
        231 => b"run found error, return -25, exit...\n",
        _ => panic!("unexpected exit {expected_exit}"),
    };
    for (prefix, cwd) in [("Native", &native_cwd), ("Ares", &ares_cwd)] {
        let artifacts = cwd.parent().unwrap();
        assert!(
            fs::read(artifacts.join("stderr.log")).unwrap().is_empty(),
            "{label} {prefix} stderr"
        );
        assert_eq!(
            fs::read(artifacts.join("stdout.log")).unwrap(),
            expected_stdout,
            "{label} {prefix} stdout"
        );
    }
    let native_out = if outdir {
        native_cwd.join("out")
    } else {
        native_cwd.clone()
    };
    let ares_out = if outdir {
        ares_cwd.join("out")
    } else {
        ares_cwd.clone()
    };
    for (native_dir, ares_dir) in [(&native_cwd, &ares_cwd), (&native_out, &ares_out)] {
        let mut native_files = inventory(native_dir);
        let mut ares_files = inventory(ares_dir);
        native_files.retain(|file| file != "00000.log");
        ares_files.retain(|file| file != "00000.log");
        assert_eq!(ares_files, native_files, "{label} inventory {native_dir:?}");
    }
    assert_eq!(
        normalized_report(&ares_out),
        normalized_report(&native_out),
        "{label} result.json"
    );
    for plate in [1u32, 2] {
        let native_gcode = native_out.join(format!("plate_{plate}.gcode"));
        if !native_gcode.exists() {
            continue;
        }
        let file = native_gcode.with_extension("statistics.json");
        if file.is_file() {
            assert_eq!(
                statistics(&native_out, plate, "OrcaSlicer 2.5.0"),
                statistics(
                    &ares_out,
                    plate,
                    concat!("Ares ", env!("CARGO_PKG_VERSION"))
                ),
                "{label} plate_{plate}.statistics.json"
            );
        }
        assert_eq!(
            normalized_gcode(&ares_out.join(format!("plate_{plate}.gcode"))),
            normalized_gcode(&native_gcode),
            "{label} plate_{plate}.gcode"
        );
    }
    if !outdir {
        assert!(
            !ares_out.join("plate_1.gcode").exists(),
            "{label} loose gcode"
        );
    }
}

fn inventory(dir: &Path) -> Vec<String> {
    let mut files = fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect::<Vec<_>>();
    files.sort_unstable();
    files
}

fn normalized_gcode(path: &Path) -> Vec<u8> {
    fs::read(path)
        .unwrap()
        .split_inclusive(|byte| *byte == b'\n')
        .filter(|line| !line.starts_with(b"; generated by "))
        .flatten()
        .copied()
        .collect()
}

fn normalized_report(dir: &Path) -> Value {
    let mut result: Value =
        serde_json::from_slice(&fs::read(dir.join("result.json")).unwrap()).unwrap();
    for field in ["prepare_time", "export_time"] {
        result[field] = Value::from(0);
    }
    if let Some(plates) = result.get_mut("sliced_plates") {
        for plate in plates.as_array_mut().unwrap() {
            for field in ["sliced_time", "sliced_time_with_cache"] {
                plate[field] = Value::from(0);
            }
        }
    }
    result
}

fn statistics(dir: &Path, plate: u32, identity: &str) -> Value {
    let mut value: Value = serde_json::from_slice(
        &fs::read(dir.join(format!("plate_{plate}.statistics.json"))).unwrap(),
    )
    .unwrap();
    assert_eq!(value["generator"], identity, "{dir:?}");
    value.as_object_mut().unwrap().remove("generator");
    value
}
