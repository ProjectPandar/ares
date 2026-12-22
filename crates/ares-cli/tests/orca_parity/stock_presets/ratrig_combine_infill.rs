use super::{OrcaRunner, VendorProfiles, export};
use crate::runner::{application, repo_root};
use serde_json::json;

#[test]
fn stock_ratrig_vcore4_idex_300_overhang_combines_fill_without_an_empty_slot_panic() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let repo = repo_root();
    let profiles =
        VendorProfiles::load(&repo.join("OrcaSlicer/resources/profiles"), "Ratrig").unwrap();
    let selection =
        crate::select_printer(&profiles, "Ratrig", "RatRig V-Core 4 IDEX 300 0.4 nozzle").unwrap();
    assert_eq!(
        selection.process,
        "0.20mm Quality @RatRig V-Core 4 IDEX 0.4"
    );
    let exported = export(
        &runner,
        &profiles,
        &selection,
        &repo.join("tests/parity/overhang.stl"),
    )
    .unwrap();
    application::verify_value(&exported.project, "infill_combination", &json!("1")).unwrap();
    application::verify_value(&exported.project, "sparse_infill_density", &json!("25%")).unwrap();
    let outcome = crate::compare_exported(&runner, &exported);
    assert_eq!(outcome.status, "PASS", "{}", outcome.detail);
}
