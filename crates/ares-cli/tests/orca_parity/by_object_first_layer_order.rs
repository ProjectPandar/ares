use ares_core::GenerationMetadata;

use crate::{OrcaRunner, runner::native_api_cli::NativeCase};

#[test]
fn first_object_uses_its_own_first_layer_areas_not_pooled_areas() {
    compare(
        "pool-flip",
        include_bytes!("../../../../tests/parity/by-object-first-layer-order/pool-flip.3mf"),
    );
}

#[test]
fn first_object_ignores_small_later_object_in_the_other_filament() {
    compare(
        "pool-flip-reverse",
        include_bytes!(
            "../../../../tests/parity/by-object-first-layer-order/pool-flip-reverse.3mf"
        ),
    );
}

#[test]
fn small_third_object_does_not_reorder_first_object_first_layer() {
    compare(
        "three-object-pool",
        include_bytes!(
            "../../../../tests/parity/by-object-first-layer-order/three-object-pool.3mf"
        ),
    );
}

#[test]
fn by_layer_first_layer_order_still_pools_all_objects() {
    compare(
        "pool-flip-by-layer",
        include_bytes!(
            "../../../../tests/parity/by-object-first-layer-order/pool-flip-by-layer.3mf"
        ),
    );
}

fn compare(label: &str, project: &[u8]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let case = NativeCase::slice(&runner, project, &format!("first-layer-order-{label}-"));
    case.compare(GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0));
}
