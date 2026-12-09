//! OrcaSlicer 2.5.0 `GCode.cpp:9696-9708`.

use std::fs;

use crate::{
    OrcaRunner,
    golden::compare_ordered_bytes_generator_only,
    runner::{
        application::cli_command,
        native_api_cli::{NativeCase, sha},
    },
};

#[test]
fn scarf_percentage_uses_the_flow_capped_overhang_reference() {
    compare(
        "percent-50",
        include_bytes!("../../../../tests/parity/scarf-overhang-percent-reference/percent-50.3mf"),
        "e7288d1e5a61d544da6fee66d6429c24dcb75e2c258ede504c24c04a29be439a",
        "G1 F2100",
    );
}

#[test]
fn absolute_scarf_speed_matches_native_on_overhang() {
    compare(
        "absolute-100",
        include_bytes!(
            "../../../../tests/parity/scarf-overhang-percent-reference/absolute-100.3mf"
        ),
        "170ef419e49520e84e21049f2c1e5ef8f57f1a584b0f725e85806039b6ea4938",
        "G1 F3900",
    );
}

#[test]
fn full_scarf_percentage_matches_native_on_overhang() {
    compare(
        "percent-100",
        include_bytes!("../../../../tests/parity/scarf-overhang-percent-reference/percent-100.3mf"),
        "44643734ecd5377beda00183328a935fd888f5a9a4d03de62707a0d2c34b396d",
        "G1 F4200",
    );
}

fn compare(label: &str, project: &[u8], digest: &str, feedrate: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    assert_eq!(sha(project), digest);
    let case = NativeCase::slice_live(&runner, project, &format!("scarf-overhang-{label}-"));
    let output = case.root.join("ares.cli.gcode");
    let cli = cli_command()
        .args(["slice", "-o"])
        .arg(&output)
        .arg(case.root.join("input.3mf"))
        .output()
        .unwrap();
    fs::write(case.root.join("ares.cli.stdout"), &cli.stdout).unwrap();
    fs::write(case.root.join("ares.cli.stderr"), &cli.stderr).unwrap();
    assert!(cli.status.success(), "Ares {:?}: {cli:?}", case.root);
    assert!(
        native_has_ramp_feedrate(&case.native, feedrate),
        "{label}: Native must emit {feedrate} before a sloped outer-wall extrusion on Z5.2; {:?}",
        case.root,
    );
    compare_ordered_bytes_generator_only(case.native.as_bytes(), &fs::read(output).unwrap())
        .unwrap_or_else(|error| panic!("{label}: {error}; {:?}", case.root));
}

fn native_has_ramp_feedrate(gcode: &str, feedrate: &str) -> bool {
    let (_, layer) = gcode.split_once("\n;Z:5.2\n").expect("Native Z5.2 layer");
    let mut lines = layer
        .lines()
        .take_while(|line| !line.starts_with(";Z:"))
        .peekable();
    let mut outer_wall = false;
    while let Some(line) = lines.next() {
        if let Some(role) = line.strip_prefix(";TYPE:") {
            outer_wall = role == "Outer wall";
        }
        if outer_wall && line == feedrate && lines.peek().is_some_and(|line| is_ramp_move(line)) {
            return true;
        }
    }
    false
}

fn is_ramp_move(line: &str) -> bool {
    let Some(args) = line.strip_prefix("G1 ") else {
        return false;
    };
    let words = args.split_ascii_whitespace();
    let value = |axis| {
        words
            .clone()
            .find_map(|word| word.strip_prefix(axis))
            .and_then(|value| value.parse::<f64>().ok())
    };
    value('X').is_some()
        && value('Y').is_some()
        && value('Z').is_some_and(|z| (5.0..5.2).contains(&z))
        && value('E').is_some_and(|e| e > 0.0)
}
