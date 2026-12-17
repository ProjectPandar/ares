//! `OrcaSlicer.cpp:2436-2443`: a `--load-filaments` file whose known `printer_technology`
//! differs from the current one exits `CLI_INVALID_PRINTER_TECH` with one log record
//! (spec: docs/architecture/cli-filament-printer-technology.md).

use std::{ffi::OsString, fs, path::Path};

use crate::{
    artifacts,
    case_support::{cli_inventory as inventory, cli_run as run},
    native_environment,
    native_wall_clock::result_comparison_bytes,
    runner::{OrcaRunner, repo_root},
};

fn stock(model: &str) -> String {
    path(&format!(
        "tests/parity/adaptive-cubic-bodies/{model}-stock.3mf"
    ))
}

fn compat(name: &str) -> String {
    path(&format!("tests/parity/validation/cli-exit/compat17/{name}"))
}

fn path(relative: &str) -> String {
    repo_root().join(relative).to_str().unwrap().to_owned()
}

/// The compat17 generic PLA filament with `printer_technology` set to `technology`.
fn tagged(root: &Path, technology: &str) {
    let text = fs::read_to_string(compat("filament-generic-pla.json")).unwrap();
    let body = text.trim_end().strip_suffix('}').unwrap().trim_end();
    let tagged = format!("{body},\n    \"printer_technology\": \"{technology}\"\n}}\n");
    let name = format!("filament-{}.json", technology.to_ascii_lowercase());
    fs::write(root.join(name), tagged).unwrap();
}

/// Runs the same argv in both engines from `root/cwd`; `@ROOT` in an argument names the
/// case directory. Each engine's `cwd` also holds a copy of the SLA file, for the relative
/// path case. `record` is Native's log line (`byte`, `file`); `None` means
/// `--debug 0`, where neither engine writes a log.
fn compare(case: &str, args: &[&str], input: &str, record: Option<(u8, &str)>) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        native_environment::skipped("filament printer technology Native unavailable");
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("filament-technology-{case}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    tagged(&root, "SLA");
    tagged(&root, "FFF");
    let root_text = root.to_str().unwrap();
    let expand = |arg: &str| arg.replace("@ROOT", root_text);
    let argv: Vec<OsString> = args
        .iter()
        .map(|arg| expand(arg))
        .chain(["--outputdir", "out", input].map(str::to_owned))
        .map(OsString::from)
        .collect();
    fs::write(root.join("argv.json"), serde_json::to_vec(&argv).unwrap()).unwrap();
    let local = || {
        fs::create_dir_all(root.join("cwd")).unwrap();
        fs::copy(
            root.join("filament-sla.json"),
            root.join("cwd/filament-sla.json"),
        )
        .unwrap();
    };
    local();
    let native = run(runner.bin(), &root, "native", &argv);
    local();
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    let native_cwd = root.join("native/cwd");
    let ares_cwd = root.join("ares/cwd");

    assert_eq!(native.status.code(), Some(249), "{root:?}");
    assert_eq!(
        native.stdout, b"run found error, return -7, exit...\n",
        "{root:?}"
    );
    assert_eq!(native.stderr, b"", "{root:?}");
    let native_inventory = inventory(&native_cwd);
    if let Some((byte, file)) = record {
        assert_eq!(
            native_inventory,
            ["00000.log", "filament-sla.json", "out/", "out/result.json"],
            "{root:?}"
        );
        let file = expand(file);
        let mut line = b"invalid printer_technology ".to_vec();
        line.push(byte);
        line.extend_from_slice(format!(", from filament file {file}\n").as_bytes());
        assert!(
            fs::read(native_cwd.join("00000.log"))
                .unwrap()
                .ends_with(&line),
            "{root:?}"
        );
    } else {
        assert_eq!(
            native_inventory,
            ["filament-sla.json", "out/", "out/result.json"],
            "{root:?}"
        );
    }

    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    assert_eq!(ares.stdout, native.stdout, "{root:?}");
    assert_eq!(ares.stderr, native.stderr, "{root:?}");
    assert_eq!(inventory(&ares_cwd), native_inventory, "{root:?}");
    assert!(
        result_comparison_bytes(&fs::read(ares_cwd.join("out/result.json")).unwrap())
            == result_comparison_bytes(&fs::read(native_cwd.join("out/result.json")).unwrap()),
        "complete report differs: {root:?}"
    );
    if record.is_some() {
        assert_eq!(
            fs::read(ares_cwd.join("00000.log")).unwrap(),
            fs::read(native_cwd.join("00000.log")).unwrap(),
            "{root:?}"
        );
    }
}

#[test]
fn x1c_project_with_sla_filament_file_reports_invalid_technology() {
    compare(
        "x1c",
        &["--slice", "1", "--load-filaments", "filament-sla.json"],
        &stock("x1c"),
        Some((0, "filament-sla.json")),
    );
}

#[test]
fn mk4_project_with_sla_filament_file_reports_invalid_technology() {
    compare(
        "mk4",
        &[
            "--slice",
            "1",
            "--load-filaments",
            "@ROOT/filament-sla.json",
        ],
        &stock("mk4"),
        Some((0, "@ROOT/filament-sla.json")),
    );
}

#[test]
fn cli_fff_technology_with_sla_filament_file_reports_invalid_technology() {
    compare(
        "cli-fff",
        &[
            "--printer-technology",
            "FFF",
            "--slice",
            "1",
            "--load-filaments",
            "@ROOT/filament-sla.json",
        ],
        &stock("x1c"),
        Some((0, "@ROOT/filament-sla.json")),
    );
}

#[test]
fn all_plates_with_sla_filament_file_reports_invalid_technology() {
    compare(
        "slice-0",
        &[
            "--slice",
            "0",
            "--load-filaments",
            "@ROOT/filament-sla.json",
        ],
        &stock("x1c"),
        Some((0, "@ROOT/filament-sla.json")),
    );
}

#[test]
fn second_filament_slot_with_sla_file_reports_invalid_technology() {
    let filaments = format!(
        "{};@ROOT/filament-sla.json",
        compat("filament-generic-pla.json")
    );
    compare(
        "slot-2",
        &["--slice", "1", "--load-filaments", &filaments],
        &stock("x1c"),
        Some((0, "@ROOT/filament-sla.json")),
    );
}

#[test]
fn sla_filament_file_reports_before_a_later_missing_file() {
    compare(
        "before-missing",
        &[
            "--slice",
            "1",
            "--load-filaments",
            "@ROOT/filament-sla.json;@ROOT/missing-filament.json",
        ],
        &stock("x1c"),
        Some((0, "@ROOT/filament-sla.json")),
    );
}

#[test]
fn stl_filament_files_compare_against_the_first_known_technology() {
    let settings = format!(
        "{};{}",
        compat("machine-same-name.json"),
        compat("process-compatible-including.json")
    );
    compare(
        "stl",
        &[
            "--slice",
            "1",
            "--load-settings",
            &settings,
            "--load-filaments",
            "@ROOT/filament-sla.json;@ROOT/filament-fff.json",
        ],
        &path("tests/parity/stl-exact-repeated-corners/clean.stl"),
        Some((1, "@ROOT/filament-fff.json")),
    );
}

#[test]
fn sla_filament_file_without_debug_log_reports_invalid_technology() {
    compare(
        "debug-0",
        &[
            "--debug",
            "0",
            "--slice",
            "1",
            "--load-filaments",
            "@ROOT/filament-sla.json",
        ],
        &stock("x1c"),
        None,
    );
}
