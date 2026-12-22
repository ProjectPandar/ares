use super::{OrcaRunner, VendorProfiles, export};
use crate::runner::repo_root;
use serde_json::json;

fn compare(vendor: &str, printer: &str, process: &str, filament: &str, slow_down_layers: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let repo = repo_root();
    let profiles =
        VendorProfiles::load(&repo.join("OrcaSlicer/resources/profiles"), vendor).unwrap();
    let selection = crate::select_printer(&profiles, vendor, printer).unwrap();
    assert_eq!(selection.process, process);
    assert_eq!(selection.filaments, [filament]);
    let exported = export(
        &runner,
        &profiles,
        &selection,
        &repo.join("tests/parity/overhang.stl"),
    )
    .unwrap_or_else(|error| panic!("{printer}: {error}"));
    for (key, value) in [
        ("slow_down_layers", json!(slow_down_layers)),
        ("enable_support", json!("1")),
    ] {
        crate::runner::application::verify_value(&exported.project, key, &value).unwrap();
    }
    let outcome = crate::compare_exported(&runner, &exported);
    assert_eq!(
        outcome.status, "PASS",
        "{printer}: {} ({:?})",
        outcome.detail, outcome.artifacts
    );
}

#[test]
fn stock_support_layer_state_guider_2s_overhang_matches_native() {
    compare(
        "Flashforge",
        "Flashforge Guider 2s 0.4 nozzle",
        "0.20mm Standard @Flashforge Guider 2s 0.4 nozzle",
        "Generic PLA @Flashforge G3U",
        "2",
    );
}

#[test]
fn stock_support_layer_state_meltingplot_chx_350_06_overhang_matches_native() {
    compare(
        "Meltingplot",
        "Meltingplot CHX 350 0.6 nozzle",
        "0.30mm Standard 0.6 nozzle @Meltingplot CHX 350",
        "Meltingplot PLA @0.6 nozzle",
        "3",
    );
}

#[test]
fn stock_support_layer_state_meltingplot_chx_350_08_overhang_matches_native() {
    compare(
        "Meltingplot",
        "Meltingplot CHX 350 0.8 nozzle",
        "0.38mm Standard 0.8 nozzle @Meltingplot CHX 350",
        "Meltingplot PLA @0.8 nozzle",
        "3",
    );
}
