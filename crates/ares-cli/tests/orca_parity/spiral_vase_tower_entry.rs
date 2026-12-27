//! `GCode.cpp:1700-1756`, `GCode.cpp:8458-8485`, `GCodeWriter.cpp:917-924,1156-1173`:
//! spiral-vase tower entry lifts before the travel's acceleration and change_layer
//! honors will_move_z.

#[test]
fn spiral_vase_smooth_timelapse_tower_entry_matches_native() {
    crate::runner::native_stream_case::check(
        (
            "spiral-vase-tower-entry",
            &[
                "GCode.cpp:1700-1756,8458-8485",
                "GCodeWriter.cpp:917-924,1156-1173,1541-1550",
            ],
        ),
        "timelapse-spiral-tower",
        include_bytes!(
            "../../../../tests/parity/spiral-vase-tower-entry/timelapse-spiral-tower.3mf"
        ),
        "2e1b73b381b934936be972db8d44d1c806a0e15b553e5ed4c7b217ba6143286c",
        (false, |_, _| {}),
    );
}
