//! Bare vector placeholder indexing (`PlaceholderParser.cpp:1315-1324`,
//! `GCode.cpp:11009-11014`).
//!
//! A bare float-vector placeholder uses the current filament id only when
//! `"filament_" + key` is in `filament_extruder_override_keys`
//! (`PrintConfig.cpp:97-122`). Every other vector uses
//! `ctx->get_extruder_id()`: `filament_map[current_filament] - 1` when the
//! 1-based map entry is positive, otherwise the current filament id.
//! `GCode.cpp:10996-11014` remaps the filament options by variant column and
//! installs `filament_map` in the placeholder parser. `filament_start_gcode`
//! is rendered with the new filament id (`GCode.cpp:11084-11099`).

#[test]
fn filament_start_pressure_advance_uses_mapped_extruder_column() {
    let project = include_bytes!(
        "../../../../tests/parity/todo846-filament-start-pressure-advance/project.3mf"
    );
    crate::runner::native_stream_case::check(
        (
            "todo846-filament-start-pressure-advance",
            &[
                "PlaceholderParser.cpp:1315-1324",
                "GCode.cpp:11009-11014",
                "GCode.cpp:11084-11099",
            ],
        ),
        "project",
        project,
        "4ccf7249b133a5952ebe8cb43c402a1d45ba49f7bab0800656384c26e7882ed7",
        (true, |reference, _| {
            let values: Vec<_> = reference
                .native
                .lines()
                .filter(|line| line.starts_with(";PA="))
                .collect();
            assert!(!values.is_empty(), "native must render the probe marker");
            assert!(
                values.iter().all(|line| *line == ";PA=0.015"),
                "bare pressure_advance must use filament_map's extruder column: {values:?}"
            );
        }),
    );
}
