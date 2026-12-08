use super::direct_stl_print_vectors::{compare_footer, rejects};

#[test]
fn numeric_prefix() {
    compare_travel(
        &["--initial-layer-travel-speed=35%junk,25", "--slice", "0"],
        Some("35%,25"),
    );
}

#[test]
fn trailing_junk() {
    compare_travel(
        &["--initial-layer-travel-speed=35%,25junk", "--slice", "0"],
        Some("35%,25"),
    );
}

#[test]
fn percent_after_junk() {
    compare_travel(
        &["--initial-layer-travel-speed=35suffix%,25", "--slice", "0"],
        Some("35%,25"),
    );
}

#[test]
fn failed_nonnumeric_extraction() {
    compare_travel(
        &["--initial-layer-travel-speed=35%,junk%", "--slice", "0"],
        Some("35%,0%"),
    );
}

#[test]
fn failed_exponent_extraction() {
    compare_perimeter(
        &["--small-perimeter-speed=35%,25e+%", "--slice", "0"],
        Some("35%,0%"),
    );
}

#[test]
fn absolute_prefix() {
    compare_perimeter(
        &["--small-perimeter-speed=35junk,25", "--slice", "0"],
        Some("35,25"),
    );
}

#[test]
fn prefix_and_trailing_comma_append() {
    compare_travel(
        &[
            "--initial-layer-travel-speed=35%junk,",
            "--slice",
            "0",
            "--initial-layer-travel-speed",
            "25",
        ],
        Some("35%,25"),
    );
}

#[test]
fn trailing_comma() {
    compare_travel(
        &["--initial-layer-travel-speed=35%,", "--slice", "0"],
        Some("35%"),
    );
}

#[test]
fn empty_occurrence_appends_nothing() {
    compare_travel(
        &[
            "--initial-layer-travel-speed",
            "",
            "--initial-layer-travel-speed=35%",
            "--slice",
            "0",
        ],
        Some("35%"),
    );
}

#[test]
fn middle_nil() {
    compare_travel(
        &["--initial-layer-travel-speed=35%,nil,25", "--slice", "0"],
        Some("35%,nil,25"),
    );
}

#[test]
fn tail_nil_across_occurrences() {
    compare_travel(
        &[
            "--initial-layer-travel-speed=35%",
            "--slice",
            "0",
            "--initial-layer-travel-speed",
            " nil ",
        ],
        Some("35%,nil"),
    );
}

#[test]
fn leading_perimeter_nil() {
    compare_perimeter(
        &["--small-perimeter-speed=nil,35%", "--slice", "0"],
        Some("nil,35%"),
    );
}

#[test]
fn singleton_perimeter_nil() {
    compare_perimeter(&["--small-perimeter-speed=nil", "--slice", "0"], None);
}

#[test]
fn empty_perimeter_vector_is_rejected() {
    rejects_ub(
        &["--small-perimeter-speed", ""],
        "float-or-percent vector override must contain at least one element",
    );
}

#[test]
fn empty_travel_vector_is_rejected() {
    rejects_ub(
        &["--initial-layer-travel-speed", ""],
        "float-or-percent vector override must contain at least one element",
    );
}

#[test]
fn leading_empty_element_is_rejected() {
    rejects_ub(
        &["--initial-layer-travel-speed=,35%"],
        "empty Orca float-or-percent vector element",
    );
}

#[test]
fn interior_empty_element_is_rejected() {
    rejects_ub(
        &["--small-perimeter-speed=35%, ,25"],
        "empty Orca float-or-percent vector element",
    );
}

#[test]
fn leading_travel_nil_is_rejected() {
    rejects_ub(
        &["--initial-layer-travel-speed=nil,35%"],
        "initial_layer_travel_speed: first element must not be nil",
    );
}

#[test]
fn only_travel_nil_is_rejected() {
    rejects_ub(
        &["--initial-layer-travel-speed=nil"],
        "initial_layer_travel_speed: first element must not be nil",
    );
}

fn compare_travel(actions: &[&str], value: Option<&str>) {
    compare_footer(
        actions,
        "initial_layer_travel_speed",
        value,
        "initial_layer_travel_speed;;;",
        &["G1 Z.6 F3150"],
    );
}

fn compare_perimeter(actions: &[&str], value: Option<&str>) {
    compare_footer(
        actions,
        "small_perimeter_speed",
        value,
        "small_perimeter_speed;;;",
        &[],
    );
}

fn rejects_ub(actions: &[&str], diagnostic: &str) {
    let argv = ["--slice", "0", "--datadir", "untouched"]
        .into_iter()
        .chain(actions.iter().copied())
        .chain(["missing.stl"])
        .collect::<Vec<_>>();
    rejects(&argv, Some(diagnostic));
}
