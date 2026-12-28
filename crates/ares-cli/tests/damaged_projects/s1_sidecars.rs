use std::io::Read;

use super::support::{Runner, compare, replace_members};

const TWO_PLATES: &[u8] =
    include_bytes!("../../../../tests/parity/custom-gcode-overview/two-plates.3mf");
const BRIM_BOTH: &[u8] =
    include_bytes!("../../../../tests/parity/belt-brim-fallback/auto-brim-on-both-plates.3mf");

fn truncate_in_second_plate(input: &[u8], member: &str) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(input)).unwrap();
    let mut bytes = Vec::new();
    archive
        .by_name(member)
        .unwrap()
        .read_to_end(&mut bytes)
        .unwrap();
    let text = String::from_utf8(bytes).unwrap();
    let second = text.match_indices("<plate").nth(1).unwrap().0;
    let cut = second + (text.len() - second).min(40);
    let mut bytes = text.into_bytes();
    bytes.truncate(cut);
    replace_members(input, &[(member, Some(bytes))])
}

#[test]
fn truncated_slice_info_keeps_partial_read_matches_native() {
    let Some(runner) = Runner::from_env("s1-slice-info") else {
        return;
    };
    let damaged = truncate_in_second_plate(BRIM_BOTH, "Metadata/slice_info.config");
    for (label, args) in [
        ("slice-info-truncated-info", vec!["--info"]),
        (
            "slice-info-truncated-export",
            vec!["--export-3mf", "out.3mf"],
        ),
    ] {
        let (native, _) = compare(&runner, label, ("saved.3mf", &damaged), &args, |_| {});
        assert_eq!(native.code, Some(0), "{label}");
    }
}

#[test]
fn two_plate_filament_sequence_keeps_first_plate_matches_native() {
    let Some(runner) = Runner::from_env("s1-filament-seq") else {
        return;
    };
    let payload = br#"{"plate_1":{"nozzle_sequence":[0],"optimal_assignment":[0],"sequence":[1]},"plate_2":{"nozzle_sequence":["bad"],"sequence":[1]}}"#;
    let damaged = replace_members(
        TWO_PLATES,
        &[("Metadata/filament_sequence.json", Some(payload.to_vec()))],
    );
    let (native, _) = compare(
        &runner,
        "filament-seq-partial-plate1",
        ("saved.3mf", &damaged),
        &["--outputdir", "out", "--slice", "1"],
        |_| {},
    );
    assert_eq!(native.code, Some(0));
}
