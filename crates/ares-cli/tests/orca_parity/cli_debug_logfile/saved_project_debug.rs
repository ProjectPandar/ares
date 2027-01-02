use std::{fs, path::Path, process::Command};

use super::saved_template::artifact_dir;
use crate::{
    case_support::cli_no_check::inventory,
    native_wall_clock::result_comparison_bytes,
    runner::{OrcaRunner, repo_root},
};

const CUBE: &str = "mesh-edge-pairing/cube-control.3mf";
const X1C: &str = "adaptive-cubic-bodies/x1c-stock.3mf";
const TWO_PLATES: &str = "custom-gcode-overview/two-plates.3mf";

#[test]
fn saved_project_debug_warnings_match_native_on_info_and_slice_routes() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for (fixture, flags) in [
        (CUBE, &["--info"][..]),
        (CUBE, &["--slice", "1"]),
        (X1C, &["--info"]),
        (X1C, &["--slice", "1"]),
        (TWO_PLATES, &["--slice", "0"]),
        (TWO_PLATES, &["--slice", "1"]),
    ] {
        compare(&runner, fixture, &[&["--debug", "2"], flags].concat());
    }
}

#[test]
fn saved_project_debug_warning_controls_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for (fixture, flags) in [
        (
            CUBE,
            &[
                "--debug",
                "2",
                "--filament-colour",
                "#FF0000",
                "--slice",
                "1",
            ][..],
        ),
        (
            CUBE,
            &["--debug", "2", "--logfile", "custom.log", "--slice", "1"],
        ),
        (X1C, &["--debug", "1", "--slice", "1"]),
        (X1C, &["--debug", "0", "--slice", "1"]),
    ] {
        compare(&runner, fixture, flags);
    }
    let bare = fs::read(repo_root().join("tests/parity").join(CUBE)).unwrap();
    let bare = strip_palette_options(&bare);
    compare_bytes_owned(
        &runner,
        CUBE,
        &[
            "--debug".to_owned(),
            "2".to_owned(),
            "--filament-colour".to_owned(),
            "#FF0000".to_owned(),
            "--slice".to_owned(),
            "0".to_owned(),
        ],
        &bare,
    );
}

#[test]
fn saved_project_debug_load_group_routes_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let arachne = repo_root().join("tests/parity/arachne");
    let explicit_settings = format!(
        "{};{}",
        arachne.join("machine.json").display(),
        arachne.join("process.json").display()
    );
    let explicit_filament = arachne.join("filament.json").display().to_string();
    let explicit = |tail: &[&str]| {
        let mut args = vec![
            "--debug".to_owned(),
            "2".to_owned(),
            "--load-settings".to_owned(),
            explicit_settings.clone(),
            "--load-filaments".to_owned(),
            explicit_filament.clone(),
        ];
        args.extend(tail.iter().map(|value| (*value).to_owned()));
        args
    };
    let args = |flags: &[&str]| {
        flags
            .iter()
            .map(|value| (*value).to_owned())
            .collect::<Vec<String>>()
    };
    let mk4 = "extruded-weight-totals/mk4-stock.3mf";
    let class = "config-float-header/class.3mf";
    let x1c = "adaptive-cubic-bodies/x1c-stock.3mf";
    let cases: Vec<(&str, Vec<String>)> = vec![
        (CUBE, args(&["--debug", "2", "--slice", "2"])),
        (CUBE, args(&["--debug", "2", "--export-3mf", "out.3mf"])),
        (CUBE, args(&["--debug", "2", "--export-stl"])),
        (CUBE, args(&["--debug", "2", "--export-stls", "stls"])),
        (
            CUBE,
            args(&["--debug", "2", "--export-settings", "out.json"]),
        ),
        (CUBE, args(&["--debug", "2", "--uptodate", "--slice", "0"])),
        (
            CUBE,
            args(&["--debug", "2", "--repetitions", "2", "--slice", "0"]),
        ),
        (
            "custom-gcode-overview/two-plates.3mf",
            args(&["--debug", "2", "--skip-modified-gcodes", "--slice", "0"]),
        ),
        (mk4, explicit(&["--slice", "0", "--outputdir", "out"])),
        (mk4, explicit(&["--export-3mf", "out.3mf"])),
        (
            mk4,
            explicit(&[
                "--slice",
                "0",
                "--outputdir",
                "out",
                "--filament-colour",
                "#112233",
            ]),
        ),
        (
            mk4,
            explicit(&[
                "--slice",
                "0",
                "--outputdir",
                "out",
                "--load-slicedata",
                "sd",
            ]),
        ),
        (class, explicit(&["--slice", "0", "--outputdir", "out"])),
        (class, args(&["--debug", "2", "--uptodate", "--slice", "0"])),
        (x1c, args(&["--debug", "2", "--slice", "0"])),
        (x1c, args(&["--debug", "2", "--export-3mf", "out.3mf"])),
        (
            "validation/print-bed-two-plates.3mf",
            args(&["--debug", "2", "--slice", "0"]),
        ),
        (
            "validation/print-bed-two-plates.3mf",
            args(&["--debug", "2", "--slice", "5"]),
        ),
        (
            "validation/print-bed-two-plates.3mf",
            args(&["--debug", "2", "--repetitions", "2", "--slice", "0"]),
        ),
        (
            "validation/print-bed-two-plates.3mf",
            args(&["--debug", "2", "--arrange", "1", "--export-3mf", "out.3mf"]),
        ),
        (
            "sweep-parity/a1-timelapse-toolchange.3mf",
            args(&["--debug", "2", "--slice", "0"]),
        ),
        (
            "sweep-parity/a1-timelapse-toolchange.3mf",
            args(&["--debug", "2", "--info"]),
        ),
        (
            "mixed-filament-runtime/parts-control.3mf",
            explicit(&["--slice", "0", "--outputdir", "out"]),
        ),
        (
            "type1-zero-ramming-wipe-path/same-head-short.3mf",
            explicit(&["--slice", "0", "--outputdir", "out"]),
        ),
        (
            "type1-same-head-skip-points/h2c-same-head-skip-off.3mf",
            explicit(&["--slice", "0", "--outputdir", "out"]),
        ),
        (
            "pa-variant/distinct.3mf",
            args(&["--debug", "2", "--slice", "0"]),
        ),
    ];
    for (fixture, flags) in cases {
        compare_owned(&runner, fixture, &flags);
    }
}

fn compare(runner: &OrcaRunner, fixture: &str, flags: &[&str]) {
    let argv: Vec<String> = flags.iter().map(|value| (*value).to_owned()).collect();
    compare_owned(runner, fixture, &argv);
}

fn compare_owned(runner: &OrcaRunner, fixture: &str, flags: &[String]) {
    let bytes = fs::read(repo_root().join("tests/parity").join(fixture)).unwrap();
    compare_bytes_owned(runner, fixture, flags, &bytes);
}

fn compare_bytes_owned(runner: &OrcaRunner, _fixture: &str, flags: &[String], bytes: &[u8]) {
    let root = artifact_dir("saved-project-debug-");
    let argv: Vec<String> = flags
        .iter()
        .cloned()
        .chain([
            "--outputdir".to_owned(),
            "out".to_owned(),
            "input.3mf".to_owned(),
        ])
        .collect();
    let mut outputs = Vec::new();
    for (side, bin) in [
        ("native", runner.bin().as_path()),
        ("ares", Path::new(env!("CARGO_BIN_EXE_ares"))),
    ] {
        let work = root.join(side);
        let cwd = work.join("cwd");
        let tmp = work.join("tmp");
        let appdir = crate::orca_job_appdir::job_appdir(work.join("app"));
        fs::create_dir_all(cwd.join("out")).unwrap();
        fs::create_dir_all(cwd.join("stls")).unwrap();
        fs::create_dir_all(cwd.join("sd")).unwrap();
        fs::create_dir_all(&tmp).unwrap();
        fs::write(cwd.join("input.3mf"), bytes).unwrap();
        let output = Command::new(bin)
            .current_dir(&cwd)
            .env("TMPDIR", &tmp)
            .env("LC_ALL", "C")
            .env("ORCA_250_JOB_APPDIR", &appdir)
            .env("ORCA_JOB_APPDIR", &appdir)
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .args(&argv)
            .output()
            .unwrap();
        outputs.push((side, cwd, appdir, output));
    }
    let (_, native_cwd, native_appdir, native_out) = &outputs[0];
    let (_, ares_cwd, ares_appdir, ares_out) = &outputs[1];
    assert_eq!(native_out.status.code(), ares_out.status.code(), "{root:?}");
    assert_eq!(ares_out.stdout, native_out.stdout, "{root:?}");
    assert_eq!(ares_out.stderr, native_out.stderr, "{root:?}");
    assert_eq!(inventory(ares_cwd), inventory(native_cwd), "{root:?}");
    let report = native_cwd.join("out/result.json");
    if report.exists() {
        assert_eq!(
            result_comparison_bytes(&fs::read(ares_cwd.join("out/result.json")).unwrap()),
            result_comparison_bytes(&fs::read(&report).unwrap()),
            "{root:?}"
        );
    }
    let log_name = flags
        .windows(2)
        .find(|pair| pair[0] == "--logfile")
        .map_or("00000.log", |pair| pair[1].as_str());
    let read = |cwd: &Path, appdir: &Path| {
        let path = cwd.join(log_name);
        fs::read_to_string(&path)
            .ok()
            .map(|text| normalize_log(&text, appdir))
    };
    let native_log = read(native_cwd, native_appdir);
    let ares_log = read(ares_cwd, ares_appdir);
    assert_eq!(ares_log, native_log, "{root:?}: {argv:?}");
    assert!(
        !cwd_has_default_log(native_cwd, ares_cwd, log_name),
        "{root:?}: both files exist"
    );
}

fn cwd_has_default_log(native: &Path, ares: &Path, log_name: &str) -> bool {
    log_name != "00000.log" && native.join("00000.log").exists() != ares.join("00000.log").exists()
}

fn normalize_log(text: &str, appdir: &Path) -> String {
    let mut normalized = text.to_owned();
    let resources =
        regex::Regex::new(r"[^\s]+?(?:/resources|/share/OrcaSlicer)(/profiles/BBL/)").unwrap();
    normalized = resources
        .replace_all(&normalized, "<RESOURCES>$1")
        .into_owned();
    for prefix in [
        appdir.join("resources").display().to_string(),
        repo_root().join("target/resources").display().to_string(),
    ] {
        normalized = normalized.replace(&prefix, "<RESOURCES>");
    }
    let timestamp = regex::Regex::new(r"\d{4}-\d{2}-\d{2}[ T]\d{2}:\d{2}:\d{2}(\.\d+)?").unwrap();
    let address = regex::Regex::new(r"0x[0-9a-fA-F]+").unwrap();
    let normalized = address
        .replace_all(&timestamp.replace_all(&normalized, "<TIME>"), "<ADDR>")
        .into_owned();
    normalized
        .lines()
        .filter(|line| {
            ![
                "error_code 65542, description: EGL",
                "error_code 65550, description: Failed to detect any supported platform",
                "Failed to create OpenGL 3.3 compatibility context",
                "glfwInit return error",
                "Failed to create GLFW window",
                "OpenGL context unavailable",
                "init opengl failed!",
                "can not get shader",
                "decode png to mem failed.",
            ]
            .iter()
            .any(|prefix| line.starts_with(prefix))
        })
        .collect::<Vec<_>>()
        .join("\n")
        + "\n"
}

#[test]
fn saved_project_one_filament_wrapping_keeps_prime_tower() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let filament = repo_root()
        .join("tests/parity/arachne/filament.json")
        .display()
        .to_string();
    for flag in [
        "--enable-wrapping-detection",
        "--enable-wrapping-detection=1",
    ] {
        compare_owned(
            &runner,
            "h2c-stock-nozzles/06-dual.3mf",
            &[
                "--debug".to_owned(),
                "2".to_owned(),
                "--load-filaments".to_owned(),
                filament.clone(),
                flag.to_owned(),
                "--slice".to_owned(),
                "0".to_owned(),
            ],
        );
    }
}

fn strip_palette_options(input: &[u8]) -> Vec<u8> {
    use std::io::{Cursor, Read, Write};
    let mut archive = zip::ZipArchive::new(Cursor::new(input)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut file = archive.by_index(index).unwrap();
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).unwrap();
        if file.name() == "Metadata/project_settings.config" {
            let mut settings: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
            if let Some(object) = settings.as_object_mut() {
                object.remove("filament_colour");
                object.remove("filament_settings_id");
            }
            bytes = settings.to_string().into_bytes();
        }
        output
            .start_file(
                file.name(),
                zip::write::SimpleFileOptions::DEFAULT.compression_method(file.compression()),
            )
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}
