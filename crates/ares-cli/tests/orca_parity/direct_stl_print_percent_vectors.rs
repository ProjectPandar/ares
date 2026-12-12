use super::direct_stl_print_vectors::{compare, compare_footer, rejects};

const FORWARD_MOVE: &[&str] = &["G1 X-1.191 Y-2.193"];
const REVERSE_MOVE: &[&str] = &["G1 X-1.174 Y-2.198"];

#[test]
fn single_percent_vector_keeps_the_suffix() {
    compare_shrink(&["--filament-shrink=99.5%", "--slice", "0"], "99.5%", &[]);
}

#[test]
fn joined_percent_vector_accepts_bare_and_suffixed_elements() {
    compare_shrink(
        &["--filament-shrink", " 99.5% , 101 ", "--slice", "0"],
        "99.5%,101%",
        FORWARD_MOVE,
    );
}

#[test]
fn percent_vector_appends_across_slice() {
    compare_shrink(
        &[
            "--filament-shrink=99.5",
            "--slice",
            "0",
            "--filament-shrink",
            "101%",
        ],
        "99.5%,101%",
        FORWARD_MOVE,
    );
}

#[test]
fn reversed_joined_percent_vector_changes_slot_two_geometry() {
    compare_shrink(
        &["--filament-shrink=101%,99.5", "--slice", "0"],
        "101%,99.5%",
        REVERSE_MOVE,
    );
}

#[test]
fn reversed_percent_vector_append_keeps_order() {
    compare_shrink(
        &[
            "--filament-shrink",
            "101",
            "--slice",
            "0",
            "--filament-shrink=99.5%",
        ],
        "101%,99.5%",
        REVERSE_MOVE,
    );
}

#[test]
fn equal_percent_vector_does_not_dirty_loaded_presets() {
    compare_shrink(
        &["--filament-shrink=+100,100%", "--slice", "0"],
        "100%,100%",
        &[],
    );
}

#[test]
fn wipe_percent_vector_uses_the_same_intake() {
    compare(
        &["--retract-before-wipe=35%", "--slice", "0"],
        "retract_before_wipe",
        "35%",
        ";;;retract_before_wipe",
        &["G1 F1578"],
    );
}

#[test]
fn omitted_percent_vector_keeps_the_preset() {
    compare_shrink(&["--slice", "0"], "100%,100%", &[]);
}

#[test]
fn repeated_boolean_vector_keeps_its_attached_value_grammar() {
    compare(
        &[
            "--enable-pressure-advance=off",
            "--slice",
            "0",
            "--enable-pressure-advance",
        ],
        "enable_pressure_advance",
        "0,1",
        ";enable_pressure_advance;enable_pressure_advance;",
        &["M900 K0.04; Override pressure advance value"],
    );
}

#[test]
fn malformed_percent_vector_prefix_is_rejected() {
    rejects_percent("--filament-shrink=100%,99.5%junk", None);
}

#[test]
fn non_nullable_percent_vector_rejects_nil() {
    rejects_percent("--filament-shrink=100%,nil", None);
}

#[test]
fn percent_vector_requires_an_operand() {
    rejects(
        &[
            "--slice",
            "0",
            "--datadir",
            "untouched",
            "missing.stl",
            "--filament-shrink",
        ],
        None,
    );
}

#[test]
fn signed_percent_vector_reaches_the_shared_range_gate() {
    super::direct_stl_print_vectors::rejects_at_setup(
        &["--filament-shrink=100%,-1%"],
        &["filament_shrink: 100%,-1% not in range [50, 150]"],
    );
}

fn compare_shrink(actions: &[&str], value: &str, motion: &[&str]) {
    let dirty = if value == "100%,100%" {
        ";;;"
    } else {
        ";filament_shrink;filament_shrink;"
    };
    compare(actions, "filament_shrink", value, dirty, motion);
}

fn rejects_percent(flag: &str, diagnostic: Option<&str>) {
    rejects(
        &[
            "--slice",
            "0",
            "--datadir",
            "untouched",
            flag,
            "missing.stl",
        ],
        diagnostic,
    );
}

#[test]
fn trailing_comma_percent_vector_matches_native() {
    compare_shrink(&["--filament-shrink=99.5%,", "--slice", "0"], "99.5%", &[]);
}

#[test]
fn nullable_percent_ironing_flow_matches_native() {
    compare(
        &["--filament-ironing-flow=85%", "--slice", "0"],
        "filament_ironing_flow",
        "85%",
        ";filament_ironing_flow;filament_ironing_flow;",
        &[],
    );
}

#[test]
fn nil_ironing_flow_omits_footer_line_like_native() {
    compare_footer(
        &["--filament-ironing-flow=nil", "--slice", "0"],
        "filament_ironing_flow",
        None,
        ";filament_ironing_flow;filament_ironing_flow;",
        &[],
    );
}
