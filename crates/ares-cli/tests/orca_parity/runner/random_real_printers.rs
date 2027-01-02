//! Reduced random combinations of real printers: the brim's thermal length (`MaterialType.cpp:22-100`) and the
//! seam spline (`Geometry/Curves.hpp:115-170`, Eigen `Householder.h:76-85`).

use crate::runner::native_stream_case::check;

fn matches(label: &str, source: &str, project: &[u8], sha: &str) {
    check(
        ("todo844-random-real-printers", &[source]),
        label,
        project,
        sha,
        (false, |_, _| {}),
    );
}

#[test]
fn random_real_printers_brim_thermal_length() {
    matches(
        "brim-thermal-length",
        "MaterialType.cpp:22-100",
        include_bytes!("../../../../../tests/parity/random-real-printers/brim-thermal-length.3mf"),
        "52dd7c96d884fb2bb394ea1f7e4e1b6c56e648c2cbf10beeaf60e16d487613a5",
    );
}

#[test]
fn random_real_printers_seam_segments() {
    matches(
        "seam-segments",
        "Geometry/Curves.hpp:115-170",
        include_bytes!("../../../../../tests/parity/random-real-printers/seam-segments.3mf"),
        "59736677c9fa465a9f5eb937cfbd2a869cf80b5451f0362537cfe257d61eb45f",
    );
}

#[test]
fn random_real_printers_seam_householder() {
    matches(
        "seam-householder",
        "Householder.h:76-85",
        include_bytes!("../../../../../tests/parity/random-real-printers/seam-householder.3mf"),
        "06680bdf22705a4c671005e7966a50dbaed7c568fc3c2c85016fcd0fb3dec6d0",
    );
}

#[test]
fn random_real_printers_belt_fan_wipe() {
    matches(
        "belt-fan-wipe",
        "GCode.cpp:10131",
        include_bytes!("../../../../../tests/parity/random-real-printers/belt-fan-wipe.3mf"),
        "5d8beba41a180f9ad9ce0d3a40ba04e4f92faf4235f0798b57689ea60ce99ba2",
    );
}
