use super::direct_stl_print_vectors::{compare, rejects};

#[test]
fn travel_percent() {
    compare_travel(
        &["--initial-layer-travel-speed=35%", "--slice", "0"],
        "35%",
        &["G1 Z.6 F3150"],
    );
}

#[test]
fn travel_absolute() {
    compare_travel(
        &["--initial-layer-travel-speed", "35", "--slice", "0"],
        "35",
        &["G1 Z.6 F2100"],
    );
}

#[test]
fn travel_joined() {
    compare_travel(
        &["--initial-layer-travel-speed", " 35% , 25 ", "--slice", "0"],
        "35%,25",
        &["G1 Z.6 F3150"],
    );
}

#[test]
fn travel_repeated() {
    compare_travel(
        &[
            "--initial-layer-travel-speed=35%",
            "--slice",
            "0",
            "--initial-layer-travel-speed",
            "25",
        ],
        "35%,25",
        &["G1 Z.6 F3150"],
    );
}

#[test]
fn travel_reverse_joined() {
    compare_travel(
        &["--initial-layer-travel-speed=25,35%", "--slice", "0"],
        "25,35%",
        &["G1 Z.6 F1500"],
    );
}

#[test]
fn travel_reverse_repeated() {
    compare_travel(
        &[
            "--initial-layer-travel-speed",
            "25",
            "--slice",
            "0",
            "--initial-layer-travel-speed=35%",
        ],
        "25,35%",
        &["G1 Z.6 F1500"],
    );
}

#[test]
fn travel_explicit_default_marks_process_dirty() {
    compare_travel(
        &["--initial-layer-travel-speed=100%", "--slice", "0"],
        "100%",
        &[],
    );
}

#[test]
fn perimeter_percent() {
    compare_perimeter(&["--small-perimeter-speed=40%", "--slice", "0"], "40%");
}

#[test]
fn perimeter_absolute() {
    compare_perimeter(&["--small-perimeter-speed", "40", "--slice", "0"], "40");
}

#[test]
fn perimeter_joined() {
    compare_perimeter(
        &["--small-perimeter-speed", " 40% , 25 ", "--slice", "0"],
        "40%,25",
    );
}

#[test]
fn perimeter_repeated() {
    compare_perimeter(
        &[
            "--small-perimeter-speed=40%",
            "--slice",
            "0",
            "--small-perimeter-speed",
            "25",
        ],
        "40%,25",
    );
}

#[test]
fn perimeter_reverse_joined() {
    compare_perimeter(
        &["--small-perimeter-speed=25,40%", "--slice", "0"],
        "25,40%",
    );
}

#[test]
fn perimeter_reverse_repeated() {
    compare_perimeter(
        &[
            "--small-perimeter-speed",
            "25",
            "--slice",
            "0",
            "--small-perimeter-speed=40%",
        ],
        "25,40%",
    );
}

#[test]
fn omission_keeps_clean_process_column() {
    compare(
        &["--slice", "0"],
        "initial_layer_travel_speed",
        "100%",
        ";;;",
        &[],
    );
}

#[test]
fn repeated_percent_vector_keeps_its_implicit_percent_unit() {
    compare(
        &[
            "--filament-shrink=+100",
            "--slice",
            "0",
            "--filament-shrink=100%",
        ],
        "filament_shrink",
        "100%,100%",
        ";;;",
        &[],
    );
}

#[test]
fn float_or_percent_vector_requires_an_operand() {
    rejects(
        &[
            "--slice",
            "0",
            "--datadir",
            "untouched",
            "missing.stl",
            "--initial-layer-travel-speed",
        ],
        None,
    );
}

fn compare_travel(actions: &[&str], value: &str, motion: &[&str]) {
    compare(
        actions,
        "initial_layer_travel_speed",
        value,
        "initial_layer_travel_speed;;;",
        motion,
    );
}

fn compare_perimeter(actions: &[&str], value: &str) {
    compare(
        actions,
        "small_perimeter_speed",
        value,
        "small_perimeter_speed;;;",
        &[],
    );
}
