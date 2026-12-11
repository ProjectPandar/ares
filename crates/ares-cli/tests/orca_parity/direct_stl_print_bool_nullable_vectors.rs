use super::direct_stl_print_vectors::{compare, compare_footer, rejects};

#[test]
fn attached_zero_nullable_bool_vector_matches_native() {
    compare(
        &["--slice", "0", "--enable-overhang-speed=0"],
        "enable_overhang_speed",
        "0",
        "enable_overhang_speed;;;",
        &[],
    );
}

#[test]
fn attached_true_nullable_bool_vector_matches_native() {
    compare(
        &["--enable-overhang-speed=true", "--slice", "0"],
        "enable_overhang_speed",
        "1",
        "enable_overhang_speed;;;",
        &[],
    );
}

#[test]
fn attached_nullable_bool_vector_with_nil_matches_native() {
    compare(
        &["--enable-overhang-speed=1,nil", "--slice", "0"],
        "enable_overhang_speed",
        "1,nil",
        "enable_overhang_speed;;;",
        &[],
    );
}

#[test]
fn repeated_nullable_bool_vector_appends_matches_native() {
    compare(
        &[
            "--enable-overhang-speed=0",
            "--slice",
            "0",
            "--enable-overhang-speed=1",
        ],
        "enable_overhang_speed",
        "0,1",
        "enable_overhang_speed;;;",
        &[],
    );
}

#[test]
fn attached_filament_nullable_bool_vector_matches_native() {
    compare(
        &["--slice", "0", "--filament-wipe=1"],
        "filament_wipe",
        "1",
        ";filament_wipe;filament_wipe;",
        &[],
    );
}

#[test]
fn attached_true_filament_nullable_bool_vector_matches_native() {
    compare(
        &["--filament-wipe=true", "--slice", "0"],
        "filament_wipe",
        "1",
        ";filament_wipe;filament_wipe;",
        &[],
    );
}

#[test]
fn attached_filament_nullable_bool_vector_with_nil_matches_native() {
    compare(
        &["--filament-wipe=1,nil", "--slice", "0"],
        "filament_wipe",
        "1,nil",
        ";filament_wipe;filament_wipe;",
        &[],
    );
}

#[test]
fn repeated_filament_nullable_bool_vector_appends_matches_native() {
    compare(
        &["--filament-wipe=1", "--slice", "0", "--filament-wipe=nil"],
        "filament_wipe",
        "1,nil",
        ";filament_wipe;filament_wipe;",
        &[],
    );
}

#[test]
fn all_nil_nullable_bool_vector_omits_footer_line_matches_native() {
    compare_footer(
        &["--enable-overhang-speed=nil", "--slice", "0"],
        "enable_overhang_speed",
        None,
        "enable_overhang_speed;;;",
        &[],
    );
}

#[test]
fn nullable_bool_vector_omission_preserves_loaded_preset() {
    compare(&["--slice", "0"], "enable_overhang_speed", "1", ";;;", &[]);
}

#[test]
fn misspelled_nullable_bool_vector_is_rejected_before_input_io() {
    rejects(
        &[
            "--slice",
            "0",
            "--enable-overhang-speed=maybe",
            "missing.stl",
        ],
        None,
    );
}

#[test]
fn bare_filament_nullable_bool_vector_matches_native() {
    compare(
        &["--filament-wipe", "--slice", "0"],
        "filament_wipe",
        "1",
        ";filament_wipe;filament_wipe;",
        &[],
    );
}

#[test]
fn bare_enable_overhang_speed_vector_matches_native() {
    compare(
        &["--enable-overhang-speed", "--slice", "0"],
        "enable_overhang_speed",
        "1",
        "enable_overhang_speed;;;",
        &[],
    );
}

#[test]
fn bare_then_nil_filament_nullable_bool_vector_appends_matches_native() {
    compare(
        &["--filament-wipe", "--slice", "0", "--filament-wipe=nil"],
        "filament_wipe",
        "1,nil",
        ";filament_wipe;filament_wipe;",
        &[],
    );
}
