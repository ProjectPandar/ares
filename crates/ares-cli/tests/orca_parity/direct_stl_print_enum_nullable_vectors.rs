use super::direct_stl_print_vectors::{compare, compare_footer, rejects};

const NOZZLE_DIRTY: &str = ";;;nozzle_type";
const FILAMENT_Z_HOP_DIRTY: &str = ";filament_z_hop_types;filament_z_hop_types;";
const FILAMENT_LIFT_DIRTY: &str = ";filament_retract_lift_enforce;filament_retract_lift_enforce;";

#[test]
fn attached_nozzle_type_matches_native() {
    compare(
        &["--slice", "0", "--nozzle-type=brass"],
        "nozzle_type",
        "brass",
        NOZZLE_DIRTY,
        &[],
    );
}

#[test]
fn detached_nozzle_type_matches_native() {
    compare(
        &["--nozzle-type", "brass", "--slice", "0"],
        "nozzle_type",
        "brass",
        NOZZLE_DIRTY,
        &[],
    );
}

#[test]
fn attached_nozzle_type_with_nil_matches_native() {
    compare(
        &["--nozzle-type=brass,nil", "--slice", "0"],
        "nozzle_type",
        "brass,nil",
        NOZZLE_DIRTY,
        &[],
    );
}

#[test]
fn repeated_nozzle_type_appends_matches_native() {
    compare(
        &["--nozzle-type=brass", "--slice", "0", "--nozzle-type=nil"],
        "nozzle_type",
        "brass,nil",
        NOZZLE_DIRTY,
        &[],
    );
}

#[test]
fn trailing_comma_nozzle_type_matches_native() {
    compare(
        &["--nozzle-type=brass,", "--slice", "0"],
        "nozzle_type",
        "brass",
        NOZZLE_DIRTY,
        &[],
    );
}

#[test]
fn all_nil_nozzle_type_omits_footer_line_matches_native() {
    compare_footer(
        &["--nozzle-type=nil", "--slice", "0"],
        "nozzle_type",
        None,
        NOZZLE_DIRTY,
        &[],
    );
}

#[test]
fn attached_filament_z_hop_types_matches_native() {
    compare(
        &["--slice", "0", "--filament-z-hop-types=Auto Lift"],
        "filament_z_hop_types",
        "Auto Lift",
        FILAMENT_Z_HOP_DIRTY,
        &[],
    );
}

#[test]
fn all_nil_filament_z_hop_types_matches_loaded_preset() {
    compare_footer(
        &["--filament-z-hop-types=nil", "--slice", "0"],
        "filament_z_hop_types",
        None,
        ";;;",
        &[],
    );
}

#[test]
fn attached_filament_retract_lift_enforce_matches_native() {
    compare(
        &["--slice", "0", "--filament-retract-lift-enforce=Top Only"],
        "filament_retract_lift_enforce",
        "Top Only",
        FILAMENT_LIFT_DIRTY,
        &[],
    );
}

#[test]
fn nozzle_type_omission_preserves_loaded_preset() {
    compare(&["--slice", "0"], "nozzle_type", "undefine", ";;;", &[]);
}

#[test]
fn unknown_nozzle_type_is_rejected_before_input_io() {
    rejects(
        &["--slice", "0", "--nozzle-type=bogus", "missing.stl"],
        None,
    );
}
