use crate::{
    golden,
    runner::{OrcaRunner, application, native_api_cli::NativeCase, stages},
};
use std::{fs, path::Path, process::Command};

const IOI: &[u8] = include_bytes!("../../../../tests/parity/arachne-ioi-proximity/mk4-ioi.3mf");
const IOI_SHARED: &[u8] =
    include_bytes!("../../../../tests/parity/arachne-ioi-proximity/mk4-ioi-shared.3mf");
const IO: &[u8] = include_bytes!("../../../../tests/parity/arachne-ioi-proximity/mk4-io.3mf");
const OI: &[u8] = include_bytes!("../../../../tests/parity/arachne-ioi-proximity/mk4-oi.3mf");
const X1C_ARACHNE: &[u8] = include_bytes!(
    "../../../../tests/parity/wall-generator-arachne/x1c-wall-generator-arachne.3mf"
);
const X1C_ARACHNE_SHA256: &str = "c93f999d6ac47509ecf1f6a7c194df49bdba5a87099c261ba51e28d6200bcc98";
const MK4_STOCK: &[u8] =
    include_bytes!("../../../../tests/parity/sparse-pattern-solid-anchor/mk4-stock.3mf");
const MK4_STOCK_SHA256: &str = "95dca79f8de403d14ccb1ce9230776cd5f33c8dfa2a859a4d5091ca222ad98fe";

#[test]
fn mk4_arachne_orders_variable_width_inner_walls_by_proximity() {
    compare_plate(IOI, "inner-outer-inner wall");
}

#[test]
fn mk4_arachne_prints_shared_inner_walls_with_their_outer_group() {
    compare_plate(IOI_SHARED, "inner-outer-inner wall");
}

#[test]
fn mk4_arachne_retains_inner_before_outer_order_on_a_slotted_plate() {
    compare_plate(IO, "inner wall/outer wall");
}

#[test]
fn mk4_arachne_retains_outer_before_inner_order_on_a_slotted_plate() {
    compare_plate(OI, "outer wall/inner wall");
}

fn compare_plate(input: &[u8], sequence: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("Arachne proximity requires Native OrcaSlicer");
        return;
    };
    let catalog = std::env::var_os("ARES_PARITY_PROJECT_PRESET_CATALOG")
        .expect("MK4 projects require a project preset catalog");
    let catalog = Path::new(&catalog);
    let datadir = catalog.parent().unwrap().join("native");
    let dir = tempfile::Builder::new()
        .prefix("arachne-proximity-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let project = dir.join("input.3mf");
    let native_dir = dir.join("native");
    fs::create_dir(&native_dir).unwrap();
    fs::write(&project, input).unwrap();
    stages::run(
        runner.bin(),
        [
            "--datadir",
            datadir.to_str().unwrap(),
            "--slice",
            "1",
            "--outputdir",
            native_dir.to_str().unwrap(),
            project.to_str().unwrap(),
        ]
        .map(str::to_owned),
        stages::Stage::Slice,
        &dir,
    )
    .unwrap();
    let native = fs::read(native_dir.join("plate_1.gcode")).unwrap();
    let native_text = std::str::from_utf8(&native).unwrap();
    for setting in [
        "; wall_generator = arachne",
        &format!("; wall_sequence = {sequence}"),
    ] {
        assert!(
            native_text.lines().any(|line| line == setting),
            "{setting}: {dir:?}"
        );
    }

    let output = dir.join("ares.gcode");
    let cli = application::CliCommand::new(env!("CARGO_BIN_EXE_ares"))
        .args(["slice", "--plate", "1", "-o"])
        .arg(&output)
        .arg("--project-preset-catalog")
        .arg(catalog)
        .arg(&project)
        .output()
        .unwrap();
    fs::write(dir.join("ares.stderr"), &cli.stderr).unwrap();
    assert!(
        cli.status.success(),
        "Ares returned {}: {dir:?}",
        cli.status
    );
    golden::compare_ordered_bytes_generator_only(&native, &fs::read(output).unwrap())
        .unwrap_or_else(|error| panic!("{sequence}: {error}; artifacts: {dir:?}"));
}

#[test]
fn x1c_arachne_inner_outer_inner_order_matches_native() {
    compare_live(
        "x1c-ioi",
        X1C_ARACHNE,
        X1C_ARACHNE_SHA256,
        &["--wall-sequence=inner-outer-inner wall"],
    );
}

#[test]
fn x1c_arachne_default_sequence_control_matches_native() {
    compare_live("x1c-control", X1C_ARACHNE, X1C_ARACHNE_SHA256, &[]);
}

#[test]
fn x1c_arachne_outer_inner_control_matches_native() {
    compare_live(
        "x1c-outer-inner",
        X1C_ARACHNE,
        X1C_ARACHNE_SHA256,
        &["--wall-sequence=outer wall/inner wall"],
    );
}

#[test]
fn mk4_classic_inner_outer_inner_matches_native() {
    compare_live(
        "mk4-classic-ioi",
        MK4_STOCK,
        MK4_STOCK_SHA256,
        &["--wall-sequence=inner-outer-inner wall"],
    );
}

#[test]
fn mk4_classic_control_matches_native() {
    compare_live("mk4-classic-control", MK4_STOCK, MK4_STOCK_SHA256, &[]);
}

fn compare_live(label: &str, project: &[u8], project_sha256: &str, options: &[&str]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    assert_eq!(crate::runner::native_api_cli::sha(project), project_sha256);
    let case = NativeCase::slice_live_with_args(
        &runner,
        project,
        &format!("arachne-ioi-hash-{label}-"),
        options,
    );
    let output_dir = case.root.join("ares-out");
    fs::create_dir(&output_dir).unwrap();
    let cli = Command::new(env!("CARGO_BIN_EXE_ares"))
        .arg("--slice")
        .arg("1")
        .arg("--outputdir")
        .arg(&output_dir)
        .args(options.iter().copied())
        .arg(case.root.join("input.3mf"))
        .output()
        .unwrap();
    fs::write(case.root.join("ares.cli.stdout"), &cli.stdout).unwrap();
    fs::write(case.root.join("ares.cli.stderr"), &cli.stderr).unwrap();
    assert!(cli.status.success(), "Ares {:?}: {cli:?}", case.root);
    golden::compare_ordered_bytes_generator_only(
        case.native.as_bytes(),
        &fs::read(output_dir.join("plate_1.gcode")).unwrap(),
    )
    .unwrap_or_else(|error| panic!("{label}: {error}; {:?}", case.root));
}
