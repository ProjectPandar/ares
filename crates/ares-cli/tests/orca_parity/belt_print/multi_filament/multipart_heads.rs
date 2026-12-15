use std::{fs, path::Path};

use super::Witness;
use crate::native_wall_clock::result_comparison_bytes;
use crate::object_emission_cases::belt_print::organic_support::{
    matches_reference, native_slice, reference,
};

const BOTH: &[u8] =
    include_bytes!("../../../../../../tests/parity/belt-placement/independent-parts-both.3mf");
const REVERSED: &[u8] =
    include_bytes!("../../../../../../tests/parity/belt-placement/independent-parts-reversed.3mf");
const FIRST: &[u8] =
    include_bytes!("../../../../../../tests/parity/belt-placement/independent-parts-first.3mf");
const SECOND: &[u8] =
    include_bytes!("../../../../../../tests/parity/belt-placement/independent-parts-second.3mf");
const ALIGNED: &[u8] =
    include_bytes!("../../../../../../tests/parity/belt-placement/independent-parts-aligned.3mf");

#[tokio::test]
async fn prints_two_belt_parts_on_their_assigned_heads() {
    compare(BOTH, &[0, 1]).await;
}

#[tokio::test]
async fn reverses_head_order_with_the_part_assignments() {
    compare(REVERSED, &[1, 0]).await;
}

#[tokio::test]
async fn keeps_the_idle_heads_saved_assignment_and_publishes_both_nozzles() {
    compare(FIRST, &[0]).await;
}

#[tokio::test]
async fn prints_both_parts_with_only_the_second_head() {
    compare(SECOND, &[1]).await;
}

#[tokio::test]
async fn applies_the_second_head_offset_before_reversing_belt_x() {
    let Some(runner) = reference() else { return };
    let work = runner.work_dir().join("aligned");
    let aligned = native_slice(&runner, &work, ALIGNED);
    let shifted = native_slice(&runner, &runner.work_dir().join("shifted"), BOTH);
    for (tool, delta) in [("T0", 0.0), ("T1", 20.0)] {
        let dx = first_x(&shifted, tool) - first_x(&aligned, tool);
        assert!((dx - delta).abs() < 0.001, "{tool} moved {dx} mm");
    }
    check_output(&work, &aligned, ALIGNED).await;
}

fn first_x(gcode: &str, tool: &str) -> f64 {
    gcode
        .lines()
        .skip_while(|line| *line != tool)
        .find_map(|line| line.strip_prefix("G1 X"))
        .unwrap()
        .split_ascii_whitespace()
        .next()
        .unwrap()
        .parse()
        .unwrap()
}

async fn compare(input: &[u8], order: &[u32]) {
    let Some(runner) = reference() else { return };
    let work = runner.work_dir().join("multipart");
    let native = native_slice(&runner, &work, input);
    let witness = Witness::of(&native);
    if order.len() == 1 {
        assert_eq!(witness.selections(), order);
    } else {
        assert!(witness.selections().starts_with(order));
        assert!(witness.selections().chunks(2).all(|pair| pair == order));
        assert_eq!(witness.tools("Outer wall"), [0, 1]);
    }
    let usage = native
        .lines()
        .find_map(|line| line.strip_prefix("; filament used [mm] = "))
        .unwrap()
        .split(", ")
        .map(|length| length.parse::<f64>().unwrap() > 0.0)
        .collect::<Vec<_>>();
    assert_eq!(usage, [order.contains(&0), order.contains(&1)]);
    let map = if order == [0] {
        "; filament_map = 1,1"
    } else {
        "; filament_map = 1,2"
    };
    assert!(native.lines().any(|line| line == map));
    assert!(
        native
            .lines()
            .any(|line| line == "; filament_nozzle_map = 0,1")
    );
    assert!(native.contains(";WIPE_START\n"));
    assert!(!native.contains(";TYPE:Prime tower\n"));
    check_output(&work, &native, input).await;
}

async fn check_output(work: &Path, native: &str, input: &[u8]) {
    matches_reference(native, work, input).await;
    let command = fs::read_dir(work)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .find(|path| path.join("command.json").is_file())
        .unwrap();
    for stream in ["stdout", "stderr"] {
        let actual = fs::read(work.join(format!("ares.{stream}"))).unwrap();
        let reference = fs::read(command.join(format!("{stream}.bin"))).unwrap();
        assert_eq!(actual, reference, "{stream} in {work:?}");
    }
    let report = |path: &str| result_comparison_bytes(&fs::read(work.join(path)).unwrap());
    assert_eq!(
        report("out/result.json"),
        report("native/result.json"),
        "{work:?}"
    );
}
