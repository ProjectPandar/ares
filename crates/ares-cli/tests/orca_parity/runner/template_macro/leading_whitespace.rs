use std::{fs, path::Path, process::Command};

use serde_json::{Map, Value, json};

use crate::{
    case_support::cli_compatible_expression_group::stage_installed_cli,
    golden::compare_ordered_bytes_generator_only,
    presets::VendorProfiles,
    runner::{OrcaRunner, repo_root},
};

const PRINTER: &str = "Anycubic Kobra X 0.4 nozzle";
const PRISM: &[u8] =
    include_bytes!("../../../../../../tests/parity/template-macro/toolchange-prism.stl");

#[test]
fn stock_kobra_x_toolchange_renders_its_delay_table() {
    compare(None, ";;; M400 P850");
}

#[test]
fn toolchange_reads_local_vector_declared_after_whitespace() {
    compare_declaration("{ local delay_table = (0, 850, 1350)}");
}

#[test]
fn toolchange_reads_global_vector_declared_after_whitespace() {
    compare_declaration("{ global delay_table = (0, 850, 1350)}");
}

#[test]
fn toolchange_reads_local_vector_declared_without_padding() {
    compare_declaration("{local delay_table = (0, 850, 1350)}");
}

#[test]
fn toolchange_reads_global_vector_declared_without_padding() {
    compare_declaration("{global delay_table = (0, 850, 1350)}");
}

#[test]
fn toolchange_reads_padded_local_declaration_with_semicolon() {
    compare_declaration("{ local delay_table = (0, 850, 1350);}");
}

#[test]
fn toolchange_renders_a_brace_expression_without_a_declaration() {
    compare(Some("; delay {850}\nT[next_extruder]\n"), "; delay 850");
}

fn compare_declaration(declaration: &str) {
    let template = format!("{declaration}; delay {{delay_table[1]}}\nT[next_extruder]\n");
    compare(Some(&template), "; delay 850");
}

fn compare(template: Option<&str>, rendered: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("kobra-toolchange-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let presets = prepare_presets(&root, template);
    let model = root.join("prism.stl");
    fs::write(&model, PRISM).unwrap();

    let native = slice(
        runner.bin().as_path(),
        &root.join("native"),
        &presets,
        &model,
    );
    let gcode = std::str::from_utf8(&native).unwrap();
    let (executable, _) = gcode.split_once("; EXECUTABLE_BLOCK_END").unwrap();
    assert!(executable.lines().any(|line| line == "T1"), "{root:?}");
    assert!(executable.lines().any(|line| line == rendered), "{root:?}");

    let ares = slice(
        &stage_installed_cli(&root),
        &root.join("ares"),
        &presets,
        &model,
    );
    compare_ordered_bytes_generator_only(&native, &ares)
        .unwrap_or_else(|error| panic!("{error}; {root:?}"));
}

fn prepare_presets(root: &Path, template: Option<&str>) -> [String; 2] {
    let profiles = VendorProfiles::load(
        &repo_root().join("OrcaSlicer/resources/profiles"),
        "Anycubic",
    )
    .unwrap();
    let mut machine = profiles.machine(PRINTER).unwrap();
    machine.insert("retraction_distances_when_cut".into(), json!(["10"]));
    if let Some(template) = template {
        machine.insert("change_filament_gcode".into(), json!(template));
    }
    let mut process = profiles
        .process("0.20mm High Quality @Anycubic Kobra X")
        .unwrap();
    for (key, value) in [
        ("layer_height", "0.2"),
        ("initial_layer_print_height", "0.2"),
        ("enable_support", "0"),
        ("top_shell_layers", "1"),
        ("bottom_shell_layers", "1"),
        ("top_shell_thickness", "0"),
        ("bottom_shell_thickness", "0"),
        ("wall_loops", "1"),
        ("sparse_infill_density", "15%"),
        ("sparse_infill_pattern", "rectilinear"),
        ("fuzzy_skin", "none"),
        ("spiral_mode", "0"),
        ("sparse_infill_filament_id", "2"),
        ("internal_solid_filament_id", "2"),
        ("top_surface_filament_id", "2"),
        ("bottom_surface_filament_id", "2"),
        ("enable_prime_tower", "0"),
    ] {
        process.insert(key.into(), json!(value));
    }
    let mut filament = profiles
        .filament("Anycubic PLA @Anycubic Kobra X 0.4 nozzle")
        .unwrap();
    let first = write_preset(root, "filament", &filament);
    filament.insert("filament_colour".into(), json!(["#375BC2"]));
    let second = write_preset(root, "filament2", &filament);
    let settings = [
        write_preset(root, "machine", &machine),
        write_preset(root, "process", &process),
    ];
    [settings.join(";"), [first, second].join(";")]
}

fn write_preset(root: &Path, name: &str, options: &Map<String, Value>) -> String {
    let path = root.join(format!("{name}.json"));
    fs::write(&path, serde_json::to_vec(options).unwrap()).unwrap();
    path.to_str().unwrap().to_owned()
}

fn slice(bin: &Path, dir: &Path, [settings, filaments]: &[String; 2], model: &Path) -> Vec<u8> {
    fs::create_dir_all(dir.join("out")).unwrap();
    let output = Command::new(bin)
        .current_dir(dir)
        .args([
            "--slice",
            "1",
            "--outputdir",
            "out",
            "--load-settings",
            settings,
            "--load-filaments",
            filaments,
        ])
        .arg(model)
        .output()
        .unwrap();
    fs::write(dir.join("stdout"), &output.stdout).unwrap();
    fs::write(dir.join("stderr"), &output.stderr).unwrap();
    fs::write(dir.join("exit"), format!("{:?}\n", output.status.code())).unwrap();
    assert!(
        output.status.success(),
        "{dir:?} ({})\n{}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
    fs::read(dir.join("out/plate_1.gcode")).unwrap()
}
