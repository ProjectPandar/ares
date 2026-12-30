use std::{fs, path::Path};

use super::{parent::run, saved_template::artifact_dir};
use crate::{
    case_support::export_3mf_sliced::invoke,
    native_wall_clock::result_comparison_bytes,
    runner::{OrcaRunner, repo_root},
};

const ONE: &str = "adaptive-cubic-bodies/k1-adaptive.3mf";
const TWO: &str = "per-head-retraction-column/x2d_pla_direct_nozzle_slot.3mf";
const PLATES: &str = "custom-gcode-overview/two-plates.3mf";
const PARENT: &str = "[WARNING]: the parent path out is not there, create it!\n";
const VENDOR: &str = "find_preset_vendor Could not find vendor for preset Creality Generic PLA\n";
const SLICE: &[&str] = &["--slice", "1", "--outputdir", "out"];
const INVALID: &str = "Invalid T command (T1).\n";

fn check(source: &str, script: &str, options: &[&str], expected: &str) {
    run(
        ("invalid-tool-", source),
        &["--machine-start-gcode", script],
        &[SLICE, options].concat(),
        true,
        (0, expected),
    );
}

#[test]
fn one_filament_rejects_tool_one() {
    check(ONE, "T1", &[], INVALID);
}

#[test]
fn tool_zero_is_valid() {
    check(ONE, "T0", &[], "");
}

#[test]
fn two_filaments_accept_tool_one() {
    check(TWO, "T1", &[], "");
}

#[test]
fn command_tokens_preserve_spelling_order_and_duplicates() {
    check(
        ONE,
        "T1 H2 ;note\nT2\nT2\nT003junk H0\nT254;foo\nT-1\nTx\nM104 S195 T3\n; T7\nt8\nT4294967297",
        &[],
        &errors(&["T1", "T2", "T2", "T003junk", "T254", "t8"]),
    );
}

fn errors(commands: &[&str]) -> String {
    commands
        .iter()
        .map(|command| format!("Invalid T command ({command}).\n"))
        .collect()
}

#[test]
fn klipper_reports_high_ids() {
    let commands = [
        "T255", "T256", "T1000", "T1001", "T1100", "T65279", "T65535",
    ];
    check(ONE, &commands.join("\n"), &[], &errors(&commands));
}

#[test]
fn marlin_skips_its_firmware_opcodes() {
    check(
        TWO,
        "T1\nT2 H0\nT255\nT256\nT1000\nT1001\nT1100\nT65279\nT65535",
        &[],
        &errors(&["T2", "T256"]),
    );
}

#[test]
fn manual_tag_keeps_the_full_tool_substring() {
    check(
        ONE,
        "; MANUAL_TOOL_CHANGE T1 H0",
        &["--manual-filament-change"],
        &errors(&["T1 H0"]),
    );
}

#[test]
fn disabled_manual_tag_is_a_comment() {
    check(ONE, "; MANUAL_TOOL_CHANGE T1 H0", &[], "");
}

#[test]
fn fatal_only_keeps_the_log_directory_absent() {
    check(
        ONE,
        "T1",
        &["--debug", "0", "--logfile", "nested/tools.log"],
        "",
    );
}

#[test]
fn redirected_tool_error_respects_the_requested_path() {
    check(
        ONE,
        "T1",
        &["--debug", "1", "--logfile", "nested/tools.log"],
        INVALID,
    );
}

#[test]
fn two_plates_follow_the_vendor_and_directory_records() {
    run(
        ("invalid-tool-", PLATES),
        &["--machine-start-gcode", "T2"],
        &["--slice", "0", "--outputdir", "out"],
        false,
        (0, &format!("{VENDOR}{PARENT}{}", errors(&["T2", "T2"]))),
    );
}

#[test]
fn directory_creation_precedes_the_tool_error() {
    run(
        ("invalid-tool-", ONE),
        &["--machine-start-gcode", "T1"],
        SLICE,
        false,
        (0, &format!("{PARENT}{INVALID}")),
    );
}

#[test]
fn selected_plate_reports_the_tool_before_a_template_failure() {
    template_failure("1");
}

#[test]
fn all_plates_report_the_tool_before_a_template_failure() {
    template_failure("0");
}

fn template_failure(selection: &str) {
    run(
        ("invalid-tool-", ONE),
        &["--machine-start-gcode", "T1"],
        &[
            "--slice",
            selection,
            "--outputdir",
            "out",
            "--layer-change-gcode",
            "{invalid_probe}",
        ],
        false,
        (
            156,
            &format!("{PARENT}{INVALID}found slicing or export error for partplate 1\n"),
        ),
    );
}

#[test]
fn sliced_export_logs_once_before_thumbnail_diagnostics() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = artifact_dir("invalid-tool-");
    let save = root.join("save/cwd");
    fs::create_dir_all(&save).unwrap();
    let path = repo_root().join("tests/parity").join(ONE);
    let flags = [
        "--export-3mf",
        "saved.3mf",
        "--machine-start-gcode",
        "T1",
        path.to_str().unwrap(),
    ];
    assert_eq!(invoke(runner.bin(), &save, &flags), Some(0), "{root:?}");
    let bytes = fs::read(save.join("saved.3mf")).unwrap();
    let args = ["--slice", "1", "--export-3mf", "export.3mf", "input.3mf"];
    for (side, bin) in [
        ("native", runner.bin().as_path()),
        ("ares", Path::new(env!("CARGO_BIN_EXE_ares"))),
    ] {
        let dir = root.join(side).join("cwd");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("input.3mf"), &bytes).unwrap();
        assert_eq!(invoke(bin, &dir, &args), Some(0), "{dir:?}");
        assert!(fs::metadata(dir.join("export.3mf")).unwrap().len() > 0);
        let log =
            fs::read_to_string(dir.join("00000.log")).unwrap_or_else(|e| panic!("{dir:?}: {e}"));
        let rest = log
            .strip_prefix(INVALID)
            .unwrap_or_else(|| panic!("{dir:?}: {log}"));
        assert!(!rest.contains("Invalid T command"), "{dir:?}");
    }
    let report = |side: &str| {
        result_comparison_bytes(&fs::read(root.join(side).join("cwd/result.json")).unwrap())
    };
    assert_eq!(report("native"), report("ares"), "{root:?}");
}

#[test]
fn direct_and_assemble_routes_report_invalid_tool_commands_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = artifact_dir("invalid-tool-direct-routes-");
    let presets = repo_root().join("tests/parity/arachne");
    let settings = format!(
        "{};{}",
        presets.join("machine.json").display(),
        presets.join("process.json").display()
    );
    let filament = presets.join("filament.json");
    let stl = fs::read(repo_root().join("tests/parity/arachne/hole.stl")).unwrap();
    let plain = fs::read(
        repo_root().join("tests/parity/three-mf-geometry-import/other-components-instances.3mf"),
    )
    .unwrap();
    let routes: &[(&str, &[&str], bool)] = &[
        (
            "stl",
            &["--slice", "1", "--outputdir", "out", "input.stl"],
            false,
        ),
        (
            "plain-3mf",
            &["--slice", "1", "--outputdir", "out", "input.3mf"],
            false,
        ),
        (
            "several-models",
            &[
                "--slice",
                "1",
                "--outputdir",
                "out",
                "input.stl",
                "second.stl",
            ],
            false,
        ),
        (
            "assemble",
            &[
                "--assemble",
                "--slice",
                "1",
                "--outputdir",
                "out",
                "input.stl",
                "second.stl",
            ],
            false,
        ),
        (
            "assemble-list",
            &[
                "--load-assemble-list",
                "list.json",
                "--slice",
                "1",
                "--outputdir",
                "out",
            ],
            true,
        ),
    ];
    for &(name, route, list) in routes {
        let mut observed = Vec::new();
        for (side, bin) in [
            ("native", runner.bin().as_path()),
            ("ares", Path::new(env!("CARGO_BIN_EXE_ares"))),
        ] {
            let dir = root.join(name).join(side).join("cwd");
            fs::create_dir_all(dir.join("out")).unwrap();
            fs::write(dir.join("input.stl"), &stl).unwrap();
            fs::write(dir.join("second.stl"), &stl).unwrap();
            fs::write(dir.join("input.3mf"), &plain).unwrap();
            if list {
                fs::write(
                    dir.join("list.json"),
                    r#"{"plates":[{"plate_name":"p1","need_arrange":true,"objects":[{"path":"input.stl","count":1,"filaments":[1]}]}]}"#,
                )
                .unwrap();
            }
            let mut argv = vec![
                "--debug",
                "2",
                "--logfile",
                "logs/tools.log",
                "--load-settings",
                settings.as_str(),
                "--load-filaments",
                filament.to_str().unwrap(),
                "--machine-start-gcode",
                "T1",
            ];
            argv.extend_from_slice(route);
            assert_eq!(invoke(bin, &dir, &argv), Some(0), "{name} {side}: {dir:?}");
            let log = fs::read_to_string(dir.join("logs/tools.log")).unwrap();
            let invalid: String = log
                .lines()
                .filter(|line| line.starts_with("Invalid T command"))
                .map(|line| format!("{line}\n"))
                .collect();
            assert_eq!(invalid, INVALID, "{name} {side}");
            observed.push(invalid);
        }
        assert_eq!(observed[0], observed[1], "{name}");
    }
}
