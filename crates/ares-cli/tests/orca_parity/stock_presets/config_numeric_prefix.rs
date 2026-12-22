use std::fs;

use super::{OrcaRunner, VendorProfiles};
use crate::runner::{application, repo_root, stages};

fn run_stock_case(vendor: &str, machine: &str, process: &str, key: &str, expected: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let repo = repo_root();
    let profiles =
        VendorProfiles::load(&repo.join("OrcaSlicer/resources/profiles"), vendor).unwrap();
    let selection = crate::select_printer(&profiles, vendor, machine).unwrap();
    assert_eq!(selection.process, process);
    let directory = tempfile::Builder::new()
        .prefix("config-numeric-prefix-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let machine_file = directory.join("machine.json");
    crate::runner::write_preset(
        &machine_file,
        "machine",
        &profiles.machine(machine).unwrap(),
    )
    .unwrap();
    let process_file = directory.join("process.json");
    crate::runner::write_preset(
        &process_file,
        "process",
        &profiles.process(process).unwrap(),
    )
    .unwrap();
    let mut filament_files = Vec::new();
    for (index, name) in selection.filaments.iter().enumerate() {
        let file = directory.join(format!("filament-{index}.json"));
        crate::runner::write_preset(&file, "filament", &profiles.filament(name).unwrap()).unwrap();
        filament_files.push(file);
    }
    let machine_process = format!(
        "{};{}",
        machine_file.to_str().unwrap(),
        process_file.to_str().unwrap()
    );
    let filaments = filament_files
        .iter()
        .map(|path| path.to_str().unwrap())
        .collect::<Vec<_>>()
        .join(";");
    let model = directory.join("cube10.stl");
    fs::write(
        &model,
        crate::runner::placed_cube(&fs::read(repo.join("tests/parity/cube10.stl")).unwrap()),
    )
    .unwrap();
    stages::run(
        runner.bin(),
        [
            "--slice".to_owned(),
            "0".to_owned(),
            "--load-settings".to_owned(),
            machine_process.clone(),
            "--load-filaments".to_owned(),
            filaments.clone(),
            "--arrange".to_owned(),
            "0".to_owned(),
            "--outputdir".to_owned(),
            "native-output".to_owned(),
            model.file_name().unwrap().to_str().unwrap().to_owned(),
        ],
        stages::Stage::Slice,
        &directory,
    )
    .unwrap();
    let ares_output = directory.join("ares.gcode");
    let output = application::cli_command()
        .current_dir(&directory)
        .args([
            "slice",
            "--load-settings",
            &machine_process,
            "--load-filaments",
            &filaments,
            "-o",
        ])
        .arg(&ares_output)
        .arg(model.file_name().unwrap())
        .output()
        .unwrap();
    fs::write(directory.join("ares.stdout"), &output.stdout).unwrap();
    fs::write(directory.join("ares.stderr"), &output.stderr).unwrap();
    assert!(
        output.status.success(),
        "{vendor}/{machine}: Ares rejected raw shipped preset: {}; artifacts {}",
        String::from_utf8_lossy(&output.stderr),
        directory.display()
    );
    let native = fs::read_to_string(directory.join("native-output/plate_1.gcode")).unwrap();
    let ares = fs::read_to_string(&ares_output).unwrap();
    let native_line = serialized_line(&native, key);
    assert_eq!(
        native_line,
        Some(format!("; {key} = {expected}")),
        "{vendor}/{machine}: Native line differs; artifacts {}",
        directory.display()
    );
    assert_eq!(
        serialized_line(&ares, key),
        native_line,
        "{vendor}/{machine}: Ares line differs; artifacts {}",
        directory.display()
    );
}

fn serialized_line(gcode: &str, key: &str) -> Option<String> {
    let prefix = format!("; {key} = ");
    gcode
        .lines()
        .find(|line| line.starts_with(&prefix))
        .map(str::to_owned)
}

#[test]
fn stock_config_numeric_prefix_prusa_miniis_infill_anchor_loads() {
    run_stock_case(
        "Prusa",
        "Prusa MINIIS 0.4 nozzle",
        "0.20mm Standard @MINIIS",
        "infill_anchor",
        "2",
    );
}

#[test]
fn stock_config_numeric_prefix_creality_ender3_neo_top_shell_newline_loads() {
    run_stock_case(
        "Creality",
        "Creality Ender-3 Neo 0.4 nozzle",
        "0.20mm Standard @Creality Ender-3 Neo 0.4 nozzle",
        "top_shell_layers",
        "4",
    );
}
