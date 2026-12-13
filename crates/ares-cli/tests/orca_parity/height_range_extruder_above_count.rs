//! A height range's `extruder` above the filament count is clipped when the
//! print is applied, not rejected: `region_config_from_model_volume` clamps the
//! six feature filaments to 1 (`PrintObject.cpp:4394-4440`, clamps :4424-4430),
//! while the raw id still counts as a used filament (`Print.cpp:705-726`) for
//! `normalize_fdm_2` (`PrintApply.cpp:1350,1369`, `PrintConfig.cpp:10478-10518`).

use crate::runner::native_stream_case;

#[test]
fn height_range_extruder_above_the_filament_count_prints_on_filament_one() {
    native_stream_case::check(
        (
            "height-range-extruder-above-count",
            &[
                "PrintObject.cpp:4276-4301,4394-4440",
                "Print.cpp:705-726",
                "PrintApply.cpp:1350,1369",
            ],
        ),
        "x1c-range-extruder-3-of-2",
        include_bytes!(
            "../../../../tests/parity/height-range-extruder-above-count/x1c-range-extruder-3-of-2.3mf"
        ),
        "a0f709083a9ff188635e26675e44e8bce73b14b7949133f36b288d149443006a",
        (false, |_, _| {}),
    );
}
