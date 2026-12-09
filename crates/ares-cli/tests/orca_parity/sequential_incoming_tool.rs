use crate::runner::native_stream_case;

const PROJECT: &[u8] =
    include_bytes!("../../../../tests/parity/sequential-incoming-tool-prime/two-boxes.3mf");
const SHA: &str = "e080e7b17ad1e9b9d7bed3d0122bc47335597b54a0a3080d06528effa5e40a0d";
const MASK_UPSTREAM: &[&str] = &["GCode.cpp::_do_export:3614–3648,3833–3835,3881"];

fn check_template_mask(label: &str, project: &[u8], sha: &str, two_tools: bool, expected: &str) {
    native_stream_case::check(
        ("sequential-template-tool-mask", MASK_UPSTREAM),
        label,
        project,
        sha,
        (two_tools, |reference, replay| {
            for case in [reference, replay] {
                let start = format!("; start tool mask: {expected}");
                let end = format!("; end tool mask: {expected}");
                let (startup, _) = case
                    .native
                    .split_once("; printing object first-box.stl")
                    .unwrap();
                let (_, shutdown) = case
                    .native
                    .rsplit_once("; stop printing object second-box.stl")
                    .unwrap();
                assert!(
                    startup.lines().any(|line| line == start),
                    "Native startup: {start}"
                );
                assert!(
                    shutdown.lines().any(|line| line == end),
                    "Native shutdown: {end}"
                );
            }
        }),
    );
}

#[test]
fn by_object_machine_templates_report_only_the_last_objects_tools() {
    check_template_mask(
        "different-tool-mask",
        include_bytes!(
            "../../../../tests/parity/sequential-incoming-tool-prime/different-tool-mask.3mf"
        ),
        "6ba52a3afe26006a62c052794c9b06dd53cee8fb106aefa3dbcf8cc7f94fd17a",
        true,
        "0 1",
    );
}

#[test]
fn by_object_machine_templates_report_the_shared_tool() {
    check_template_mask(
        "same-tool-mask",
        include_bytes!(
            "../../../../tests/parity/sequential-incoming-tool-prime/same-tool-mask.3mf"
        ),
        "4e500de42862706e18f933222589d7f2da9ae32069682d9d5a362a585788b581",
        false,
        "1 0",
    );
}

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
