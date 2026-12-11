use super::direct_stl_print_vectors::{compare, rejects};

#[test]
fn scalar_string_omission_preserves_loaded_preset() {
    compare(&["--slice", "0"], "notes", "", ";;;", &[]);
}

#[test]
fn single_scalar_string_argument_matches_native() {
    compare(
        &["--notes", "w3 probe", "--slice", "0"],
        "notes",
        "w3 probe",
        "notes;;;",
        &[],
    );
}

#[test]
fn attached_scalar_string_matches_native() {
    compare(
        &["--notes=w3 probe", "--slice", "0"],
        "notes",
        "w3 probe",
        "notes;;;",
        &[],
    );
}

#[test]
fn comma_scalar_string_matches_native() {
    compare(
        &["--notes", "a,b;c=d", "--slice", "0"],
        "notes",
        "a,b;c=d",
        "notes;;;",
        &[],
    );
}

#[test]
fn repeated_scalar_string_last_wins_matches_native() {
    compare(
        &["--notes", "first", "--slice", "0", "--notes", "w3 probe"],
        "notes",
        "w3 probe",
        "notes;;;",
        &[],
    );
}

#[test]
fn missing_scalar_string_operand_creates_no_artifact() {
    rejects(&["--slice", "0", "missing.stl", "--notes"], None);
}
