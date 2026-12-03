use ares_core::GenerationMetadata;

use crate::{OrcaRunner, runner::native_api_cli::NativeCase};

#[test]
fn by_object_tower_lists_physical_filaments_in_slot_order() {
    compare(
        "ordinary-by-object-tower",
        include_bytes!(
            "../../../../tests/parity/by-object-filament-header/ordinary-by-object-tower.3mf"
        ),
        "1,2",
        true,
    );
}

#[test]
fn by_object_tower_lists_mixed_part_components_in_slot_order() {
    compare(
        "mixed-parts-by-object-tower",
        include_bytes!(
            "../../../../tests/parity/by-object-filament-header/mixed-parts-by-object-tower.3mf"
        ),
        "1,2",
        true,
    );
}

#[test]
fn by_layer_tower_lists_filaments_in_priming_order() {
    compare(
        "ordinary-by-layer-tower",
        include_bytes!(
            "../../../../tests/parity/by-object-filament-header/ordinary-by-layer-tower.3mf"
        ),
        "2,1",
        true,
    );
}

#[test]
fn by_object_without_tower_lists_filaments_in_slot_order() {
    compare(
        "ordinary-by-object-no-tower",
        include_bytes!(
            "../../../../tests/parity/by-object-filament-header/ordinary-by-object-no-tower.3mf"
        ),
        "1,2",
        false,
    );
}

fn compare(label: &str, project: &[u8], filaments: &str, tower: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let case = NativeCase::slice(&runner, project, &format!("filament-header-{label}-"));
    let (header, body) = case.native.split_once("; HEADER_BLOCK_END\n").unwrap();
    assert_eq!(
        header
            .lines()
            .find_map(|line| line.strip_prefix("; filament: ")),
        Some(filaments)
    );
    assert_eq!(body.contains("; WIPE_TOWER_START\n"), tower);
    for tool in ["T0", "T1"] {
        assert!(body.lines().any(|line| line == tool));
    }
    case.compare(GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0));
}
