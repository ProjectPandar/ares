//! Filament change ticks set on the browser's layer slider against Native on the project the
//! browser saved (`Plater.cpp:8195-8215`). Native slices the saved bytes with `--slice 0`, and
//! re-saves them with `--export-3mf`, whose `Metadata/custom_gcode_per_layer.xml`
//! (`bbs_3mf.cpp:9079-9132`) must equal the browser's byte for byte. The capture and the saved
//! project come from web/e2e/layerTicks.spec.ts, which also compares Native's G-code against the
//! capture: the browser opts into thumbnail images the headless reference has none of, and taking
//! them out needs the browser page that validates them (ARD-0113), so this run leaves its
//! reference in the file `ARES_NATIVE_GCODE_OUT` names and the spec compares the bytes.

use super::web_plate_filament_grouping::{project_config, without_cli_groups};
use crate::{
    OrcaRunner,
    runner::{native_api_cli::NativeCase, stages},
};
use std::{fs, io::Read, path::Path};

const TICKS: &str = "Metadata/custom_gcode_per_layer.xml";
/// The file this run writes Native's G-code to, for the spec's byte comparison.
const REFERENCE: &str = "ARES_NATIVE_GCODE_OUT";
/// Optional file for the Ares core result of the same saved project.
const CORE: &str = "ARES_CORE_GCODE_OUT";

fn entry(project: &[u8], name: &str) -> Option<Vec<u8>> {
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(project)).unwrap();
    let mut file = archive.by_name(name).ok()?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes).unwrap();
    Some(bytes)
}

/// Native's `--export-3mf` of the saved project, in `root`.
fn native_resave(runner: &OrcaRunner, root: &Path) -> Vec<u8> {
    let output = root.join("native.resaved.3mf");
    stages::run(
        runner.bin(),
        [
            "--debug".to_owned(),
            "0".to_owned(),
            "--export-3mf".to_owned(),
            output.to_str().unwrap().to_owned(),
            root.join("input.3mf").to_str().unwrap().to_owned(),
        ],
        stages::Stage::Export,
        root,
    )
    .unwrap_or_else(|error| panic!("Native --export-3mf: {error}; artifacts {root:?}"));
    fs::read(output).unwrap()
}

#[test]
fn browser_layer_ticks_match_native_on_the_saved_project() {
    let (Some(capture), Some(saved)) = (
        std::env::var_os("ARES_BROWSER_GCODE"),
        std::env::var_os("ARES_BROWSER_PROJECT"),
    ) else {
        crate::native_environment::skipped(
            "browser capture absent; run via web/e2e/layerTicks.spec.ts",
        );
        return;
    };
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let out = std::env::var_os(REFERENCE)
        .unwrap_or_else(|| panic!("{REFERENCE} names the file the spec compares the capture with"));
    let project = fs::read(saved).unwrap();
    let case = NativeCase::slice(&runner, &project, "web-layer-ticks-");
    let reference = without_cli_groups(&case.native, &project_config(&project));
    fs::write(case.root.join("native.plater.gcode"), &reference).unwrap();
    fs::write(out, &reference).unwrap();
    let (core, _) = case.compare(ares_core::GenerationMetadata::default());
    let core = without_cli_groups(
        std::str::from_utf8(&core).unwrap(),
        &project_config(&project),
    );
    fs::write(case.root.join("core.plater.gcode"), &core).unwrap();
    if let Some(out) = std::env::var_os(CORE) {
        fs::write(out, &core).unwrap();
    }
    fs::write(case.root.join("browser.gcode"), fs::read(capture).unwrap()).unwrap();
    let ticks = entry(&project, TICKS).expect("the saved project holds the plate's ticks");
    let resaved = entry(&native_resave(&runner, &case.root), TICKS)
        .expect("Native re-saves the plate's ticks");
    fs::write(case.root.join("browser.ticks.xml"), &ticks).unwrap();
    fs::write(case.root.join("native.ticks.xml"), &resaved).unwrap();
    assert!(
        resaved == ticks,
        "{TICKS} differs from Native's re-save; artifacts {:?}",
        case.root
    );
}
