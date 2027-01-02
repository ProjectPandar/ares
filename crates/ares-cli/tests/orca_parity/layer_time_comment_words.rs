//! Layer time parsing reads words inside a motion-line comment when the
//! semicolon is attached to a value (`CoolingBuffer.cpp:395-436`): the word
//! skipper only stops on space/tab/NUL, so `G1 X... F4000; Filament gcode`
//! parses `F` from `Filament` with value 0 and divides a nonzero move length
//! by feedrate 0, making `layer_time` infinite. `CoolingBuffer.cpp:816-821`
//! then skips the fan interpolation comparisons and keeps `fan_min_speed`.

#[test]
fn layer_time_comment_words_match_original() {
    let project =
        include_bytes!("../../../../tests/parity/todo846-layer-time-comment-words/project.3mf");
    crate::runner::native_stream_case::check(
        (
            "todo846-layer-time-comment-words",
            &["CoolingBuffer.cpp:395-436", "CoolingBuffer.cpp:816-821"],
        ),
        "project",
        project,
        "26b2dc96904108af2615378d4e8a2539e7e4e0c5336b4a91f5aa84def9559421",
        (true, |reference, _| {
            assert!(
                reference
                    .native
                    .lines()
                    .any(|line| line == "G1 X128 Y128 F4000; Filament gcode"),
                "native must carry the comment word probe"
            );
        }),
    );
}
