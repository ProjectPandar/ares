//! OrcaSlicer 2.5.0 `ExtrusionEntity.cpp:566-585`, `Polyline.cpp:901-945`.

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
fn scarf_complementary_ramp_preserves_native_endpoint() {
    compare(
        "tie-positive",
        include_bytes!("../../../../tests/parity/scarf-complementary-ramp-trim/tie-positive.3mf"),
        "ab2418e572b2ddcfd33bdaf8b3540cb0ffc6f0924e4e1c54dc5b273af89e421d",
    );
}

#[test]
fn scarf_complementary_ramp_with_smaller_gap_matches_native() {
    compare(
        "tie-negative",
        include_bytes!("../../../../tests/parity/scarf-complementary-ramp-trim/tie-negative.3mf"),
        "06840d76b82b9bc5f5716e1642f15777bb37018ab48a837551183abd9f3b3ed1",
    );
}

#[test]
fn scarf_complementary_ramp_with_larger_gap_matches_native() {
    compare(
        "tie-median",
        include_bytes!("../../../../tests/parity/scarf-complementary-ramp-trim/tie-median.3mf"),
        "166e2c4e904bfb2725a95b2f6cad594c9bf57cd36b86e6fdec030e9303f11d8c",
    );
}

#[test]
fn scarf_complementary_ramp_without_gap_matches_native() {
    compare(
        "gap-zero",
        include_bytes!("../../../../tests/parity/scarf-complementary-ramp-trim/gap-zero.3mf"),
        "2532f4723a8935f256e12661f2d25a18c7646114b542b3ab7f1d04251cd5a747",
    );
}

fn compare(label: &str, project: &[u8], expected_sha: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    assert_eq!(sha(project), expected_sha);
    let case = NativeCase::slice_live(&runner, project, &format!("scarf-complementary-{label}-"));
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
    check_native_scarf(&case.native);
    compare_ordered_bytes_generator_only(case.native.as_bytes(), &fs::read(output).unwrap())
        .unwrap_or_else(|error| panic!("{label}: {error}; {:?}", case.root));
}

fn check_native_scarf(gcode: &str) {
    let (_, layer) = gcode
        .split_once("; CHANGE_LAYER\n; Z_HEIGHT: 0.4\n")
        .expect("Native second layer");
    let mut saw_ramp = false;
    let mut saw_flat_after_ramp = false;
    for line in layer.lines().take_while(|line| *line != "; CHANGE_LAYER") {
        let mut words = line.split(';').next().unwrap().split_ascii_whitespace();
        let Some(command @ ("G1" | "G2" | "G3")) = words.next() else {
            continue;
        };
        let (mut xy, mut z, mut extrudes) = (false, None, false);
        for word in words {
            xy |= word.starts_with(['X', 'Y']);
            if let Some(height) = word.strip_prefix('Z') {
                z = Some(height.parse::<f64>().unwrap());
            }
            extrudes |= word
                .strip_prefix('E')
                .is_some_and(|e| e.parse::<f64>().unwrap() > 0.0);
        }
        if !xy || !extrudes {
            continue;
        }
        assert_eq!(command, "G1", "Native scarf extrusion is linear: {line}");
        saw_ramp |= z.is_some_and(|z| (0.2..0.4).contains(&z));
        saw_flat_after_ramp |= saw_ramp && z.is_none();
    }
    assert!(saw_ramp, "Native extrudes below the nominal scarf layer Z");
    assert!(
        saw_flat_after_ramp,
        "Native continues extruding after the ramp"
    );
}
