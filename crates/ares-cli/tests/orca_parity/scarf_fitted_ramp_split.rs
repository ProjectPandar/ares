//! OrcaSlicer 2.5.0 `ExtrusionEntity.cpp:493-525`: split a fitted scarf ramp.

use std::fs;

use crate::{
    OrcaRunner,
    golden::compare_ordered_bytes_generator_only,
    runner::{application::cli_command, cache_identity::raw_digest, native_api_cli::NativeCase},
};

#[derive(Clone, Copy)]
enum Cap {
    FittedScarf,
    LinearScarf,
    OrdinaryArc,
}

#[test]
fn fixed_scarf_preserves_fitted_cap_arcs() {
    compare(
        "fixed-scarf",
        include_bytes!("../../../../tests/parity/scarf-fitted-ramp-split/fixed-scarf.3mf"),
        "a05ff3bd18367055b2505730422fdc00dc698fce8d95e22577e0a9e0fccf2155",
        "6",
        Cap::FittedScarf,
    );
}

#[test]
fn fixed_scarf_linear_control_matches_native() {
    compare(
        "fixed-scarf-linear",
        include_bytes!("../../../../tests/parity/scarf-fitted-ramp-split/fixed-scarf-linear.3mf"),
        "9f776e68b8136444b242d72753ca19a318eaef2b1e8826e3df2528fedf960158",
        "6",
        Cap::LinearScarf,
    );
}

#[test]
fn fixed_cap_ordinary_arcs_control_matches_native() {
    compare(
        "fixed-cap-ordinary-arcs",
        include_bytes!(
            "../../../../tests/parity/scarf-fitted-ramp-split/fixed-cap-ordinary-arcs.3mf"
        ),
        "c6a5647da0097f6066be9f3581dff3be2c091184f55161376752dbdcb8c2e861",
        "6",
        Cap::OrdinaryArc,
    );
}

#[test]
fn adaptive_scarf_preserves_fitted_cap_arcs() {
    compare(
        "adaptive-scarf",
        include_bytes!("../../../../tests/parity/scarf-fitted-ramp-split/adaptive-scarf.3mf"),
        "3044ab39d048d5f631a599d92bdbf242374a31353fabc8d2ecf43b43c9492075",
        "5.8315",
        Cap::FittedScarf,
    );
}

fn compare(label: &str, project: &[u8], sha256: &str, z: &str, cap: Cap) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    assert_eq!(raw_digest(project), sha256);
    let case = NativeCase::slice_live(&runner, project, &format!("scarf-fitted-split-{label}-"));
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
    check_native_cap(&case.native, z, cap);
    compare_ordered_bytes_generator_only(case.native.as_bytes(), &fs::read(output).unwrap())
        .unwrap_or_else(|error| panic!("{label}: {error}; {:?}", case.root));
}

fn check_native_cap(gcode: &str, height: &str, cap: Cap) {
    let mut outer_wall = false;
    let mut saw_ramp = false;
    let mut saw_flat_line = false;
    let mut saw_flat_arc = false;
    let cap_gcode = gcode
        .split_once(&format!("; CHANGE_LAYER\n; Z_HEIGHT: {height}\n"))
        .expect("Native cap layer")
        .1;
    for line in cap_gcode
        .lines()
        .take_while(|line| *line != "; CHANGE_LAYER")
    {
        if let Some(role) = line.strip_prefix("; FEATURE: ") {
            outer_wall = role == "Outer wall";
        }
        if !outer_wall {
            continue;
        }
        let mut words = line.split(';').next().unwrap().split_ascii_whitespace();
        let Some(cmd @ ("G1" | "G2" | "G3")) = words.next() else {
            continue;
        };
        let (mut xy, mut z, mut extrudes) = (false, false, false);
        for word in words {
            xy |= word.starts_with(['X', 'Y']);
            z |= word.starts_with('Z');
            extrudes |= word
                .strip_prefix('E')
                .is_some_and(|e| e.parse::<f64>().unwrap() > 0.0);
        }
        if xy && extrudes {
            if z {
                assert_eq!(cmd, "G1", "Native cap ramp is linear: {line}");
                saw_ramp = true;
            } else if cmd == "G1" {
                saw_flat_line = true;
            } else {
                if matches!(cap, Cap::FittedScarf) {
                    assert!(saw_ramp, "Native flat arc follows the ramp: {line}");
                }
                saw_flat_arc = true;
            }
        }
    }
    assert_eq!(saw_ramp, !matches!(cap, Cap::OrdinaryArc));
    assert_eq!(saw_flat_arc, !matches!(cap, Cap::LinearScarf));
    if matches!(cap, Cap::LinearScarf) {
        assert!(saw_flat_line, "Native linear cap has a flat continuation");
    }
}
