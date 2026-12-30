use super::{compare_refusal, temp_root};

use std::ffi::OsString;

use crate::runner::{OrcaRunner, repo_root};

fn profile(relative: &str) -> String {
    repo_root()
        .join("OrcaSlicer/resources/profiles")
        .join(relative)
        .display()
        .to_string()
}

fn ecc() -> (String, String, String) {
    (
        profile("Elegoo/machine/ECC/Elegoo Centauri Carbon 0.4 nozzle.json"),
        profile("Elegoo/process/ECC/0.20mm Standard @Elegoo CC 0.4 nozzle.json"),
        profile("Elegoo/filament/ECC/Elegoo PLA @ECC.json"),
    )
}

#[test]
fn b1_ooze_prevention_refuses_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("sweep-b1-ooze-");
    let (machine, process, filament) = ecc();
    let model = repo_root().join("tests/parity/stl-exact-repeated-corners/repeat-chain.stl");
    let argv = [
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        "--load-settings".into(),
        format!("{machine};{process}").into(),
        "--load-filaments".into(),
        format!("{filament};{filament}").into(),
        "--ooze-prevention=1".into(),
        "--enable-support=1".into(),
        "--support-filament=2".into(),
        model.into_os_string(),
    ]
    .map(OsString::from);
    compare_refusal(&runner, &root, &argv, 205);
}

#[test]
fn b1_relative_extruder_tower_refuses_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("sweep-b1-relative-e-");
    let (machine, process, filament) = ecc();
    let model = repo_root().join("tests/parity/stl-exact-repeated-corners/repeat-chain.stl");
    let argv = [
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        "--load-settings".into(),
        format!("{machine};{process}").into(),
        "--load-filaments".into(),
        format!("{filament};{filament}").into(),
        "--use-relative-e-distances=0".into(),
        "--enable-support=1".into(),
        "--support-filament=2".into(),
        model.into_os_string(),
    ]
    .map(OsString::from);
    compare_refusal(&runner, &root, &argv, 205);
}

#[test]
fn b1_same_layer_height_refuses_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("sweep-b1-same-layer-");
    let input = repo_root().join("tests/parity/mixed-filament-runtime/grid-3-split.3mf");
    let argv = [
        "--slice",
        "0",
        "--outputdir",
        "out",
        "--activate-air-filtration=1",
        "--activate-air-filtration-during-print=0",
        "--enable-prime-tower=1",
        "--long-retractions-when-ec=1",
        "--retraction-distances-when-ec=10",
        input.to_str().unwrap(),
    ]
    .map(OsString::from);
    // 2.5.5 Print.cpp:2004 reports the same-layer-height refusal while slicing
    // (exit 156 rather than the earlier CLI validation 205).
    compare_refusal(&runner, &root, &argv, 156);
}

#[test]
fn b1_s311_ooze_refuses_before_no_layers_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("sweep-b1-s311-");
    let (machine, process, filament) = ecc();
    let model = repo_root().join("tests/parity/sweep-parity/magnetox_model.stl");
    let argv = [
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        "--load-settings".into(),
        format!("{machine};{process}").into(),
        "--load-filaments".into(),
        format!("{filament};{filament};{filament}").into(),
        "--arrange".into(),
        "0".into(),
        "--support-filament=2".into(),
        "--enable-support=1".into(),
        "--ooze-prevention=1".into(),
        "--preheat-steps=5".into(),
        "--scale".into(),
        "0.147".into(),
        model.into_os_string(),
    ]
    .map(OsString::from);
    compare_refusal(&runner, &root, &argv, 205);
}

#[test]
fn b1_tower_nozzle_filament_diameter_warning_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("sweep-b1-tower-diameter-");
    let input = root.join("diameter.3mf");
    let source =
        include_bytes!("../../../../../tests/parity/mixed-filament-runtime/gradient-tower.3mf");
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(source)).unwrap();
    let mut output = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut member = archive.by_index(index).unwrap();
        let mut bytes = Vec::new();
        std::io::Read::read_to_end(&mut member, &mut bytes).unwrap();
        if member.name() == "Metadata/project_settings.config" {
            let mut value: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
            value["filament_diameter"] = serde_json::json!(["1.75", "2.0", "1.75"]);
            value["sparse_infill_filament_id"] = serde_json::json!("2");
            bytes = serde_json::to_vec(&value).unwrap();
        }
        output
            .start_file(
                member.name(),
                zip::write::SimpleFileOptions::default().compression_method(member.compression()),
            )
            .unwrap();
        std::io::Write::write_all(&mut output, &bytes).unwrap();
    }
    std::fs::write(&input, output.finish().unwrap().into_inner()).unwrap();
    let argv = [
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        "--debug".into(),
        "2".into(),
        input.into_os_string(),
    ]
    .map(OsString::from);
    let native = crate::case_support::cli_no_check::run(runner.bin(), &root, "native", &argv);
    let ares = crate::case_support::cli_no_check::run(
        std::path::Path::new(env!("CARGO_BIN_EXE_ares")),
        &root,
        "ares",
        &argv,
    );
    assert_eq!(native.status.code(), Some(0), "{root:?}");
    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    assert_eq!(ares.stdout, native.stdout, "{root:?}");
    assert_eq!(ares.stderr, native.stderr, "{root:?}");
    let native_log = std::fs::read_to_string(root.join("native/cwd/00000.log")).unwrap();
    let ares_log = std::fs::read_to_string(root.join("ares/cwd/00000.log")).unwrap();
    let warning = "Different nozzle diameters and different filament diameters may not work well when the prime tower is enabled.";
    assert!(native_log.contains(warning), "{root:?}");
    assert!(
        ares_log.contains(warning),
        "Ares warning missing at {root:?}"
    );
    assert_eq!(
        crate::native_wall_clock::result_comparison_bytes(
            &std::fs::read(root.join("ares/cwd/out/result.json")).unwrap()
        ),
        crate::native_wall_clock::result_comparison_bytes(
            &std::fs::read(root.join("native/cwd/out/result.json")).unwrap()
        ),
        "{root:?}"
    );
    assert_eq!(
        super::normal_gcode(&root.join("ares/cwd/out/plate_1.gcode")),
        super::normal_gcode(&root.join("native/cwd/out/plate_1.gcode")),
        "{root:?}"
    );
}
