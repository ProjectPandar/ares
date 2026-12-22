use ares_core::SliceError;
use serde_json::json;

use super::super::input::settings_variant;
use super::inventory_failure::compare_slicing_failure;

const RIGHT_EMPTY_SOURCE: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/parity/h2c-auto-flush-hybrid/right-0-3.3mf"
));
const GROUPING_ERROR: &str = "Grouping error: PLA cannot be placed in the left nozzle";

#[test]
fn hybrid_empty_right_head_with_unusable_nozzle_fails_like_native() {
    let project = settings_variant(
        RIGHT_EMPTY_SOURCE,
        json!({
            "extruder_nozzle_stats": ["Standard#1", "Standard#0"],
            "filament_printable": ["2"],
        })
        .as_object()
        .unwrap(),
    );
    let error = compare_slicing_failure(&project, "h2c-hybrid-unusable-nozzle-", GROUPING_ERROR);
    assert!(
        matches!(
            error,
            SliceError::FilamentHeadGrouping {
                filament_id: 0,
                extruder: 0,
                ..
            }
        ),
        "{error:?}"
    );
}
