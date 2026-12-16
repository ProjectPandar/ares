//! GCode.cpp:3962-3968: max_print_z is an integer ceiling.

#[test]
fn placeholder_max_print_z_control() {
    crate::runner::native_stream_case::check(
        ("placeholder-max-print-z", &["GCode.cpp:3962-3968"]),
        "control",
        include_bytes!("../../../../../tests/parity/placeholder-max-print-z/control.3mf"),
        "795d0ebc27cf301daa8e112e24c91468ddfd4c13b97af2527b67574d7e8bf903",
        (false, |_, _| {}),
    );
}

#[test]
fn placeholder_max_print_z_positive() {
    crate::runner::native_stream_case::check(
        ("placeholder-max-print-z", &["GCode.cpp:3962-3968"]),
        "positive",
        include_bytes!("../../../../../tests/parity/placeholder-max-print-z/positive.3mf"),
        "bb83ff8b780f7694ecce0e01536ed4a53fe58fb185c592278b5ce17fbee82ca3",
        (false, |_, _| {}),
    );
}

#[test]
fn placeholder_max_print_z_belt() {
    crate::runner::native_stream_case::check(
        ("placeholder-max-print-z", &["GCode.cpp:3962-3968"]),
        "belt",
        include_bytes!("../../../../../tests/parity/placeholder-max-print-z/belt.3mf"),
        "a03790985820c48d7fd0ec518229c148bdf58605da4ea2b85f4e26d3d12dadcf",
        (false, |_, _| {}),
    );
}

#[test]
fn placeholder_max_print_z_raft() {
    crate::runner::native_stream_case::check(
        ("placeholder-max-print-z", &["GCode.cpp:3962-3968"]),
        "raft",
        include_bytes!("../../../../../tests/parity/placeholder-max-print-z/raft.3mf"),
        "961ee5565ffd0013b264f85522e54fb383e59bce168883d4270854d73b97160a",
        (false, |_, _| {}),
    );
}

#[test]
fn placeholder_max_print_z_compound() {
    crate::runner::native_stream_case::check(
        ("placeholder-max-print-z", &["GCode.cpp:3962-3968"]),
        "compound",
        include_bytes!("../../../../../tests/parity/placeholder-max-print-z/compound.3mf"),
        "81c964f365cea5c29fb046957008feb436da5825b9d41acb8009fdd527ea41b1",
        (false, |_, _| {}),
    );
}

#[test]
fn placeholder_max_print_z_profile_baseline() {
    crate::runner::native_stream_case::check(
        ("placeholder-max-print-z", &["GCode.cpp:3962-3968"]),
        "profile-baseline",
        include_bytes!("../../../../../tests/parity/placeholder-max-print-z/profile-baseline.3mf"),
        "00714397e877750b3dab351dbf2e9815877f479f16039192b80fb2936eaac52c",
        (false, |_, _| {}),
    );
}

#[test]
fn placeholder_max_print_z_different_heights() {
    crate::runner::native_stream_case::check(
        ("placeholder-max-print-z", &["GCode.cpp:3962-3968"]),
        "different-heights",
        include_bytes!("../../../../../tests/parity/placeholder-max-print-z/different-heights.3mf"),
        "017cca9ae1b6179ed241fc1b925c150cfb3887714cb482dff21639854445e850",
        (false, |_, _| {}),
    );
}
