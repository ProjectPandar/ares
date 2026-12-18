use super::direct_stl_print_vectors::{compare, rejects, rejects_before_native};

const NOZZLE_DIRTY: &str = ";nozzle_temperature;nozzle_temperature;";

#[test]
fn single_integer_vector_argument_matches_native() {
    compare_nozzle(
        &["--nozzle-temperature", "215", "--slice", "0"],
        "215",
        215,
        NOZZLE_DIRTY,
    );
}

#[test]
fn joined_integer_vector_replaces_loaded_values() {
    compare_nozzle(
        &["--nozzle-temperature", "210,220", "--slice", "0"],
        "210,220",
        220,
        NOZZLE_DIRTY,
    );
}

#[test]
fn integer_vector_appends_across_slice_action() {
    compare_nozzle(
        &[
            "--nozzle-temperature",
            "210",
            "--slice",
            "0",
            "--nozzle-temperature=220",
        ],
        "210,220",
        220,
        NOZZLE_DIRTY,
    );
}

#[test]
fn reverse_joined_integer_vector_changes_the_active_slot() {
    compare_nozzle(
        &["--nozzle-temperature", "220,210", "--slice", "0"],
        "220,210",
        210,
        NOZZLE_DIRTY,
    );
}

#[test]
fn reverse_integer_vector_append_accepts_a_signed_operand() {
    compare_nozzle(
        &[
            "--slice",
            "0",
            "--nozzle-temperature=220",
            "--nozzle-temperature",
            "+210",
        ],
        "220,210",
        210,
        NOZZLE_DIRTY,
    );
}

#[test]
fn equal_integer_vector_does_not_dirty_the_preset() {
    compare_nozzle(
        &["--nozzle-temperature=200,200", "--slice", "0"],
        "200,200",
        200,
        ";;;",
    );
}

#[test]
fn bed_temperature_integer_vector_uses_the_same_intake() {
    compare(
        &["--cool-plate-temp=55", "--slice", "0"],
        "cool_plate_temp",
        "55",
        ";cool_plate_temp;cool_plate_temp;",
        &["M140 S55 ; set bed temperature"],
    );
}

#[test]
fn malformed_integer_vector_coerces_to_zero_like_native() {
    compare_nozzle(
        &["--nozzle-temperature", "210,nope", "--slice", "0"],
        "210,0",
        200,
        NOZZLE_DIRTY,
    );
}

#[test]
fn overflowing_integer_vector_does_not_abort() {
    rejects_nozzle_operand("2147483648");
}

#[test]
fn integer_vector_excludes_the_reserved_nil_sentinel() {
    rejects_nozzle_operand("2147483647");
}

#[test]
fn missing_integer_vector_operand_creates_no_artifact() {
    rejects(
        &[
            "--slice",
            "0",
            "--datadir",
            "untouched",
            "missing.stl",
            "--nozzle-temperature",
        ],
        None,
    );
}

#[test]
fn signed_integer_vector_reaches_the_shared_range_gate() {
    super::direct_stl_print_vectors::rejects_at_setup(
        &["--nozzle-temperature=-1,220"],
        &["nozzle_temperature: -1,220 not in range [0, 1500]"],
    );
}

fn compare_nozzle(actions: &[&str], value: &str, active_temp: i32, dirty: &str) {
    compare(
        actions,
        "nozzle_temperature",
        value,
        dirty,
        &[&format!("M104 S{active_temp} ; set nozzle temperature")],
    );
}

fn rejects_nozzle_operand(value: &str) {
    rejects_before_native(
        &[
            "--slice",
            "0",
            "--datadir",
            "untouched",
            "--nozzle-temperature",
            value,
            "missing.stl",
        ],
        "nozzle-temperature",
    );
}

#[test]
fn trailing_comma_integer_vector_matches_native() {
    compare_nozzle(
        &["--nozzle-temperature=220,", "--slice", "0"],
        "220",
        220,
        NOZZLE_DIRTY,
    );
}
