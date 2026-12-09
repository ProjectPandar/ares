use ares_core::GenerationMetadata;

use crate::{OrcaRunner, runner::native_api_cli::NativeCase};

fn check(project: &[u8], name: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let case = NativeCase::slice_live(&runner, project, name);
    assert!(case.native.contains("; CP_TOOLCHANGE_WIPE CT0 FL1\n"));
    case.compare(GenerationMetadata::default());
}

#[test]
fn zero_area_keeps_the_flat_ironing_entry_travels() {
    check(
        include_bytes!("../../../../tests/parity/type1-zero-area-flat-ironing/zero-flat-on.3mf"),
        "type1-zero-area-flat-on-",
    );
}

#[test]
fn zero_area_applies_only_to_the_selected_filament() {
    check(
        include_bytes!(
            "../../../../tests/parity/type1-zero-area-flat-ironing/one-slot-zero-flat-on.3mf"
        ),
        "type1-one-slot-zero-area-flat-on-",
    );
}

#[test]
fn positive_area_keeps_the_flat_ironing_spiral() {
    check(
        include_bytes!("../../../../tests/parity/type1-zero-area-flat-ironing/stock-flat-on.3mf"),
        "type1-stock-area-flat-on-",
    );
}

#[test]
fn flat_ironing_off_keeps_the_line_ironing_travel() {
    check(
        include_bytes!("../../../../tests/parity/bbl-type1-tower/enabled.3mf"),
        "type1-stock-area-flat-off-",
    );
}

#[test]
fn zero_area_does_not_change_line_ironing_travel() {
    check(
        include_bytes!("../../../../tests/parity/type1-zero-area-flat-ironing/zero-flat-off.3mf"),
        "type1-zero-area-flat-off-",
    );
}

#[test]
fn without_a_gap_wall_positive_area_does_not_trigger_entry_ironing() {
    check(
        include_bytes!(
            "../../../../tests/parity/type1-zero-area-flat-ironing/stock-flat-on-gap-off.3mf"
        ),
        "type1-stock-area-gap-off-",
    );
}

#[test]
fn without_a_gap_wall_zero_area_does_not_trigger_entry_ironing() {
    check(
        include_bytes!(
            "../../../../tests/parity/type1-zero-area-flat-ironing/zero-flat-on-gap-off.3mf"
        ),
        "type1-zero-area-gap-off-",
    );
}
