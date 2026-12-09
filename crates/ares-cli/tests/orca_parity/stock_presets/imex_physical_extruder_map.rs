use super::{CaseInputs, OrcaRunner, VendorProfiles, export};
use crate::{
    golden,
    runner::{application, native_api_cli::NativeCase, repo_root},
};
use serde_json::{Map, json};
use std::fs;

const DUAL_GANTRY: &str = "Xplorer Dual Gantry 0.4 nozzle";
const IDEX: &str = "Xplorer IDEX 0.4 nozzle";
const IQEX: &str = "Xplorer IQEX 0.4 nozzle";

fn compare(
    vendor: &str,
    printer: &str,
    authored_map: Option<&[&str]>,
    (is_imex, nozzle_count, expected): (bool, usize, &str),
) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let repo = repo_root();
    let profiles =
        VendorProfiles::load(&repo.join("OrcaSlicer/resources/profiles"), vendor).unwrap();
    let selected = crate::select_printer(&profiles, vendor, printer).unwrap();
    let mut machine = profiles.machine(&selected.printer).unwrap();
    let process = profiles.process(&selected.process).unwrap();
    let filaments = selected
        .filaments
        .iter()
        .map(|name| profiles.filament(name).unwrap())
        .collect::<Vec<_>>();
    if let Some(map) = authored_map {
        machine.insert("physical_extruder_map".into(), json!(map));
    }
    let exported = runner
        .export_case(
            &CaseInputs {
                label: &format!("{printer} physical extruder map {expected}"),
                machine: &machine,
                process: &process,
                filaments: &filaments,
            },
            &Map::new(),
            &repo.join("tests/parity/cube10.stl"),
        )
        .unwrap();
    let settings = application::settings(&exported.project).unwrap();
    assert_eq!(settings["is_imex"], json!(if is_imex { "1" } else { "0" }));
    assert_eq!(
        settings["nozzle_diameter"],
        json!(vec!["0.4"; nozzle_count])
    );
    assert_eq!(
        settings["physical_extruder_map"],
        json!(authored_map.unwrap_or(&["0"]))
    );

    let pair = runner.slice_case(&exported).unwrap();
    let native_map = std::str::from_utf8(&pair.reference)
        .unwrap()
        .lines()
        .find_map(|line| line.strip_prefix("; physical_extruder_map = "));
    assert_eq!(native_map, Some(expected));
    let outcome = crate::compare_case(&pair);
    assert_eq!(
        outcome.status, "PASS",
        "{} {:?}",
        outcome.detail, outcome.artifacts
    );
}

#[test]
fn xplorer_dual_gantry_derives_a_two_tool_map() {
    compare("Vivedino", DUAL_GANTRY, None, (true, 2, "0,1"));
}

#[test]
fn xplorer_idex_derives_a_two_tool_map() {
    compare("Vivedino", IDEX, None, (true, 2, "0,1"));
}

#[test]
fn xplorer_iqex_derives_a_four_tool_map() {
    compare("Vivedino", IQEX, None, (true, 4, "0,1,2,3"));
}

#[test]
fn imex_preserves_a_length_matched_nonidentity_map() {
    compare(
        "Vivedino",
        IQEX,
        Some(&["0", "2", "1", "3"]),
        (true, 4, "0,2,1,3"),
    );
}

#[test]
fn non_imex_preserves_a_singleton_map_on_two_nozzles() {
    compare(
        "Ratrig",
        "RatRig V-Core 4 IDEX 300 0.4 nozzle",
        None,
        (false, 2, "0"),
    );
}

fn compare_stock_cli(printer: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let repo = repo_root();
    let vendor = "Vivedino";
    let profiles =
        VendorProfiles::load(&repo.join("OrcaSlicer/resources/profiles"), vendor).unwrap();
    let selected = crate::select_printer(&profiles, vendor, printer).unwrap();
    let exported = export(
        &runner,
        &profiles,
        &selected,
        &repo.join("tests/parity/cube10.stl"),
    )
    .unwrap();
    let native = NativeCase::slice(&runner, &exported.project, "xplorer-stock-");
    let output = native.root.join("ares.gcode");
    let cli = application::cli_command()
        .args(["slice", "-o"])
        .arg(&output)
        .arg(native.root.join("input.3mf"))
        .output()
        .unwrap();
    fs::write(native.root.join("ares.stdout"), &cli.stdout).unwrap();
    fs::write(native.root.join("ares.stderr"), &cli.stderr).unwrap();
    assert!(cli.status.success(), "CLI at {:?}: {}", output, cli.status);
    golden::compare_ordered_bytes_generator_only(
        native.native.as_bytes(),
        &fs::read(&output).unwrap(),
    )
    .unwrap_or_else(|difference| panic!("{printer} at {output:?}: {difference}"));
    eprintln!("{printer}: compared complete CLI output at {output:?}");
}

#[test]
fn xplorer_dual_gantry_06_matches_native_whole_stream() {
    compare_stock_cli("Xplorer Dual Gantry 0.6 nozzle");
}

#[test]
fn xplorer_dual_gantry_08_matches_native_whole_stream() {
    compare_stock_cli("Xplorer Dual Gantry 0.8 nozzle");
}

#[test]
fn xplorer_idex_06_matches_native_whole_stream() {
    compare_stock_cli("Xplorer IDEX 0.6 nozzle");
}

#[test]
fn xplorer_idex_08_matches_native_whole_stream() {
    compare_stock_cli("Xplorer IDEX 0.8 nozzle");
}

#[test]
fn xplorer_iqex_06_matches_native_whole_stream() {
    compare_stock_cli("Xplorer IQEX 0.6 nozzle");
}

#[test]
fn xplorer_iqex_08_matches_native_whole_stream() {
    compare_stock_cli("Xplorer IQEX 0.8 nozzle");
}
