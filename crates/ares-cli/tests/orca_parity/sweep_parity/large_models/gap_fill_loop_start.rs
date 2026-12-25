use std::{f64::consts::TAU, ffi::OsString, fs};

use super::super::{compare_slice, temp_root};
use crate::{load_settings_cli::preset_files, runner::OrcaRunner};

/// An upright tube, 8 mm wide and 1.2 mm high, whose hole sits 0.05 mm off
/// the centre. Two walls on each side leave a gap of changing width, which
/// the classic generator fills with one closed loop of several paths.
fn tube_stl() -> Vec<u8> {
    const SEGMENTS: usize = 64;
    let ring = |radius: f64, centre: (f64, f64), z: f64| {
        (0..SEGMENTS)
            .map(|i| {
                let angle = TAU * i as f64 / SEGMENTS as f64;
                [
                    centre.0 + radius * angle.cos(),
                    centre.1 + radius * angle.sin(),
                    z,
                ]
                .map(|value| value as f32)
            })
            .collect::<Vec<_>>()
    };
    let hole = (0.05, 0.05 / 3.0);
    let (outer_bottom, outer_top) = (ring(4.0, (0.0, 0.0), 0.0), ring(4.0, (0.0, 0.0), 1.2));
    let (hole_bottom, hole_top) = (ring(1.9, hole, 0.0), ring(1.9, hole, 1.2));
    let mut bytes = vec![0; 80];
    bytes.extend((8 * SEGMENTS as u32).to_le_bytes());
    for i in 0..SEGMENTS {
        let j = (i + 1) % SEGMENTS;
        for triangle in [
            [outer_bottom[i], outer_bottom[j], outer_top[j]],
            [outer_bottom[i], outer_top[j], outer_top[i]],
            [hole_bottom[j], hole_bottom[i], hole_top[i]],
            [hole_bottom[j], hole_top[i], hole_top[j]],
            [outer_top[i], outer_top[j], hole_top[j]],
            [outer_top[i], hole_top[j], hole_top[i]],
            [outer_bottom[j], outer_bottom[i], hole_bottom[i]],
            [outer_bottom[j], hole_bottom[i], hole_bottom[j]],
        ] {
            bytes.extend([0; 12]);
            bytes.extend(triangle.as_flattened().iter().flat_map(|v| v.to_le_bytes()));
            bytes.extend([0; 2]);
        }
    }
    bytes
}

#[test]
fn closed_gap_fill_loop_starts_at_the_vertex_nearest_to_the_nozzle() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("sweep-large-gap-fill-loop-");
    let presets = preset_files(&root, "Elegoo", "Elegoo Neptune 4 0.4 nozzle");
    let model = root.join("tube.stl");
    fs::write(&model, tube_stl()).unwrap();
    let argv = [
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        "--load-settings".into(),
        format!("{};{}", presets[0], presets[1]).into(),
        "--load-filaments".into(),
        OsString::from(&presets[2]),
        model.into_os_string(),
    ];
    compare_slice(&runner, &root, &argv);
}
