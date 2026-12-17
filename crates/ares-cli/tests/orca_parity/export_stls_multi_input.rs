use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use super::export_stl::{
    run_inputs, run_process, synthetic_3mf, synthetic_stl, write_native_presets,
};
use crate::OrcaRunner;

#[test]
fn cli_export_stl_merges_two_stls_in_positional_order() {
    compare_exports(false, false, false);
}

#[test]
fn cli_export_stl_merges_two_stls_with_explicit_presets() {
    compare_exports(false, false, true);
}

#[test]
fn cli_export_stls_merges_two_stls_in_the_explicit_directory() {
    compare_exports(true, false, false);
}

#[test]
fn cli_export_stls_merges_two_stls_with_explicit_presets() {
    compare_exports(true, false, true);
}

#[test]
fn cli_export_stl_preserves_plain_3mf_build_order_after_stl() {
    compare_exports(false, true, false);
}

#[test]
fn cli_export_stl_merges_stl_and_plain_3mf_with_explicit_presets() {
    compare_exports(false, true, true);
}

#[test]
fn cli_export_stls_preserves_plain_3mf_build_order_after_stl() {
    compare_exports(true, true, false);
}

#[test]
fn cli_export_stls_merges_stl_and_plain_3mf_with_explicit_presets() {
    compare_exports(true, true, true);
}

#[test]
#[cfg(unix)]
fn cli_export_stls_rejects_missing_and_wrong_type_presets_before_writing_meshes() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    write_inputs(runner.work_dir());
    for (case, flags, code, stderr) in [
        (
            "settings",
            ["--load-settings", "missing.json"],
            253,
            b"operator(): can not find setting file: missing.json\n".as_slice(),
        ),
        (
            "filaments",
            ["--load-filaments", "missing.json"],
            253,
            b"operator(): can not find setting file: missing.json\n".as_slice(),
        ),
        (
            "wrong-type",
            ["--load-filaments", "../machine.json"],
            251,
            b"".as_slice(),
        ),
    ] {
        compare(
            &runner,
            case,
            (
                &["--export-stls", "custom/deep", flags[0], flags[1]],
                &["../Zed.stl", "../Scene.3mf"],
            ),
            (Some(code), stderr),
            (&[], true),
        );
    }
}

#[test]
fn cli_top_level_export_stls_single_stl_matches_native() {
    compare_top(false, false);
}

#[test]
fn cli_top_level_export_stls_single_stl_with_presets_matches_native() {
    compare_top(false, true);
}

#[test]
fn cli_top_level_export_stls_two_stls_with_presets_matches_native() {
    compare_top(true, true);
}

fn compare_top(two_inputs: bool, presets: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    write_inputs(runner.work_dir());
    let mut args = vec!["--export-stls", "custom/deep"];
    if presets {
        args.extend([
            "--load-settings",
            "../machine.json;../process.json",
            "--load-filaments",
            "../filament.json",
        ]);
    }
    let mut inputs = vec!["../Zed.stl"];
    let mut names = vec!["obj_1_Zed.stl"];
    if two_inputs {
        inputs.push("../Aye.stl");
        names.push("obj_2_Aye.stl");
    }
    let expected = names
        .iter()
        .map(|name| Path::new("custom/deep").join(name))
        .collect::<Vec<_>>();
    compare(
        &runner,
        "export-top",
        (&args, &inputs),
        (Some(0), b""),
        (&expected, false),
    );
}

#[test]
fn cli_top_level_export_stl_single_stl_with_presets_matches_native() {
    compare_single(&["Zed"]);
}

#[test]
fn cli_top_level_export_stl_two_stls_with_presets_matches_native() {
    compare_single(&["Zed", "Aye"]);
}

#[test]
fn cli_top_level_export_stl_two_stls_reversed_with_presets_matches_native() {
    compare_single(&["Aye", "Zed"]);
}

#[test]
fn cli_top_level_export_stl_zero_inputs_matches_native() {
    compare_single(&[]);
}

#[test]
#[cfg(unix)]
fn cli_export_stl_zero_inputs_runs_preset_stages_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    write_inputs(runner.work_dir());
    let compat = |name: &str| {
        crate::runner::repo_root()
            .join("tests/parity/validation/cli-exit/compat17")
            .join(name)
            .to_str()
            .unwrap()
            .to_owned()
    };
    let settings = format!(
        "{};{}",
        compat("machine-same-name.json"),
        compat("process-compatible-excluding.json")
    );
    let filament = compat("filament-generic-pla.json");
    compare(
        &runner,
        "export-zero-stage",
        (
            &[
                "--export-stl",
                "--load-settings",
                &settings,
                "--load-filaments",
                &filament,
            ],
            &[],
        ),
        (Some(239), b""),
        (&[], true),
    );
}

fn compare_single(inputs: &[&str]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    write_inputs(runner.work_dir());
    let args = [
        "--export-stl",
        "--load-settings",
        "../machine.json;../process.json",
        "--load-filaments",
        "../filament.json",
    ];
    let mut paths = Vec::new();
    let mut expected = Vec::new();
    for (index, name) in inputs.iter().enumerate() {
        paths.push(if *name == "Zed" {
            "../Zed.stl"
        } else {
            "../Aye.stl"
        });
        expected.push(Path::new("report/stl").join(format!("obj_{}_{name}.stl", index + 1)));
    }
    compare(
        &runner,
        "export-single-top",
        (&args, &paths),
        (Some(0), b""),
        (&expected, false),
    );
}

#[test]
#[cfg(unix)]
fn cli_top_level_export_stl_non_stl_input_matches_native_refusal() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    write_inputs(runner.work_dir());
    let input = runner.work_dir().join("machine.json");
    let stderr = format!(
        "{}: Unknown file format: input file must have .stl, .obj, or .amf(.xml) extension.\n",
        input.display()
    );
    let input = input.to_str().unwrap();
    compare(
        &runner,
        "export-non-stl-top",
        (&["--export-stl"], &[input]),
        (Some(250), stderr.as_bytes()),
        (&[], false),
    );
}

fn compare_exports(plural: bool, mixed: bool, presets: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    write_inputs(runner.work_dir());
    let (mut args, destination) = if plural {
        (vec!["--export-stls", "custom/deep"], "custom/deep")
    } else {
        (vec!["--export-stl"], "report/stl")
    };
    if presets {
        args.extend([
            "--load-settings",
            "../machine.json;../process.json",
            "--load-filaments",
            "../filament.json",
        ]);
    }
    let second = if mixed { "../Scene.3mf" } else { "../Aye.stl" };
    let names = if mixed {
        ["obj_1_Zed.stl", "obj_2_Beta.stl", "obj_3_Alpha.stl"].as_slice()
    } else {
        ["obj_1_Zed.stl", "obj_2_Aye.stl"].as_slice()
    };
    let expected = names
        .iter()
        .map(|name| Path::new(destination).join(name))
        .collect::<Vec<_>>();
    compare(
        &runner,
        "export",
        (&args, &["../Zed.stl", second]),
        (Some(0), b""),
        (&expected, true),
    );
}

fn write_inputs(dir: &Path) {
    let mut stl = synthetic_stl();
    fs::write(dir.join("Zed.stl"), &stl).unwrap();
    // Give the second mesh different geometry despite sharing the first mesh's topology.
    let (facets, _) = stl[84..].as_chunks_mut::<50>();
    for facet in facets {
        for x in [12, 24, 36] {
            let value = f32::from_le_bytes(facet[x..x + 4].try_into().unwrap());
            facet[x..x + 4].copy_from_slice(&(value * 2.0 + 24.0).to_le_bytes());
        }
    }
    fs::write(dir.join("Aye.stl"), stl).unwrap();
    fs::write(dir.join("Scene.3mf"), synthetic_3mf(false, false)).unwrap();
    write_native_presets(dir);
}

fn compare(
    runner: &OrcaRunner,
    case: &str,
    (args, inputs): (&[&str], &[&str]),
    (code, stderr): (Option<i32>, &[u8]),
    (stls, slice_route): (&[PathBuf], bool),
) {
    let root = runner.work_dir();
    // Keep temporary files and diagnostics outside the artifact tree.
    let temp = root.join(format!("{case}-native-tmp"));
    let run = |side: &str, mut command: Command| {
        let dir = root.join(format!("{case}-{side}"));
        command
            .current_dir(&dir)
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .args(["--arrange", "0", "--orient", "0", "--outputdir", "report"])
            .args(args)
            .args(inputs);
        let (status, stderr) = if side == "native" {
            run_inputs(&mut command, &dir, side, inputs, &temp)
        } else {
            run_process(&mut command, &dir)
        };
        fs::write(dir.with_extension("exit"), format!("{status:?}\n")).unwrap();
        assert_eq!(
            status,
            code,
            "{side} {args:?} {inputs:?}: {}",
            String::from_utf8_lossy(&stderr)
        );
        let files = inventory(&dir);
        (dir, files, stderr)
    };
    let mut orca = Command::new(runner.bin());
    orca.env("TMP", &temp)
        .env("TEMP", &temp)
        .arg("--logfile")
        .arg(root.join(format!("{case}-native.log")));
    let (native, expected_files, expected_stderr) = run("native", orca);
    assert_eq!(expected_stderr, stderr, "Native stderr");
    let mut expected = stls.to_vec();
    if cfg!(target_os = "linux") {
        expected.push("report/result.json".into());
    }
    expected.sort();
    assert_eq!(expected_files, expected, "Native inventory");

    let mut cli = Command::new(env!("CARGO_BIN_EXE_ares"));
    if slice_route {
        cli.arg("slice");
    }
    let (ares, actual_files, actual_stderr) = run("ares", cli);
    assert_eq!(actual_stderr, expected_stderr, "stderr");
    assert_eq!(actual_files, expected_files, "complete file inventory");
    for path in expected_files {
        let expected = fs::read(native.join(&path)).unwrap();
        let actual = fs::read(ares.join(&path)).unwrap();
        if path.ends_with("result.json") {
            assert_eq!(report(&actual), report(&expected), "{path:?}");
        } else {
            assert_eq!(actual.len(), expected.len(), "{path:?}");
            assert_eq!(
                actual.iter().zip(expected).position(|(a, b)| *a != b),
                None,
                "first differing byte in {path:?}"
            );
        }
    }
}

fn inventory(root: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    let mut dirs = vec![root.to_owned()];
    while let Some(dir) = dirs.pop() {
        for entry in fs::read_dir(dir).unwrap() {
            let entry = entry.unwrap();
            if entry.file_type().unwrap().is_dir() {
                dirs.push(entry.path());
            } else {
                files.push(entry.path().strip_prefix(root).unwrap().to_owned());
            }
        }
    }
    files.sort();
    files
}

fn report(bytes: &[u8]) -> serde_json::Value {
    let mut report: serde_json::Value = serde_json::from_slice(bytes).unwrap();
    for time in ["prepare_time", "export_time"] {
        assert!(report[time].is_u64(), "expected an unsigned {time}");
        report[time] = 0.into();
    }
    report
}
