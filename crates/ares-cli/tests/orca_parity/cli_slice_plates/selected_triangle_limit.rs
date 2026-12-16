use std::{ffi::OsString, fs, path::Path};

use serde_json::Value;

use super::super::cli_no_check::{inventory, run};
use super::triangle_limit::two_plates_with_extra_cube;
use super::{compare, outputs};
use crate::{artifacts, runner::OrcaRunner};

const MK4: &[u8] =
    include_bytes!("../../../../../tests/parity/adaptive-cubic-bodies/mk4-stock.3mf");
const LIMIT_MESSAGE: &str = "Triangle count of single plate exceeds the limit. Please simplify the model and try to upload again.";

enum Expect<'a> {
    Rejected {
        selection: u32,
        log: Option<&'a str>,
    },
    Sliced {
        selection: u32,
        count: u32,
    },
}

#[test]
fn selected_triangle_limit_rejects_the_first_saved_plate() {
    verify(
        &two_plates_with_extra_cube(),
        &["--mtcpp", "11", "--slice", "1"],
        Expect::Rejected {
            selection: 1,
            log: Some("plate 1: triangle count 12 exceeds the limit:11\n"),
        },
    );
}

#[test]
fn selected_triangle_limit_rejects_the_second_saved_plate() {
    verify(
        &two_plates_with_extra_cube(),
        &["--mtcpp", "11", "--slice", "2"],
        Expect::Rejected {
            selection: 2,
            log: Some("plate 2: triangle count 12 exceeds the limit:11\n"),
        },
    );
}

#[test]
fn selected_triangle_limit_allows_selected_plates_at_the_limit() {
    let input = two_plates_with_extra_cube();
    for (selection, limit, count) in [(1, 12, 12), (2, 24, 24)] {
        let limit = limit.to_string();
        let selection_text = selection.to_string();
        verify(
            &input,
            &["--mtcpp", &limit, "--slice", &selection_text],
            Expect::Sliced { selection, count },
        );
    }
}

#[test]
fn selected_triangle_limit_zero_allows_both_saved_plates() {
    let input = two_plates_with_extra_cube();
    for (selection, count) in [(1, 12), (2, 24)] {
        let selection_text = selection.to_string();
        verify(
            &input,
            &["--mtcpp", "0", "--slice", &selection_text],
            Expect::Sliced { selection, count },
        );
    }
}

#[test]
fn selected_triangle_limit_after_slice_does_not_apply() {
    let input = two_plates_with_extra_cube();
    for (selection, count) in [(1, 12), (2, 24)] {
        let selection_text = selection.to_string();
        verify(
            &input,
            &["--slice", &selection_text, "--mtcpp", "11"],
            Expect::Sliced { selection, count },
        );
    }
}

#[test]
fn selected_triangle_limit_omitted_keeps_selected_output() {
    let input = two_plates_with_extra_cube();
    for (selection, count) in [(1, 12), (2, 24)] {
        let selection_text = selection.to_string();
        verify(
            &input,
            &["--slice", &selection_text],
            Expect::Sliced { selection, count },
        );
    }
}

#[test]
fn selected_triangle_limit_debug_zero_suppresses_log() {
    verify(
        MK4,
        &["--debug", "0", "--mtcpp", "1", "--slice", "1"],
        Expect::Rejected {
            selection: 1,
            log: None,
        },
    );
}

#[test]
fn selected_triangle_limit_precedes_validation_and_logs_only_triangle() {
    verify(
        MK4,
        &["--mtcpp", "1", "--bridge-line-width", "50%", "--slice", "1"],
        Expect::Rejected {
            selection: 1,
            log: Some("plate 1: triangle count 696 exceeds the limit:1\n"),
        },
    );
}

#[test]
fn selected_triangle_limit_handles_stock_mk4_limits() {
    for (limit, log) in [
        (
            "1",
            Some("plate 1: triangle count 696 exceeds the limit:1\n"),
        ),
        (
            "695",
            Some("plate 1: triangle count 696 exceeds the limit:695\n"),
        ),
        ("696", None),
        ("1000", None),
        ("0", None),
    ] {
        let expect = match log {
            Some(line) => Expect::Rejected {
                selection: 1,
                log: Some(line),
            },
            None => Expect::Sliced {
                selection: 1,
                count: 696,
            },
        };
        verify(MK4, &["--mtcpp", limit, "--slice", "1"], expect);
    }
}

#[test]
fn selected_triangle_limit_with_strict_mode_rejects_selected_plate() {
    verify(
        MK4,
        &["--strict", "--mtcpp", "1", "--slice", "1"],
        Expect::Rejected {
            selection: 1,
            log: Some("plate 1: triangle count 696 exceeds the limit:1\n"),
        },
    );
}

#[test]
fn selected_triangle_limit_with_no_check_rejects_selected_plate() {
    verify(
        MK4,
        &["--no-check", "--mtcpp", "1", "--slice", "1"],
        Expect::Rejected {
            selection: 1,
            log: Some("plate 1: triangle count 696 exceeds the limit:1\n"),
        },
    );
}

fn verify(input: &[u8], flags: &[&str], expect: Expect<'_>) {
    let (selection, rejected, expected_log, count) = match expect {
        Expect::Rejected { selection, log } => (selection, true, log, 0),
        Expect::Sliced { selection, count } => (selection, false, None, count),
    };
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("selected-triangle-limit-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let source_path = root.join("project.3mf");
    fs::write(&source_path, input).unwrap();
    let save_args = [
        OsString::from("--export-3mf"),
        OsString::from("saved.3mf"),
        source_path.into_os_string(),
    ];
    let saved = run(runner.bin(), &root, "resave", &save_args);
    assert!(saved.status.success(), "{root:?}: {saved:?}");
    let input_path = root.join("resave/cwd/saved.3mf");
    let saved_input = fs::read(&input_path).unwrap();
    let mut argv: Vec<OsString> = flags.iter().map(OsString::from).collect();
    argv.extend([
        "--outputdir".into(),
        "out".into(),
        input_path.clone().into(),
    ]);
    fs::write(root.join("argv.json"), serde_json::to_vec(&argv).unwrap()).unwrap();
    let gcode_names: Vec<String> = if rejected {
        Vec::new()
    } else {
        vec![format!("plate_{selection}.gcode")]
    };
    let gcode_refs: Vec<&str> = gcode_names.iter().map(String::as_str).collect();
    let mut expected_inventory = gcode_refs.clone();
    expected_inventory.push("result.json");
    expected_inventory.sort_unstable();

    let native = run(runner.bin(), &root, "native", &argv);
    let native_cwd = root.join("native/cwd");
    assert_eq!(
        native.status.code(),
        Some(if rejected { 197 } else { 0 }),
        "{root:?}"
    );
    assert!(native.stderr.is_empty(), "{root:?}");
    assert_eq!(
        inventory(&native_cwd.join("out")),
        expected_inventory,
        "{root:?}"
    );
    let expected = outputs(&native_cwd, true, &gcode_refs);
    let report: Value = serde_json::from_slice(&expected.1).unwrap();
    if rejected {
        assert_eq!(report["plate_index"], selection, "{root:?}");
        assert_eq!(report["return_code"], -59, "{root:?}");
        assert_eq!(report["error_string"], LIMIT_MESSAGE, "{root:?}");
        assert!(report.get("sliced_plates").is_none(), "{root:?}");
    } else {
        assert_eq!(report["return_code"], 0, "{root:?}");
        let plates = report["sliced_plates"].as_array().unwrap();
        assert_eq!(plates.len(), 1, "{root:?}");
        assert_eq!(plates[0]["id"], selection, "{root:?}");
        assert_eq!(plates[0]["triangle_count"], count, "{root:?}");
    }

    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    let ares_cwd = root.join("ares/cwd");
    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    assert_eq!(ares.stdout, native.stdout, "{root:?}");
    assert_eq!(ares.stderr, native.stderr, "{root:?}");
    assert_eq!(fs::read(&input_path).unwrap(), saved_input, "{root:?}");
    assert_eq!(
        inventory(&ares_cwd.join("out")),
        expected_inventory,
        "{root:?}"
    );
    let native_log = fs::read(native_cwd.join("00000.log")).ok();
    let ares_log = fs::read(ares_cwd.join("00000.log")).ok();
    assert_eq!(ares_log, native_log, "{root:?}");
    match expected_log {
        Some(line) => {
            let log = native_log.as_deref().unwrap_or_default();
            assert!(log.ends_with(line.as_bytes()), "{root:?}");
            assert_eq!(
                log.windows(line.len())
                    .filter(|window| *window == line.as_bytes())
                    .count(),
                1,
                "{root:?}"
            );
        }
        None => {
            for log in [&native_log, &ares_log].into_iter().flatten() {
                assert!(
                    !log.windows(b"triangle count".len())
                        .any(|window| window == b"triangle count".as_slice()),
                    "{root:?}"
                );
            }
        }
    }
    compare(
        &expected,
        &outputs(&ares_cwd, true, &gcode_refs),
        false,
        &root,
    );
}
