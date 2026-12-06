use std::{ffi::OsString, fs, os::unix::fs::symlink, path::Path};

use serde_json::Value;

use super::run;
use crate::{artifacts, golden, runner::OrcaRunner};

const VENDOR: &str = "Meltingplot";
const PROCESS: &str = "0.48mm Optimal 1.0 nozzle @Meltingplot CHX 350.json";

#[test]
fn stock_large_nozzle_cube_matches_native_rectilinear_gcode() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("stock-rectilinear-cube-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let source = crate::runner::repo_root().join("OrcaSlicer/resources/profiles");
    let profiles = root.join("profiles");
    stage_profiles(&source, &profiles);
    let vendor = profiles.join(VENDOR);
    let machine = vendor.join("machine/Meltingplot CHX 350 1.0 nozzle.json");
    let process = vendor.join("process").join(PROCESS);
    let filament = vendor.join("filament/Meltingplot PLA @1.0 nozzle.json");
    let settings = format!("{};{}", machine.display(), process.display());
    let cube = root.join("cube20.stl");
    fs::write(
        &cube,
        include_bytes!("../../../../../tests/parity/stock-rectilinear/cube20.stl"),
    )
    .unwrap();
    let argv = [
        "--slice".into(),
        "1".into(),
        "--outputdir".into(),
        "out".into(),
        "--load-settings".into(),
        OsString::from(settings),
        "--load-filaments".into(),
        filament.into_os_string(),
        cube.into_os_string(),
    ];
    let native = slice(runner.bin(), &root, "native", &argv);
    let ares = slice(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    golden::compare_ordered_bytes_generator_only(&native, &ares)
        .unwrap_or_else(|difference| panic!("{root:?}: {difference}"));
}

fn slice(bin: &Path, root: &Path, side: &str, argv: &[OsString]) -> Vec<u8> {
    let output = run(bin, root, side, argv);
    let dir = root.join(side).join("cwd/out");
    assert_eq!(output.status.code(), Some(0), "{side}: {dir:?}");
    let report: Value =
        serde_json::from_slice(&fs::read(dir.join("result.json")).unwrap()).unwrap();
    assert_eq!(report["return_code"], 0, "{side}: {dir:?}");
    fs::read(dir.join("plate_1.gcode")).unwrap()
}

fn stage_profiles(source: &Path, target: &Path) {
    let source_vendor = source.join(VENDOR);
    let target_vendor = target.join(VENDOR);
    let source_process = source_vendor.join("process");
    let target_process = target_vendor.join("process");
    fs::create_dir_all(&target_process).unwrap();
    link_profiles_except(source, target, VENDOR);
    link_profiles_except(&source_vendor, &target_vendor, "process");
    link_profiles_except(&source_process, &target_process, PROCESS);
    let bytes = fs::read(source_process.join(PROCESS)).unwrap();
    let mut process: Value = serde_json::from_slice(&bytes).unwrap();
    // Keep the stock-cube input tower-free while retaining preset inheritance.
    process["enable_prime_tower"] = Value::from("0");
    fs::write(
        target_process.join(PROCESS),
        serde_json::to_vec_pretty(&process).unwrap(),
    )
    .unwrap();
}

fn link_profiles_except(source: &Path, target: &Path, except: &str) {
    for entry in fs::read_dir(source).unwrap() {
        let entry = entry.unwrap();
        let name = entry.file_name();
        if name != except {
            symlink(entry.path(), target.join(name)).unwrap();
        }
    }
}
