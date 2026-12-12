use super::direct_stl_print_vectors::{compare, rejects};

const PRESSURE_ADVANCE: &str = "M900 K0.04; Override pressure advance value";

#[test]
fn bare_boolean_vector_preserves_following_model() {
    compare_pressure(&["--slice", "0", "--enable-pressure-advance"], "1");
}

#[test]
fn attached_boolean_value_matches_bare_true() {
    compare_pressure(&["--slice", "0", "--enable-pressure-advance=On"], "1");
}

#[test]
fn empty_attached_boolean_value_matches_bare_true() {
    compare_pressure(&["--slice", "0", "--enable-pressure-advance="], "1");
}

#[test]
fn joined_boolean_vector_trims_and_folds_each_element() {
    compare_pressure(
        &[
            "--enable-pressure-advance= DiSaBlEd , EnAbLeD ",
            "--slice",
            "0",
        ],
        "0,1",
    );
}

#[test]
fn boolean_vector_appends_a_bare_occurrence_across_slice() {
    compare_pressure(
        &[
            "--enable-pressure-advance=off",
            "--slice",
            "0",
            "--enable-pressure-advance",
        ],
        "0,1",
    );
}

#[test]
fn reverse_joined_boolean_vector_disables_the_active_slot() {
    compare_pressure(&["--enable-pressure-advance=YES,no", "--slice", "0"], "1,0");
}

#[test]
fn reverse_boolean_vector_append_keeps_occurrence_order() {
    compare_pressure(
        &[
            "--enable-pressure-advance",
            "--slice",
            "0",
            "--enable-pressure-advance=NO",
        ],
        "1,0",
    );
}

#[test]
fn equal_boolean_vector_does_not_dirty_the_preset() {
    compare_pressure(
        &["--enable-pressure-advance=off,false", "--slice", "0"],
        "0,0",
    );
}

#[test]
fn cooling_boolean_vector_uses_the_same_intake() {
    compare(
        &["--slow-down-for-layer-cooling=0", "--slice", "0"],
        "slow_down_for_layer_cooling",
        "0",
        ";slow_down_for_layer_cooling;slow_down_for_layer_cooling;",
        &["M73 P0 R4"],
    );
}

#[test]
fn misspelled_boolean_value_is_rejected_before_input_io() {
    rejects_boolean("--enable-pressure-advance=treu");
}

#[test]
fn nil_boolean_value_is_rejected_before_input_io() {
    rejects_boolean("--enable-pressure-advance=nil");
}

#[test]
fn boolean_vector_does_not_create_an_implicit_no_alias() {
    rejects_boolean("--no-enable-pressure-advance");
}

#[test]
fn detached_boolean_token_remains_positional() {
    rejects(
        &[
            "--slice",
            "0",
            "--datadir",
            "untouched",
            "--enable-pressure-advance",
            "false",
            "missing.stl",
        ],
        Some("print options require one STL"),
    );
}

fn compare_pressure(actions: &[&str], value: &str) {
    let dirty = if value == "0,0" {
        ";;;"
    } else {
        ";enable_pressure_advance;enable_pressure_advance;"
    };
    let expected: &[&str] = if value.ends_with('1') {
        &[PRESSURE_ADVANCE]
    } else {
        &[]
    };
    compare(actions, "enable_pressure_advance", value, dirty, expected);
}

fn rejects_boolean(flag: &str) {
    rejects(
        &[
            "--slice",
            "0",
            "--datadir",
            "untouched",
            flag,
            "missing.stl",
        ],
        None,
    );
}

#[test]
fn trailing_comma_boolean_vector_matches_native() {
    compare_pressure(&["--enable-pressure-advance=1,", "--slice", "0"], "1");
}
