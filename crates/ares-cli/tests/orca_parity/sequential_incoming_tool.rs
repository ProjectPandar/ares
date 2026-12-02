use crate::runner::native_stream_case;

const PROJECT: &[u8] =
    include_bytes!("../../../../tests/parity/sequential-incoming-tool-prime/two-boxes.3mf");
const SHA: &str = "e080e7b17ad1e9b9d7bed3d0122bc47335597b54a0a3080d06528effa5e40a0d";

#[test]
fn by_object_changes_to_the_incoming_tool_before_origin_travel() {
    native_stream_case::check(
        (
            "sequential-incoming-tool-prime",
            &["GCode.cpp::_do_export:4639–4716;GCode::set_extruder:10990–11474"],
        ),
        "prusa-xl-two-boxes",
        PROJECT,
        SHA,
        (true, |reference, replay| {
            for case in [reference, replay] {
                let (_, next) = case
                    .native
                    .rsplit_once("; stop printing object first-box.stl")
                    .unwrap();
                let (boundary, _) = next.split_once("; printing object second-box.stl").unwrap();
                let (before_travel, after_travel) = boundary
                    .split_once("; move to origin position for next object")
                    .unwrap();
                let selects_incoming =
                    |line: &str| line.split_ascii_whitespace().next() == Some("T1");
                assert_eq!(
                    before_travel
                        .lines()
                        .filter(|line| selects_incoming(line))
                        .count(),
                    1
                );
                assert!(!after_travel.lines().any(selects_incoming));
            }
        }),
    );
}
