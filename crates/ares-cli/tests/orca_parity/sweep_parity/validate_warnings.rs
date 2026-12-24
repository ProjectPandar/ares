use super::temp_root;

use std::{
    ffi::OsString,
    fs,
    io::{Cursor, Read, Write},
};

use serde_json::{Value, json};

use crate::runner::{OrcaRunner, repo_root};

fn patched(source: &[u8], mut patch: impl FnMut(&mut Value)) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(Cursor::new(source)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut member = archive.by_index(index).unwrap();
        let mut bytes = Vec::new();
        member.read_to_end(&mut bytes).unwrap();
        if member.name() == "Metadata/project_settings.config" {
            let mut value: Value = serde_json::from_slice(&bytes).unwrap();
            patch(&mut value);
            bytes = serde_json::to_vec(&value).unwrap();
        }
        output
            .start_file(
                member.name(),
                zip::write::SimpleFileOptions::default().compression_method(member.compression()),
            )
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}

fn repo(relative: &str) -> String {
    repo_root().join(relative).display().to_string()
}

fn x1c() -> Vec<OsString> {
    let profiles = repo_root().join("OrcaSlicer/resources/profiles");
    [
        "--load-settings".to_owned(),
        format!(
            "{};{}",
            profiles
                .join("BBL/machine/Bambu Lab X1 Carbon 0.4 nozzle.json")
                .display(),
            profiles
                .join("BBL/process/0.20mm Standard @BBL X1C.json")
                .display()
        ),
        "--load-filaments".to_owned(),
        profiles
            .join("BBL/filament/Bambu PLA Basic @BBL X1C.json")
            .display()
            .to_string(),
    ]
    .into_iter()
    .map(OsString::from)
    .collect()
}

fn warning_text(log: &str) -> String {
    let mut blocks = Vec::new();
    let mut current: Option<Vec<&str>> = None;
    for line in log.lines() {
        if line.starts_with("got warnings: ") {
            if let Some(block) = current.take() {
                blocks.push(block.join("\n"));
            }
            current = Some(vec![line]);
        } else if let Some(block) = current.as_mut() {
            if line.starts_with("update_values_to_printer_extruders")
                || line.starts_with("got error")
                || line.starts_with("found slicing")
                || line.starts_with("gcode path conflicts")
                || line.starts_with("plate ")
                || line.starts_with("cli mode,")
            {
                blocks.push(current.take().unwrap().join("\n"));
            } else {
                block.push(line);
            }
        }
    }
    if let Some(block) = current {
        blocks.push(block.join("\n"));
    }
    blocks.join("\n")
}

fn compare_case(runner: &OrcaRunner, label: &str, argv: &[OsString], expected: &[&str]) {
    let root = temp_root(&format!("warning-{label}-"));
    let native = crate::case_support::cli_no_check::run(runner.bin(), &root, "native", argv);
    let native_cwd = root.join("native/cwd");
    let ares = crate::case_support::cli_no_check::run(
        std::path::Path::new(env!("CARGO_BIN_EXE_ares")),
        &root,
        "ares",
        argv,
    );
    let ares_cwd = root.join("ares/cwd");
    assert_eq!(
        ares.status.code(),
        native.status.code(),
        "{label} exit differs at {root:?}: {}",
        String::from_utf8_lossy(&ares.stderr)
    );
    assert_eq!(ares.stdout, native.stdout, "{label} stdout at {root:?}");
    assert_eq!(ares.stderr, native.stderr, "{label} stderr at {root:?}");
    let native_log = fs::read_to_string(native_cwd.join("00000.log")).unwrap();
    let ares_log = fs::read_to_string(ares_cwd.join("00000.log")).unwrap();
    let native_warnings = warning_text(&native_log);
    for text in expected {
        assert!(
            native_warnings.contains(text),
            "{label}: Native missing {text:?} at {root:?}:\n{native_warnings}"
        );
    }
    assert_eq!(
        warning_text(&ares_log),
        native_warnings,
        "{label} warning log differs at {root:?}"
    );
}

#[allow(clippy::too_many_arguments)]
fn project_case(
    runner: &OrcaRunner,
    label: &str,
    source: &str,
    extra: &[&str],
    patch: impl FnMut(&mut Value),
    expected: &[&str],
) {
    let root = temp_root(&format!("warning-input-{label}-"));
    let input = root.join("input.3mf");
    fs::write(
        &input,
        patched(&fs::read(repo_root().join(source)).unwrap(), patch),
    )
    .unwrap();
    let mut argv = vec![
        "--debug".into(),
        "2".into(),
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
    ];
    argv.extend(extra.iter().map(|arg| OsString::from(*arg)));
    argv.push(input.into_os_string());
    compare_case(runner, label, &argv, expected);
}

fn plain_project_case(
    runner: &OrcaRunner,
    label: &str,
    source: &str,
    extra: &[&str],
    expected: &[&str],
) {
    let root = temp_root(&format!("warning-input-{label}-"));
    let input = root.join("input.3mf");
    fs::copy(repo_root().join(source), &input).unwrap();
    let mut argv = vec![
        "--debug".into(),
        "2".into(),
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
    ];
    argv.extend(extra.iter().map(|arg| OsString::from(*arg)));
    argv.push(input.into_os_string());
    compare_case(runner, label, &argv, expected);
}

#[test]
fn motion_and_precise_wall_cli_warnings_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let model = OsString::from(repo("tests/parity/cube10.stl"));
    for (label, options, expected) in [
        (
            "acc",
            vec!["--default-acceleration=50000"],
            "The acceleration setting exceeds the printer's maximum acceleration",
        ),
        (
            "jerk-max",
            vec!["--default-jerk=0.5"],
            "The jerk setting exceeds the printer's maximum jerk",
        ),
        (
            "jerk-low",
            vec!["--default-jerk=1"],
            "Setting the jerk speed too low could lead to artifacts on curved surfaces",
        ),
        (
            "junction",
            vec![
                "--gcode-flavor=marlin2",
                "--default-junction-deviation=0.2",
                "--travel-acceleration=5000",
            ],
            "Junction deviation setting exceeds the printer's maximum value (machine_max_junction_deviation).",
        ),
        (
            "junction-then-accel",
            vec![
                "--gcode-flavor=marlin2",
                "--default-junction-deviation=0.2",
                "--default-acceleration=50000",
                "--travel-acceleration=5000",
            ],
            "The acceleration setting exceeds the printer's maximum acceleration",
        ),
        (
            "travel-acc",
            vec!["--gcode-flavor=marlin2", "--travel-acceleration=12000"],
            "The travel acceleration setting exceeds the printer's maximum travel acceleration",
        ),
        (
            "both-acc-travel",
            vec![
                "--gcode-flavor=marlin2",
                "--default-acceleration=25000",
                "--travel-acceleration=12000",
            ],
            "The travel acceleration setting exceeds the printer's maximum travel acceleration",
        ),
        (
            "precise-wall",
            vec![
                "--precise-outer-wall=1",
                "--wall-sequence=outer wall/inner wall",
            ],
            "The precise wall option will be ignored for outer-inner or inner-outer-inner wall sequences.",
        ),
        (
            "clump",
            vec!["--enable-wrapping-detection=1", "--enable-prime-tower=0"],
            "A prime tower is required for clumping detection; otherwise, there may be flaws on the model.",
        ),
    ] {
        let mut argv = vec![
            "--debug".into(),
            "2".into(),
            "--slice".into(),
            "0".into(),
            "--outputdir".into(),
            "out".into(),
        ];
        argv.extend(x1c());
        argv.extend(options.iter().map(|arg| OsString::from(*arg)));
        argv.push(model.clone());
        compare_case(&runner, label, &argv, &[expected]);
    }
}

#[test]
fn gradient_temperature_and_misc_project_warnings_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    project_case(
        &runner,
        "gradient",
        "tests/parity/mixed-filament-runtime/gradient-tower.3mf",
        &[],
        |config| config["enable_mixed_color_sublayer"] = json!("0"),
        &[
            "A gradient mixed filament is used, but 'Mixed color sublayer' is disabled. The gradient will not be printed.",
        ],
    );
    let profiles = repo_root().join("OrcaSlicer/resources/profiles");
    let argv = [
        "--debug".into(),
        "2".into(),
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        "--load-settings".into(),
        format!(
            "{};{}",
            profiles
                .join("Creality/machine/Creality Ender-3 0.4 nozzle.json")
                .display(),
            profiles
                .join("Creality/process/0.20mm Standard @Creality Ender3 0.4.json")
                .display()
        )
        .into(),
        "--load-filaments".into(),
        format!(
            "{};{}",
            profiles
                .join("Creality/filament/Generic PLA @Creality.json")
                .display(),
            profiles
                .join("Creality/filament/Generic PETG @Creality.json")
                .display()
        )
        .into(),
        "--enable-support=1".into(),
        "--support-filament=2".into(),
        "--allow-mix-temp=1".into(),
        OsString::from(repo("tests/parity/cube10.stl")),
    ];
    compare_case(
        &runner,
        "allow-mix",
        &argv,
        &["Selected nozzle temperatures are incompatible."],
    );
    project_case(
        &runner,
        "precise-z",
        "tests/parity/semm-ramming/R1.3mf",
        &[],
        |config| config["precise_z_height"] = json!("1"),
        &["Enabling both precise Z height and the prime tower may cause slicing errors."],
    );
    project_case(
        &runner,
        "clump-prj",
        "tests/parity/semm-ramming/R1.3mf",
        &[],
        |config| {
            config["enable_wrapping_detection"] = json!("1");
            config["enable_prime_tower"] = json!("0");
        },
        &[
            "A prime tower is required for clumping detection; otherwise, there may be flaws on the model.",
        ],
    );
    project_case(
        &runner,
        "shrink",
        "tests/parity/semm-ramming/R1.3mf",
        &[],
        |config| {
            config["filament_shrink"] = json!(["100%", "95%"]);
            config["enable_prime_tower"] = json!("0");
        },
        &[
            "Filament shrinkage will not be used because filament shrinkage for the used filaments does not match.",
        ],
    );
    project_case(
        &runner,
        "precise-wall-prj",
        "tests/parity/semm-ramming/R1.3mf",
        &[],
        |config| config["wall_sequence"] = json!("outer wall/inner wall"),
        &[
            "The precise wall option will be ignored for outer-inner or inner-outer-inner wall sequences.",
        ],
    );
}

#[path = "validate_warnings/support_belt.rs"]
mod support_belt;
