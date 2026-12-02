use std::collections::BTreeSet;

use ares_core::GenerationMetadata;

use crate::{OrcaRunner, runner::native_api_cli::NativeCase};

const WIPE_DEFAULT: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/parity/retraction-option-values/wipe-after-default.3mf"
));
const WIPE_PRINTER: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/parity/retraction-option-values/wipe-after-printer.3mf"
));
const WIPE_FILAMENT: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/parity/retraction-option-values/wipe-after-filament.3mf"
));
const TOOL_DEFAULT: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/parity/retraction-option-values/toolchange-length-default.3mf"
));
const TOOL_FILAMENT: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/parity/retraction-option-values/toolchange-length-filament.3mf"
));

struct Wipe<'a> {
    path: Vec<&'a str>,
    retract_during: f64,
    retract_after: f64,
}

fn first_wipe(gcode: &str) -> Wipe<'_> {
    let (_, start) = gcode.split_once(";WIPE_START\n").expect("wipe motion");
    let (moves, tail) = start.split_once(";WIPE_END\n").expect("wipe end");
    let mut path = Vec::new();
    let mut retract_during = 0.0;
    for line in moves.lines().filter(|line| line.starts_with("G1 X")) {
        let (xy, e) = line.split_once(" E").expect("retraction during wiping");
        let amount: f64 = e.split_whitespace().next().unwrap().parse().unwrap();
        assert!(amount < 0.0, "expected a negative E on {line}");
        path.push(xy);
        retract_during -= amount;
    }
    assert!(!path.is_empty());
    let retract_after = tail.strip_prefix("G1 E-").map_or(0.0, |rest| {
        rest.split_whitespace().next().unwrap().parse().unwrap()
    });
    Wipe {
        path,
        retract_during,
        retract_after,
    }
}

#[test]
fn printer_and_filament_percentages_reserve_retraction_until_after_wiping() {
    let runner = OrcaRunner::from_env()
        .unwrap()
        .expect("Native slicing oracle");
    let control = NativeCase::slice_live(&runner, WIPE_DEFAULT, "wipe-after-default-");
    let observed = first_wipe(&control.native);
    assert!(
        observed.retract_after.abs() < 1e-5,
        "no reserved retraction"
    );
    assert!((observed.retract_during - 1.6).abs() < 1e-5);
    let metadata = GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0);
    control.compare(metadata);

    for (input, label, expected_after) in [
        (WIPE_PRINTER, "wipe-after-printer-", 1.1),
        (WIPE_FILAMENT, "wipe-after-filament-", 0.7),
    ] {
        let variant = NativeCase::slice_live(&runner, input, label);
        let changed = first_wipe(&variant.native);
        assert_eq!(changed.path, observed.path, "same wipe motion, {label}");
        assert!(changed.retract_during < observed.retract_during, "{label}");
        assert!(
            (changed.retract_after - expected_after).abs() < 1e-5,
            "{label}"
        );
        assert!(
            (changed.retract_during + changed.retract_after - observed.retract_during).abs() < 1e-5,
            "{label}"
        );
        variant.compare(metadata);
    }
}

fn tool_reload_amounts(gcode: &str) -> BTreeSet<(&str, &str)> {
    let (body, _) = gcode.split_once("; CONFIG_BLOCK_START\n").unwrap();
    body.split("; Change Tool")
        .skip(1)
        .filter_map(|span| {
            let (change, body) = span.split_once('\n').unwrap();
            // Startup and the first pick of the second tool are not reloads.
            if change.ends_with("(layer -1)") || change.ends_with("(layer 0)") {
                return None;
            }
            let mut printing = body
                .lines()
                .take_while(|line| !line.starts_with(";TYPE:") && *line != ";LAYER_CHANGE");
            let tool = printing
                .find_map(|line| match line.split_whitespace().next() {
                    Some(tool @ ("T0" | "T1")) => Some(tool),
                    _ => None,
                })
                .expect("stock tool pick before first extrusion path");
            let reload = printing
                .find_map(|line| line.strip_prefix("G1 E"))
                .and_then(|rest| rest.split_whitespace().next())
                .expect("filament reload after stock tool pick");
            Some((tool, reload))
        })
        .collect()
}

#[test]
fn filament_toolchange_retract_lengths_follow_the_selected_tool() {
    let runner = OrcaRunner::from_env()
        .unwrap()
        .expect("Native slicing oracle");
    let control = NativeCase::slice_live(&runner, TOOL_DEFAULT, "toolchange-length-default-");
    let variant = NativeCase::slice_live(&runner, TOOL_FILAMENT, "toolchange-length-filament-");
    assert_eq!(
        tool_reload_amounts(&control.native),
        BTreeSet::from([("T0", "10"), ("T1", "10")])
    );
    assert_eq!(
        tool_reload_amounts(&variant.native),
        BTreeSet::from([("T0", "3.5"), ("T1", "4.25")])
    );
    let metadata = GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0);
    control.compare(metadata);
    variant.compare(metadata);
}
