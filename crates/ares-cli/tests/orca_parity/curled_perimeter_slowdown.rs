//! `slowdown_for_curled_perimeters` parity case: the stock matrix C1
//! divergence (`stock/Creality/Creality Sermoon V1 0.4 nozzle` +
//! `cube10.stl`). Ares under-slowed the walls on the layer above the
//! elephant-foot-compensated first layer because `CurlTracker::collect`
//! scored curvature on open emitted-path fragments instead of the closed
//! loop entity upstream hands to `estimate_malformations`
//! (`ExtrusionEntity.hpp:507-512`). The Sermoon V1 preset already sets
//! `slowdown_for_curled_perimeters=1` and `elefant_foot_compensation=0.3`,
//! so the stock case exercises the curled-perimeter slowdown.
//!
//! KNOWN RESIDUAL (owned by the perimeter-vertex-order boundary, not
//! emit): the degenerate `i == 0` CurledLine lands on Ares' natural
//! loop-start vertex, which the oracle's polygon vertex order places at
//! a different vertex — seam-adjacent outer-wall segments on later
//! layers keep ~10% extra slowdown, plus E-ulp and M73-order noise. This
//! test pins the eliminated divergence precisely: the Z0.6 layer section
//! (the layer above the compensated first layer, whose walls emitted
//! ~10-40% too fast) must equal the oracle byte-for-byte modulo `M73`
//! progress lines, whose placement the seeded oracle itself shifts
//! between runs (see `runner::rerun_reference`).
#![cfg(target_os = "linux")]

use std::{ffi::OsString, fs, path::Path};

use crate::{
    CaseInputs, OrcaRunner, VendorProfiles, artifacts,
    case_support::cli_no_check::{inventory, run},
    native_environment, runner,
};

fn layer_section<'a>(gcode: &'a str, z_marker: &str, end_marker: &str) -> Vec<&'a str> {
    let start = gcode
        .find(z_marker)
        .unwrap_or_else(|| panic!("missing {z_marker}"));
    let rest = &gcode[start..];
    let end = rest
        .find(end_marker)
        .unwrap_or_else(|| panic!("missing {end_marker}"));
    rest[..end]
        .lines()
        .filter(|line| !line.starts_with("M73 "))
        .collect()
}

#[test]
fn curled_perimeter_slowdown() {
    let Some(runner) = OrcaRunner::from_env().unwrap_or_else(|error| panic!("{error}")) else {
        return;
    };
    let profiles = VendorProfiles::load(
        &runner::repo_root().join("OrcaSlicer/resources/profiles"),
        "Creality",
    )
    .unwrap();
    let selection =
        crate::select_printer(&profiles, "Creality", "Creality Sermoon V1 0.4 nozzle").unwrap();
    let machine = profiles.machine(&selection.printer).unwrap();
    let mut process = profiles.process(&selection.process).unwrap();
    process.insert(
        "slowdown_for_curled_perimeters".into(),
        serde_json::json!(["1"]),
    );
    let filaments = selection
        .filaments
        .iter()
        .map(|name| profiles.filament(name))
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    let exported = runner
        .export_case(
            &CaseInputs {
                label: "curled-perimeter/sermoon-v1",
                machine: &machine,
                process: &process,
                filaments: &filaments,
            },
            &serde_json::Map::new(),
            &runner::repo_root().join("tests/parity/cube10.stl"),
        )
        .unwrap();
    runner::application::verify_value(
        &exported.project,
        "slowdown_for_curled_perimeters",
        &serde_json::json!(["1"]),
    )
    .unwrap();
    let sliced = runner.slice_case(&exported).unwrap();
    let actual_bytes = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap()
        .block_on(crate::runner::application::slice_project(
            &sliced.project,
            ares_core::GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0),
            ares_core::SlicerContext::new(0),
        ))
        .unwrap();
    let actual = std::str::from_utf8(&actual_bytes).unwrap();
    let reference = std::str::from_utf8(&sliced.reference).unwrap();
    // The Z0.6 layer sits above the `elefant_foot_compensation=0.3` first
    // layer: every wall segment's curled-perimeter slowdown must match
    // the oracle byte-for-byte (M73 progress placement aside).
    assert_eq!(
        layer_section(actual, ";Z:0.6", ";Z:0.8"),
        layer_section(reference, ";Z:0.6", ";Z:0.8"),
    );
}

#[test]
fn felix_food_single_empty_prev_curled_rounds_base_speed() {
    compare_felix_food_overhang(
        "felix-food-single-",
        "machine/FELIX Food Single 0.50mm nozzle.json",
    );
}

#[test]
fn felix_food_double_empty_prev_curled_rounds_base_speed() {
    compare_felix_food_overhang(
        "felix-food-double-",
        "machine/FELIX Food Double 0.50mm nozzle.json",
    );
}

fn compare_felix_food_overhang(prefix: &str, machine_rel: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        native_environment::skipped("FELIX Food curled base-speed rounding requires Native");
        return;
    };
    let repo = runner::repo_root();
    let vendor = repo.join("OrcaSlicer/resources/profiles/FELIX Printers");
    let machine = vendor.join(machine_rel);
    let process = vendor.join("process/FELIX Food Coarse @ 0.50mm.json");
    let filament = vendor.join("filament/FELIXFood/Food Medium Plastic Syringe @0.50mm.json");
    let stl = repo.join("tests/parity/overhang.stl");
    let root = tempfile::Builder::new()
        .prefix(prefix)
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let argv: Vec<OsString> = vec![
        "--slice".into(),
        "1".into(),
        "--outputdir".into(),
        "out".into(),
        "--load-settings".into(),
        format!("{};{}", machine.display(), process.display()).into(),
        "--load-filaments".into(),
        filament.into_os_string(),
        stl.into_os_string(),
    ];

    let slice = |bin: &Path, engine: &str| {
        let output = run(bin, &root, engine, &argv);
        assert_eq!(output.status.code(), Some(0), "{engine} exit at {root:?}");
        let cwd = root.join(engine).join("cwd");
        assert_eq!(
            inventory(&cwd.join("out")),
            ["plate_1.gcode", "result.json"]
        );
        fs::read_to_string(cwd.join("out/plate_1.gcode"))
            .unwrap()
            .split_inclusive('\n')
            .filter(|line| !line.starts_with("; generated by "))
            .collect::<String>()
    };
    let native = slice(runner.bin(), "native");
    let ares = slice(Path::new(env!("CARGO_BIN_EXE_ares")), "ares");
    assert!(
        native.contains("\nG1 F2400\nG1 F2420.168\n"),
        "Native reference must exercise the empty-prev_curled rounded F2400 step at {root:?}"
    );
    assert_eq!(
        ares, native,
        "FELIX Food full G-code diverged from Native at {root:?}"
    );
}
