//! `GCode.cpp:3614-3645,3833-3835,3856-3878`: by-object used tool mask and IMEX secondaries.

use super::filament_printer_option_fixture::compare_edited;

const SEQ_SMALL: &[u8] =
    include_bytes!("../../../../tests/parity/sequential-fan-mover/small-seq-default-off.3mf");
const SEQ_TWO_BOXES: &[u8] =
    include_bytes!("../../../../tests/parity/sequential-incoming-tool-prime/two-boxes.3mf");

#[test]
fn by_object_imex_used_mask_matches_native() {
    for (label, project) in [("small", SEQ_SMALL), ("two-boxes", SEQ_TWO_BOXES)] {
        for imex in ["0", "1"] {
            compare_edited(
                &format!("used-mask-imex-{label}-{imex}-"),
                project,
                &[("is_imex", serde_json::Value::String(imex.to_owned()))],
            );
        }
    }
}
