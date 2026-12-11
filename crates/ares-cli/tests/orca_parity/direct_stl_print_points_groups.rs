use super::direct_stl_print_vectors::compare;

const RECT: &str = "-110x-110,110x-110,110x110,-110x110";
const DIRTY: &str = ";;;extruder_printable_area";

#[test]
fn attached_points_groups_matches_native() {
    compare(
        &["--slice", "0", "--extruder-printable-area=0x0"],
        "extruder_printable_area",
        "0x0",
        DIRTY,
        &[],
    );
}

#[test]
fn attached_rectangle_points_groups_matches_native() {
    compare(
        &["--slice", "0", &format!("--extruder-printable-area={RECT}")],
        "extruder_printable_area",
        RECT,
        DIRTY,
        &[],
    );
}

#[test]
fn multi_group_points_groups_matches_native() {
    let value = format!("{RECT}#{RECT}");
    compare(
        &[
            "--slice",
            "0",
            &format!("--extruder-printable-area={value}"),
        ],
        "extruder_printable_area",
        &value,
        DIRTY,
        &[],
    );
}

#[test]
fn detached_points_groups_matches_native() {
    let value = format!("{RECT}#{RECT}");
    compare(
        &["--extruder-printable-area", &value, "--slice", "0"],
        "extruder_printable_area",
        &value,
        DIRTY,
        &[],
    );
}

#[test]
fn repeated_points_groups_appends_matches_native() {
    let value = format!("{RECT}#{RECT}");
    compare(
        &[
            &format!("--extruder-printable-area={RECT}"),
            "--slice",
            "0",
            &format!("--extruder-printable-area={RECT}"),
        ],
        "extruder_printable_area",
        &value,
        DIRTY,
        &[],
    );
}

#[test]
fn trailing_separator_points_groups_matches_native() {
    let value = format!("{RECT}#{RECT}");
    compare(
        &[
            "--slice",
            "0",
            &format!("--extruder-printable-area={value}#"),
        ],
        "extruder_printable_area",
        &value,
        DIRTY,
        &[],
    );
}

#[test]
fn trailing_comma_points_groups_matches_native() {
    compare(
        &["--slice", "0", "--extruder-printable-area=0x0,"],
        "extruder_printable_area",
        "0x0",
        DIRTY,
        &[],
    );
}

#[test]
fn garbage_points_groups_reads_as_zero_point_matches_native() {
    compare(
        &["--slice", "0", "--extruder-printable-area=abcxdef"],
        "extruder_printable_area",
        "0x0",
        DIRTY,
        &[],
    );
}

#[test]
fn single_coordinate_points_groups_reads_y_as_zero_matches_native() {
    compare(
        &["--slice", "0", "--extruder-printable-area=5"],
        "extruder_printable_area",
        "5x0",
        DIRTY,
        &[],
    );
}

#[test]
fn extra_coordinate_points_groups_ignores_tail_matches_native() {
    compare(
        &["--slice", "0", "--extruder-printable-area=1x2x3"],
        "extruder_printable_area",
        "1x2",
        DIRTY,
        &[],
    );
}

#[test]
fn spaced_points_groups_matches_native() {
    compare(
        &["--slice", "0", "--extruder-printable-area= 10 x 20 "],
        "extruder_printable_area",
        "10x20",
        DIRTY,
        &[],
    );
}

#[test]
fn empty_element_points_groups_reads_as_zero_point_matches_native() {
    compare(
        &["--slice", "0", "--extruder-printable-area=10x10,,20x20"],
        "extruder_printable_area",
        "10x10,0x0,20x20",
        DIRTY,
        &[],
    );
}
