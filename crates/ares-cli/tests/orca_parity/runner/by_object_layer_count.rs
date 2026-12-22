//! By-object sequential layer counts dedupe object/support Zs per object
//! (`GCode.cpp:3499-3531`; `docs/architecture/gcode-by-object-layer-count-dedupe.md`).

use serde_json::Value;

use crate::presets::VendorProfiles;
use crate::runner::{OrcaRunner, repo_root};
use crate::{self as parity, CaseInputs, smoke_overrides};

#[test]
fn by_object_support_layer_count_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let profiles = VendorProfiles::load(
        &repo_root().join("OrcaSlicer/resources/profiles"),
        "Creality",
    )
    .unwrap();
    let selection =
        parity::select_printer(&profiles, "Creality", "Creality Ender-3 0.4 nozzle").unwrap();
    let machine = profiles.machine(&selection.printer).unwrap();
    let mut process = profiles.process(&selection.process).unwrap();
    parity::normalize_process_defaults(&machine, &mut process);
    let settings = [
        ("print_sequence", "by object"),
        ("disable_m73", "1"),
        ("enable_support", "1"),
        ("support_type", "normal(auto)"),
        ("support_style", "grid"),
        ("support_angle", "0"),
        ("independent_support_layer_height", "1"),
        ("support_top_z_distance", "0.15"),
        ("support_bottom_z_distance", "0.2"),
        ("support_interface_top_layers", "3"),
        ("support_interface_bottom_layers", "-1"),
    ];
    for (key, value) in settings {
        process.insert(key.into(), Value::String(value.into()));
    }
    let filaments = vec![profiles.filament(&selection.filaments[0]).unwrap()];
    let model = repo_root().join("tests/parity/overhang.stl");
    let exported = runner
        .export_case_multi(
            &CaseInputs {
                label: "by-object-support-layer-count",
                machine: &machine,
                process: &process,
                filaments: &filaments,
            },
            &smoke_overrides(),
            &[&model, &model],
            &[],
        )
        .unwrap();
    let sliced = runner.slice_case(&exported).unwrap();
    let native = std::str::from_utf8(&sliced.reference).unwrap();
    assert!(
        crate::option_coverage::normal_support_output::has_support_extrusion(native),
        "fixture must generate support layers"
    );
    let native_layers: u32 = native
        .lines()
        .find_map(|line| {
            line.strip_prefix("; total layer number: ")
                .and_then(|count| count.parse().ok())
        })
        .unwrap();
    let native_z_layers = native
        .lines()
        .filter(|line| line.starts_with(";Z:"))
        .count();
    assert!(
        native_layers as usize == native_z_layers,
        "native sequential layer count {native_layers} disagrees with {native_z_layers} Z changes"
    );
    let outcome = parity::compare_case(&sliced);
    assert_eq!(outcome.status, "PASS", "{}", outcome.detail);
}
