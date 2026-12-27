//! `GCodeProcessor.cpp:2378-2424`: with defined tool-change travel
//! (`prime_tower_skip_points=0` avoids the documented Native undefined-X
//! corner) the preheat cooling/heating target matches Native exactly.

#[test]
fn preheat_cooling_temperature_matches_native() {
    crate::runner::native_stream_case::check(
        (
            "preheat-cooling-temperature",
            &["GCode/GCodeProcessor.cpp:2331-2425"],
        ),
        "raft-support",
        include_bytes!("../../../../tests/parity/preheat-cooling-temperature/raft-support.3mf"),
        "9ddd59bc25c121ab0adcdc9ee61be3057a06e43dd7459ce1ccf85692025fca82",
        (false, |_, _| {}),
    );
}
