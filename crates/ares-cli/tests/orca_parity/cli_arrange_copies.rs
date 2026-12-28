//! Saved-plate `--repetitions` copy count, placement, order, `sliced_count`,
//! wipe-tower start position and anchor restore, spiral-vase duplication, and
//! CLI project tower handling.
#![cfg(target_os = "linux")]

use std::{
    collections::BTreeSet,
    fs,
    io::{Cursor, Read, Write},
    path::{Path, PathBuf},
    process::Command,
};

use serde_json::{Value, json};

use crate::{
    artifacts, golden::compare_ordered_bytes_generator_only,
    native_wall_clock::result_comparison_bytes, runner::OrcaRunner,
};

const SAVED: &[u8] =
    include_bytes!("../../../../tests/parity/interface-shells/two-region-prism.3mf");
const TWO: &[u8] =
    include_bytes!("../../../../tests/parity/aligned-seam-rotated-object/rotated-two-cubes.3mf");
const TINY: &[u8] = include_bytes!("../../../../tests/parity/convert-unit-inputs/tiny.3mf");
const TOWER: &[u8] = include_bytes!(
    "../../../../tests/parity/validation/skirt_wipe_tower_flush/per-object-tower.3mf"
);
const K1: &[u8] = include_bytes!("../../../../tests/parity/seam-paint-spiral/k1-plain.3mf");
const TWO_PLATES: &[u8] =
    include_bytes!("../../../../tests/parity/custom-gcode-overview/two-plates.3mf");
const PRINT_BED_TWO_PLATES: &[u8] =
    include_bytes!("../../../../tests/parity/validation/print-bed-two-plates.3mf");
const FOREIGN_TOWER: &[u8] =
    include_bytes!("../../../../tests/parity/cli-arrange-copies/fa-n2sup.3mf");
const MACHINE: &[u8] =
    include_bytes!("../../../../tests/parity/direct-stl-process-compatibility/machine.json");
const PROCESS: &[u8] =
    include_bytes!("../../../../tests/parity/direct-stl-process-compatibility/process.json");
const FILAMENT: &[u8] =
    include_bytes!("../../../../tests/parity/direct-stl-process-compatibility/filament.json");

const SPIRAL: &[&str] = &[
    "--spiral-mode=1",
    "--wall-loops=1",
    "--sparse-infill-density=0%",
    "--top-shell-layers=0",
];

#[test]
fn scaled_copies_choose_fitting_count_and_report_sliced_count_like_native() {
    for (label, name, bytes, scale, repetitions, expected) in [
        ("saved-scale3-rep9", "saved.3mf", SAVED, "3", "9", 8),
        ("two-scale5-rep20", "two.3mf", TWO, "5", "20", 6),
        ("two-scale7-rep4", "two.3mf", TWO, "7", "4", 3),
    ] {
        let run = compare(
            label,
            name,
            bytes,
            true,
            &["--scale", scale, "--repetitions", repetitions],
        );
        assert_eq!(run.native_sliced_count, Some(expected), "{label}");
    }
}

#[test]
fn copies_positions_and_order_match_native() {
    for (label, name, bytes, flags) in [
        (
            "saved-rep2",
            "saved.3mf",
            SAVED,
            &["--repetitions", "2"][..],
        ),
        ("two-rep2", "two.3mf", TWO, &["--repetitions", "2"]),
        ("saved-rep30", "saved.3mf", SAVED, &["--repetitions", "30"]),
        ("saved-rep60", "saved.3mf", SAVED, &["--repetitions", "60"]),
        ("two-rep60", "two.3mf", TWO, &["--repetitions", "60"]),
        (
            "saved-rep2-skip22",
            "saved.3mf",
            SAVED,
            &["--repetitions", "2", "--skip-objects", "22"],
        ),
    ] {
        compare(label, name, bytes, true, flags);
    }
}

#[test]
fn copies_keep_native_wipe_tower_start_position() {
    compare(
        "tower-rep2",
        "tower.3mf",
        TOWER,
        false,
        &["--repetitions", "2"],
    );
}

#[test]
fn two_plate_copies_keep_other_plate_and_tower_match_native() {
    compare(
        "two-plates-slice2-rep2",
        "two-plates.3mf",
        TWO_PLATES,
        true,
        &["--slice", "2", "--repetitions", "2"],
    );
}

#[test]
fn print_sequence_by_object_copies_match_native() {
    compare(
        "k1-by-object-rep3",
        "k1.3mf",
        K1,
        false,
        &["--repetitions", "3", "--print-sequence=by object"],
    );
}

#[test]
fn spiral_vase_skips_duplication_like_native() {
    let mut by_layer = SPIRAL.to_vec();
    by_layer.extend(["--repetitions", "2"]);
    compare("k1-spiral-layer-rep2", "k1.3mf", K1, false, &by_layer);
    let mut by_object = SPIRAL.to_vec();
    by_object.extend(["--repetitions", "2", "--print-sequence=by object"]);
    compare("k1-spiral-by-object-rep2", "k1.3mf", K1, false, &by_object);
}

#[test]
fn plain_3mf_reports_requested_sliced_count_like_native() {
    let run = compare("tiny-rep3", "tiny.3mf", TINY, true, &["--repetitions", "3"]);
    assert_eq!(run.native_sliced_count, Some(3));
}

#[test]
fn no_fitting_copy_restores_original_and_reaches_volume_check() {
    for (label, name, bytes, flags) in [
        (
            "saved-scale20-rep2",
            "saved.3mf",
            SAVED,
            &["--scale", "20", "--repetitions", "2"][..],
        ),
        (
            "saved-scale20-rep2-rot",
            "saved.3mf",
            SAVED,
            &["--scale", "20", "--repetitions", "2", "--allow-rotations"],
        ),
        (
            "two-scale20-rep2",
            "two.3mf",
            TWO,
            &["--scale", "20", "--repetitions", "2"],
        ),
    ] {
        compare(label, name, bytes, true, flags);
    }
}

#[test]
fn non_fitting_scaled_copies_match_native() {
    for (label, name, bytes, scale, repetitions) in [
        ("saved-scale3-rep20", "saved.3mf", SAVED, "3", "20"),
        ("two-scale3-rep20", "two.3mf", TWO, "3", "20"),
        ("saved-scale5-rep2", "saved.3mf", SAVED, "5", "2"),
        ("two-scale5-rep9", "two.3mf", TWO, "5", "9"),
        ("saved-scale7-rep4", "saved.3mf", SAVED, "7", "4"),
        ("two-scale7-rep4", "two.3mf", TWO, "7", "4"),
    ] {
        compare(
            label,
            name,
            bytes,
            true,
            &["--scale", scale, "--repetitions", repetitions],
        );
    }
}

#[test]
fn no_fitting_copy_keeps_native_tower_anchor_rules() {
    let saved_x0 = rewrite_project_settings(SAVED, |settings| {
        settings["wipe_tower_x"] = json!(["0"]);
    });
    compare(
        "saved-x0-scale6-rep2",
        "saved-x0.3mf",
        &saved_x0,
        true,
        &["--scale", "6", "--repetitions", "2"],
    );
    let machine = machine_with_bed(256, 256, 261);
    compare_with_machine(
        "two-plates-short-list-scale2-rep2",
        "two-plates-short.3mf",
        PRINT_BED_TWO_PLATES,
        (&machine, true),
        &["--slice", "2", "--scale", "2", "--repetitions", "2"],
    );
}

#[test]
fn foreign_project_tower_arrange_positions_match_native() {
    compare(
        "foreign-tower-arrange",
        "fa-n2sup.3mf",
        FOREIGN_TOWER,
        false,
        &["--slice", "0"],
    );
}

struct Run {
    native_sliced_count: Option<u64>,
}

fn compare(label: &str, name: &str, bytes: &[u8], presets: bool, flags: &[&str]) -> Run {
    compare_with_machine(label, name, bytes, (MACHINE, presets), flags)
}

fn compare_with_machine(
    label: &str,
    name: &str,
    bytes: &[u8],
    (machine, presets): (&[u8], bool),
    flags: &[&str],
) -> Run {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return Run {
            native_sliced_count: None,
        };
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("cli-arrange-copies-{label}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let preset_files = if presets {
        let paths = [
            ("machine.json", machine),
            ("process.json", PROCESS),
            ("filament.json", FILAMENT),
        ]
        .map(|(file, data)| {
            let path = root.join(file);
            fs::write(&path, data).unwrap();
            path
        });
        Some(paths)
    } else {
        None
    };
    let mut argv: Vec<String> = ["--debug", "0", "--outputdir", "out"]
        .into_iter()
        .map(str::to_owned)
        .collect();
    if !flags
        .iter()
        .any(|flag| *flag == "--slice" || flag.starts_with("--slice="))
    {
        argv.extend(["--slice".into(), "1".into()]);
    }
    if let Some([machine, process, filament]) = preset_files.as_ref() {
        argv.extend([
            "--load-settings".into(),
            format!("{};{}", machine.display(), process.display()),
            "--load-filaments".into(),
            filament.display().to_string(),
        ]);
    }
    argv.extend(flags.iter().map(|flag| (*flag).to_owned()));
    let input = root.join(name);
    fs::write(&input, bytes).unwrap();
    argv.push(input.display().to_string());
    let run = |bin: &Path, engine: &str| -> (Option<i32>, Vec<u8>, Vec<u8>, PathBuf) {
        let cwd = root.join(engine);
        fs::create_dir_all(cwd.join("out")).unwrap();
        let output = crate::runner::native_command::output(
            Command::new(bin)
                .current_dir(&cwd)
                .env_remove("DISPLAY")
                .env_remove("WAYLAND_DISPLAY")
                .args(&argv),
        );
        (output.status.code(), output.stdout, output.stderr, cwd)
    };
    let (native_code, native_stdout, native_stderr, native_cwd) = run(runner.bin(), "native");
    let (ares_code, ares_stdout, ares_stderr, ares_cwd) =
        run(Path::new(env!("CARGO_BIN_EXE_ares")), "ares");
    let context = format!("{label}; {root:?}");
    assert_eq!(ares_code, native_code, "exit: {context}");
    assert_eq!(ares_stdout, native_stdout, "stdout: {context}");
    assert_eq!(ares_stderr, native_stderr, "stderr: {context}");
    assert_eq!(
        out_inventory(&ares_cwd),
        out_inventory(&native_cwd),
        "inventory: {context}"
    );
    let native_report = fs::read(native_cwd.join("out/result.json")).ok();
    let ares_report = fs::read(ares_cwd.join("out/result.json")).ok();
    let native_json: Option<Value> = native_report
        .as_deref()
        .and_then(|bytes| serde_json::from_slice(bytes).ok());
    match (native_report, ares_report) {
        (Some(native), Some(ares)) => assert_eq!(
            result_comparison_bytes(&ares),
            result_comparison_bytes(&native),
            "result.json: {context}"
        ),
        (None, None) => {}
        _ => panic!("result.json presence mismatch: {context}"),
    }
    for plate in plate_gcodes(&native_cwd) {
        let native = fs::read(native_cwd.join("out").join(&plate)).unwrap();
        let ares = fs::read(ares_cwd.join("out").join(&plate)).unwrap();
        compare_ordered_bytes_generator_only(&native, &ares)
            .unwrap_or_else(|error| panic!("{plate}: {context}: {error}"));
    }
    Run {
        native_sliced_count: native_json
            .as_ref()
            .and_then(|report| report.get("sliced_count"))
            .and_then(|value| {
                value
                    .as_u64()
                    .or_else(|| value.as_str().and_then(|text| text.parse().ok()))
            }),
    }
}

fn rewrite_project_settings(bytes: &[u8], edit: impl FnOnce(&mut Value)) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let mut edit = Some(edit);
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        let mut data = Vec::new();
        entry.read_to_end(&mut data).unwrap();
        if entry.name() == "Metadata/project_settings.config" {
            let mut settings: Value = serde_json::from_slice(&data).unwrap();
            edit.take().unwrap()(&mut settings);
            data = serde_json::to_vec(&settings).unwrap();
        }
        let options =
            zip::write::SimpleFileOptions::default().compression_method(entry.compression());
        writer.start_file(entry.name(), options).unwrap();
        writer.write_all(&data).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

fn machine_with_bed(width: u32, depth: u32, height: u32) -> Vec<u8> {
    let mut machine: Value = serde_json::from_slice(MACHINE).unwrap();
    machine["printable_area"] = json!([
        "0x0",
        format!("{width}x0"),
        format!("{width}x{depth}"),
        format!("0x{depth}"),
    ]);
    machine["printable_height"] = json!(height.to_string());
    serde_json::to_vec(&machine).unwrap()
}

fn out_inventory(cwd: &Path) -> BTreeSet<String> {
    fs::read_dir(cwd.join("out"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect()
}

fn plate_gcodes(cwd: &Path) -> Vec<String> {
    let mut plates: Vec<_> = out_inventory(cwd)
        .into_iter()
        .filter(|name| name.starts_with("plate_") && name.ends_with(".gcode"))
        .collect();
    plates.sort_unstable();
    plates
}

#[path = "cli_arrange_copies/edge_cases.rs"]
mod edge_cases;
