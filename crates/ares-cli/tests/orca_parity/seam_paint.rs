use std::fs;

use crate::{
    OrcaRunner, golden,
    runner::{native_api_cli::NativeCase, native_stream_case, repo_root},
};

const UPSTREAM: &[&str] = &[
    "Format/bbs_3mf.cpp:357,4041,5389-5390,7773-7780",
    "GCode/SeamPlacer.cpp:557-979,1077-1156,1176-1275,1498-1627,2005-2083",
];
const VARIANTS: [&str; 5] = ["plain", "front", "rear", "both", "side"];

fn input(printer: &str, variant: &str) -> (String, Vec<u8>, String) {
    let label = format!("{printer}-{variant}");
    let file = format!("{label}.3mf");
    let project = fs::read(repo_root().join("tests/parity/seam-paint").join(&file)).unwrap();
    let (digest, _) = include_str!("../../../../tests/parity/seam-paint/SHA256SUMS")
        .lines()
        .filter_map(|line| line.split_once("  "))
        .find(|(_, name)| *name == file)
        .unwrap();
    (label, project, digest.to_owned())
}

fn native(printer: &str, variant: &str) -> NativeCase {
    let (label, project, digest) = input(printer, variant);
    use crate::runner::native_api_cli::sha;
    assert_eq!(sha(&project), digest);
    NativeCase::slice(
        &OrcaRunner::from_env().unwrap().unwrap(),
        &project,
        &format!("seam-paint-{label}-"),
    )
}

fn first_inner_wall_approach(gcode: &str) -> &str {
    let mut approach = None;
    for line in gcode.lines() {
        if matches!(line, ";TYPE:Inner wall" | "; FEATURE: Inner wall") {
            return approach.expect("Native must travel to its first inner wall");
        }
        if line.starts_with("G1 X") && !line.split_whitespace().any(|word| word.starts_with('E')) {
            approach = Some(line);
        }
    }
    panic!("Native must print an inner wall");
}

#[test]
fn seam_paint_native_changes_front_and_rear_but_not_side() {
    for printer in ["x1c", "k1", "mk4"] {
        let [plain, front, rear, both, side] = VARIANTS.map(|variant| native(printer, variant));
        let plain_approach = first_inner_wall_approach(&plain.native);
        for painted in [front, rear, both] {
            assert_ne!(
                first_inner_wall_approach(&painted.native),
                plain_approach,
                "{printer}: {:?}",
                painted.root
            );
        }
        let normalize = |native: &NativeCase| {
            golden::normalize_one_generator_line(
                native.native.as_bytes(),
                golden::GeneratorKind::Orca,
            )
            .unwrap()
        };
        assert!(
            golden::first_difference(&normalize(&plain), &normalize(&side)).is_none(),
            "{printer}: {:?}",
            side.root
        );
    }
}

fn compare(printer: &str, variant: &str) {
    let (label, project, digest) = input(printer, variant);
    native_stream_case::check(
        ("seam-paint", UPSTREAM),
        &label,
        &project,
        &digest,
        (false, |_, _| {}),
    );
}

macro_rules! printer_cases {
    ($printer:literal, $plain:ident, $front:ident, $rear:ident, $both:ident, $side:ident) => {
        #[test]
        fn $plain() {
            compare($printer, "plain");
        }
        #[test]
        fn $front() {
            compare($printer, "front");
        }
        #[test]
        fn $rear() {
            compare($printer, "rear");
        }
        #[test]
        fn $both() {
            compare($printer, "both");
        }
        #[test]
        fn $side() {
            compare($printer, "side");
        }
    };
}

printer_cases!(
    "x1c",
    x1c_unpainted,
    x1c_front_enforcer,
    x1c_rear_blocker,
    x1c_both_annotations,
    x1c_side_paint
);
printer_cases!(
    "k1",
    k1_unpainted,
    k1_front_enforcer,
    k1_rear_blocker,
    k1_both_annotations,
    k1_side_paint
);
printer_cases!(
    "mk4",
    mk4_unpainted,
    mk4_front_enforcer,
    mk4_rear_blocker,
    mk4_both_annotations,
    mk4_side_paint
);

const SEAMDIFFER: &[u8] =
    include_bytes!("../../../../tests/parity/saved-seam-painted/seamdiffer.3mf");
const SEAMGAP: &[u8] = include_bytes!("../../../../tests/parity/saved-seam-painted/seamgap.3mf");

#[test]
fn fully_enforcer_painted_object_slices_with_paint_normalized() {
    native_stream_case::check(
        ("seam-paint", UPSTREAM),
        "seamdiffer",
        SEAMDIFFER,
        "3112f7d08cfd3b50f91e1958822ff7cea95138cee068a0c07951fe0d66c79c08",
        (false, |_, _| {}),
    );
}

#[test]
fn mid_edge_paint_gap_keeps_painted_seam_placement() {
    native_stream_case::check(
        ("seam-paint", UPSTREAM),
        "seamgap",
        SEAMGAP,
        "134d341f2b96973da705539dae86fd0709a484888edf480e6aa2ff6cded649be",
        (false, |_, _| {}),
    );
}
