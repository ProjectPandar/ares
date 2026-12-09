use super::direct_stl_print_vectors::{compare, rejects};

#[test]
fn omission_preserves_loaded_presets() {
    compare(
        &["--slice", "0"],
        "filament_density",
        "1.24,1.24",
        ";;;",
        &[],
    );
}

#[test]
fn terminator_preserves_positional_input() {
    compare(
        &["--slice", "0", "--"],
        "filament_density",
        "1.24,1.24",
        ";;;",
        &[],
    );
}

#[test]
fn single_float_vector_argument_matches_native() {
    compare_density(&["--filament-density", "1.37", "--slice", "0"], "1.37");
}

#[test]
fn joined_float_vector_replaces_loaded_values() {
    compare_density(
        &["--filament-density", "1.31,1.37", "--slice", "0"],
        "1.31,1.37",
    );
}

#[test]
fn float_vector_appends_across_slice_action() {
    compare_density(
        &[
            "--filament-density",
            "1.31",
            "--slice",
            "0",
            "--filament-density",
            "1.37",
        ],
        "1.31,1.37",
    );
}

#[test]
fn reverse_joined_float_vector_keeps_order() {
    compare_density(
        &["--filament-density", "1.37,1.31", "--slice", "0"],
        "1.37,1.31",
    );
}

#[test]
fn reverse_float_vector_append_accepts_attached_operand() {
    compare_density(
        &[
            "--slice",
            "0",
            "--filament-density",
            "1.37",
            "--filament-density=1.31",
        ],
        "1.37,1.31",
    );
}

#[test]
fn cost_float_vector_uses_the_same_intake() {
    compare(
        &["--filament-cost=31.25", "--slice", "0"],
        "filament_cost",
        "31.25",
        ";filament_cost;filament_cost;",
        &[],
    );
}

#[test]
fn deferred_string_vector_is_rejected_before_input_io() {
    rejects(
        &[
            "--slice",
            "0",
            "--filament-start-gcode",
            "marker",
            "missing.stl",
        ],
        None,
    );
}

#[test]
fn malformed_float_vector_is_rejected_before_input_io() {
    rejects(
        &[
            "--slice",
            "0",
            "--filament-density",
            "1.37,bad",
            "missing.stl",
        ],
        None,
    );
}

#[test]
fn missing_float_vector_operand_creates_no_artifact() {
    rejects(&["--slice", "0", "missing.stl", "--filament-density"], None);
}

#[test]
fn export_route_does_not_silently_discard_print_override() {
    rejects(
        &["--export-stl", "--filament-density=1.37", "missing.stl"],
        None,
    );
}

fn compare_density(actions: &[&str], value: &str) {
    compare(
        actions,
        "filament_density",
        value,
        ";filament_density;filament_density;",
        &[],
    );
}
