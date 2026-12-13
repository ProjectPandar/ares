use super::{MODEL, NativeCase, OrcaRunner, PRISM, Witness, fixture};
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;

// IdeaFormer IR3 V2 0.4 machine and 0.20 mm Standard process settings
// that differ from the standard belt fixture, with its two filament slots.
const STOCK_SETTINGS: &str =
    include_str!("../../../../../../tests/parity/belt-placement/ir3-v2-active-purge-settings.json");

#[test]
fn active_prism_purges_for_two_ordinary_belt_placements() {
    compare("belt-prism-two-placements-", None);
}

#[test]
fn stock_ir3_v2_active_prism_purges_for_two_ordinary_belt_placements() {
    compare("belt-prism-stock-two-placements-", Some(STOCK_SETTINGS));
}

#[test]
fn lone_marked_belt_prism_purges_for_role_tool_changes() {
    let input = super::super::multi_filament::project(
        2,
        1,
        true,
        &[],
        &[
            ("enable_belt_purge_tower", json!("1")),
            ("enable_prime_tower", json!("0")),
            ("brim_type", json!("no_brim")),
            ("internal_solid_filament_id", json!("2")),
        ],
    );
    super::super::compare_project_with_native(
        "belt-prism-lone-role-toolchanges",
        input,
        |native| {
            assert!(
                native.lines().any(|line| line == ";TYPE:Outer wall"),
                "expected prism walls in the reference output"
            );
        },
    );
}

#[test]
fn lone_marked_belt_prism_prints_automatic_support() {
    compare_stock_prism(
        "belt-prism-lone-support",
        include_bytes!(
            "../../../../../../tests/parity/belt-placement/ir3-v2-lone-purge-prism-support.3mf"
        ),
    );
}

#[test]
fn lone_marked_belt_prism_purges_for_second_filament() {
    compare_stock_prism(
        "belt-prism-lone-second-filament",
        include_bytes!(
            "../../../../../../tests/parity/belt-placement/ir3-v2-lone-purge-prism-second-filament.3mf"
        ),
    );
}

fn compare_stock_prism(name: &str, fixture: &[u8]) {
    super::super::compare_project_with_native(name, fixture.to_vec(), |native| {
        assert!(
            native.lines().any(|line| line.starts_with(";TYPE:Support")),
            "expected support extrusion in the reference output for {name}"
        );
    });
}

fn compare(label: &str, stock_settings: Option<&str>) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped(
            "active belt purge placements require Native OrcaSlicer",
        );
        return;
    };
    let paired = fixture::project(["6", "10"], true, "2");
    let mut input = fixture::with_ordinary_copy(&paired);
    if let Some(stock_settings) = stock_settings {
        let overlay: Map<String, Value> = serde_json::from_str(stock_settings).unwrap();
        input = super::super::rewrite_project(&input, |member, bytes| {
            if member != "Metadata/project_settings.config" {
                return bytes;
            }
            let mut config: Map<String, Value> = serde_json::from_slice(&bytes).unwrap();
            config.extend(overlay.clone());
            serde_json::to_vec(&config).unwrap()
        });
    }
    let native = NativeCase::slice_live(&runner, &input, label);
    let output = Witness::parse(&native.native);
    let ordinary_placements = native
        .native
        .lines()
        .filter_map(|line| line.strip_prefix("; printing object "))
        .filter_map(|line| line.split_once(" id:"))
        .filter_map(|(name, placement)| (name == MODEL).then_some(placement))
        .collect::<BTreeSet<_>>();
    assert_eq!(ordinary_placements.len(), 2);
    assert!(output.for_object(PRISM).next().is_some());
    assert!(output.has_completion);
    assert!(output.swaps.iter().any(|(_, swap)| *swap == "0 -> 1"));
    assert!(output.swaps.iter().any(|(_, swap)| *swap == "1 -> 0"));
    assert!(!native.native.contains(";TYPE:Prime tower\n"));
    assert!(!native.native.contains("; WIPE_TOWER_START\n"));
    native.compare(ares_core::GenerationMetadata::default());
}
