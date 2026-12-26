use std::{fs, path::Path};

use serde_json::Value;

use super::{ARCHIVE, ascii_terminators::ascii_cube, cube_stl, invoke_export, prepare_pair};
use crate::load_settings_cli::preset_files;

#[path = "multi_stl_overflow.rs"]
mod multi_stl_overflow;
#[path = "multi_stl_selected_plate.rs"]
mod multi_stl_selected_plate;

const SHORT_PROBE: &[u8] = b"solid short\nendsolid short\n";
const SLICE: &[&str] = &["--slice", "1", "--arrange", "1", "--outputdir", "out"];
const LOADED: &[&str] = &[
    "--load-settings",
    "machine.json;process.json",
    "--load-filaments",
    "filament-0.json",
];
const PLATE: &str = "out/plate_1.gcode";

#[test]
fn unsliced_3mf_export_reports_stl_model_load_failure() {
    compare_load_failure(
        bad_facet_terminator().as_bytes(),
        &["--arrange", "0", "--export-3mf", ARCHIVE],
        ARCHIVE,
        None,
    );
}

#[test]
fn sliced_3mf_export_reports_stl_model_load_failure() {
    compare_load_failure(
        SHORT_PROBE,
        &[
            LOADED,
            &["--slice", "1", "--arrange", "1", "--export-3mf", ARCHIVE],
        ]
        .concat(),
        ARCHIVE,
        None,
    );
}

#[test]
fn direct_slice_with_loaded_presets_reports_stl_model_load_failure() {
    compare_load_failure(&misaligned_binary(), &[SLICE, LOADED].concat(), PLATE, None);
}

#[test]
fn settings_export_reports_stl_model_load_failure() {
    compare_load_failure(
        bad_facet_terminator().as_bytes(),
        &[LOADED, &["--export-settings", "out.json"]].concat(),
        "out.json",
        None,
    );
}

#[test]
fn slice_adapter_with_loaded_presets_reports_stl_model_load_failure() {
    let args = [&["slice"][..], LOADED, &["-o", "out.gcode"]].concat();
    compare_load_failure(SHORT_PROBE, &[SLICE, LOADED].concat(), PLATE, Some(&args));
}

#[test]
fn direct_slice_with_default_presets_reports_stl_model_load_failure() {
    compare_load_failure(&misaligned_binary(), SLICE, PLATE, None);
}

fn bad_facet_terminator() -> String {
    ascii_cube().replacen("    endloop\n", "    endloopX\n", 1)
}

fn misaligned_binary() -> Vec<u8> {
    let mut stl = cube_stl(10.0);
    stl[92..96].copy_from_slice(&(-1.0_f32).to_le_bytes());
    stl.push(0);
    stl
}

fn compare_load_failure(
    stl: &[u8],
    native_args: &[&str],
    output: &str,
    ares_adapter: Option<&[&str]>,
) {
    let Some((runner, native, ares)) = prepare_pair(stl) else {
        return;
    };
    if native_args.contains(&"--load-settings") {
        preset_files(&native, "Creality", "Creality Ender-3 0.4 nozzle");
        for file in ["machine.json", "process.json", "filament-0.json"] {
            fs::copy(native.join(file), ares.join(file)).unwrap();
        }
    }
    assert_load_failure(runner.bin(), &native, native_args, output);
    let (ares_args, ares_output) =
        ares_adapter.map_or((native_args, output), |args| (args, "out.gcode"));
    assert_load_failure(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &ares,
        ares_args,
        ares_output,
    );
}

fn assert_load_failure(bin: &Path, dir: &Path, args: &[&str], output: &str) {
    let report_dir = dir.join(Path::new(output).parent().unwrap());
    fs::create_dir_all(&report_dir).unwrap();
    let run = invoke_export(bin, dir, &[args, &["model.stl"]].concat());
    let status = run.status.code();
    fs::write(dir.join("exit"), format!("{}\n", status.unwrap())).unwrap();
    assert!(!dir.join(output).exists(), "{dir:?}: wrote {output}");
    assert!(
        !dir.join("plate_1.gcode").exists(),
        "{dir:?}: wrote plate_1.gcode"
    );
    let report = report_dir.join("result.json");
    let bytes =
        fs::read(&report).unwrap_or_else(|error| panic!("{report:?}: {error}; exit {status:?}"));
    let result: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(result["return_code"], -6, "{report:?}; exit {status:?}");
    assert_eq!(status, Some(250), "{dir:?}");
}
