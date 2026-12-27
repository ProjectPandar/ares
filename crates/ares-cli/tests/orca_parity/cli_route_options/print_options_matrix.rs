use std::path::{Path, PathBuf};

use crate::{load_settings_cli::preset_files, runner::OrcaRunner};

use super::support::{
    SAVED_PRISM, SAVED_TWO_OBJ, case_root, compare_parity_dynamic, saved_input, write_cube_stl,
};

const OPTIONS: [(&str, &[&str]); 5] = [
    ("walls", &["--wall-loops", "4"]),
    ("brim", &["--brim-type=no_brim"]),
    ("filament", &["--filament-diameter", "1.75"]),
    ("nozzle", &["--nozzle-diameter", "0.6"]),
    ("height", &["--printable-height", "200"]),
];

fn presets() -> Vec<String> {
    let root = case_root("print-options-matrix-presets");
    let files = preset_files(&root, "Creality", "Creality Ender-3 0.4 nozzle");
    vec![
        "--load-settings".to_owned(),
        files[..2].join(";"),
        "--load-filaments".to_owned(),
        files[2..].join(";"),
    ]
}

fn inputs(root: &Path) -> Vec<(&'static str, Vec<PathBuf>)> {
    let stl = write_cube_stl(root);
    let obj = saved_input("tests/parity/export-stl-direct/cube.obj");
    let amf = saved_input("tests/parity/export-stl-direct/cube.amf");
    let drc = saved_input("tests/parity/drc/cube_edgebreaker.drc");
    let saved = saved_input("tests/parity/adaptive-cubic-bodies/mk4-stock.3mf");
    let prism = saved_input(SAVED_PRISM);
    let two = saved_input(SAVED_TWO_OBJ);
    let plain = saved_input("tests/parity/export-stl-plain-raw/plain.3mf");
    vec![
        ("obj", vec![obj.clone()]),
        ("amf", vec![amf]),
        ("stl-obj", vec![stl.clone(), obj.clone()]),
        ("obj-stl", vec![obj.clone(), stl.clone()]),
        ("saved-stl", vec![saved.clone(), stl.clone()]),
        ("saved-obj", vec![saved.clone(), obj]),
        ("two-saved", vec![prism, two]),
        ("plain-3mf", vec![plain]),
        ("drc", vec![drc]),
    ]
}

fn run_action(action_label: &str, action: &[&str], action_index: usize) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = case_root(&format!("matrix-{action_label}"));
    let presets = presets();
    let inputs = inputs(&root);
    for (input_index, (input_label, files)) in inputs.iter().enumerate() {
        if action_label == "assemble" && *input_label == "amf" {
            continue;
        }
        for (preset_index, preset) in [None, Some(&presets)].into_iter().enumerate() {
            let (option_label, option) =
                OPTIONS[(input_index * 2 + preset_index + action_index) % OPTIONS.len()];
            let mut options: Vec<String> = option.iter().map(|arg| (*arg).to_owned()).collect();
            if let Some(preset) = preset {
                options.extend(preset.iter().cloned());
            }
            let refs = options.iter().map(String::as_str).collect::<Vec<_>>();
            let preset_label = if preset_index == 0 { "n" } else { "p" };
            compare_parity_dynamic(
                &runner,
                &format!("{action_label}-{input_label}-{preset_label}-{option_label}"),
                (action, &refs),
                files,
            );
        }
    }
}

#[test]
fn slice_zero_accepts_print_options_on_every_input() {
    run_action("slice0", &["--slice", "0", "--outputdir", "out"], 0);
}

#[test]
fn slice_zero_arrange_one_accepts_print_options_on_every_input() {
    run_action(
        "slice0-arrange1",
        &["--slice", "0", "--arrange", "1", "--outputdir", "out"],
        1,
    );
}

#[test]
fn slice_zero_export_3mf_accepts_print_options_on_every_input() {
    run_action(
        "slice0-export3mf",
        &[
            "--slice",
            "0",
            "--export-3mf",
            "exp.3mf",
            "--outputdir",
            "out",
        ],
        2,
    );
}

#[test]
fn export_3mf_accepts_print_options_on_every_input() {
    run_action(
        "export3mf",
        &["--export-3mf", "exp.3mf", "--outputdir", "out"],
        3,
    );
}

#[test]
fn export_settings_accepts_print_options_on_every_input() {
    run_action(
        "export-settings",
        &[
            "--export-settings",
            "out/settings.json",
            "--outputdir",
            "out",
        ],
        4,
    );
}

#[test]
fn export_stl_accepts_print_options_on_every_input() {
    run_action("export-stl", &["--export-stl", "--outputdir", "out"], 0);
}

#[test]
fn info_accepts_print_options_on_every_input() {
    run_action("info", &["--info", "--outputdir", "out"], 1);
}

#[test]
fn assemble_slice_zero_accepts_print_options_on_every_input() {
    run_action(
        "assemble",
        &["--assemble", "--slice", "0", "--outputdir", "out"],
        2,
    );
}
