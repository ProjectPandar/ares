//! `GCode.cpp:1700-1756`, `GCode.cpp:8458-8485`, `GCode.cpp:10838-10898`,
//! `GCodeWriter.cpp:901-932,917-924,1156-1173`: spiral-vase tower entry and
//! layer-change retract lift immediately before the travel acceleration;
//! change_layer honors will_move_z.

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

#[test]
fn a1_smooth_timelapse_tower_finish_first_lift_is_immediate_like_native() {
    use crate::{OrcaRunner, runner::application};
    use ares_core::{GenerationMetadata, SlicerContext};

    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let project: &[u8] = include_bytes!(
        "../../../../tests/parity/spiral-vase-tower-entry/a1-smooth-timelapse-tower.3mf"
    );
    let case = crate::runner::native_api_cli::NativeCase::slice_live(
        &runner,
        project,
        "spiral-vase-a1-finish-first-",
    );
    let ares = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(application::slice_project_plate_validated(
            project,
            GenerationMetadata::default(),
            None,
            &ares_core::ConfigOverrides::default(),
            SlicerContext::new(0),
        ))
        .unwrap();
    let native = case.native.as_bytes();

    let windows = |gcode: &str| -> Vec<Vec<String>> {
        let lines: Vec<&str> = gcode
            .lines()
            .filter(|line| !line.starts_with("M73 "))
            .collect();
        lines
            .iter()
            .enumerate()
            .filter(|(_, line)| **line == "G1 X21.025 Y226.525")
            .filter_map(|(i, _)| {
                let start = i.checked_sub(3)?;
                let end = i.checked_add(2)?;
                lines
                    .get(start..=end)
                    .map(|slice| slice.iter().map(|line| (*line).to_owned()).collect())
            })
            .collect()
    };
    let native_windows = windows(std::str::from_utf8(native).unwrap());
    let ares_windows = windows(std::str::from_utf8(&ares).unwrap());
    assert!(!native_windows.is_empty());
    assert_eq!(
        native_windows[0],
        [
            "G1 E-.8 F1800".to_owned(),
            "G1 Z.6 F42000".to_owned(),
            "M204 S6000".to_owned(),
            "G1 X21.025 Y226.525".to_owned(),
            "G1 Z.2".to_owned(),
            "G1 E.8 F1800".to_owned(),
        ]
    );
    assert!(!ares_windows.is_empty());
    for (index, ares_window) in ares_windows.iter().enumerate() {
        assert_eq!(
            *ares_window, native_windows[index],
            "tower finish-first entry {index}"
        );
    }
}
