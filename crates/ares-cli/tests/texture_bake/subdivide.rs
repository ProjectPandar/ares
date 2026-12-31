use super::common::*;

#[test]
fn subdivide_matches_probe() {
    let Some(probe) = probe() else {
        return;
    };
    let (mesh, _) = fixture();
    let base = to_soup(&mesh, &[]);
    let excluded_soup = to_soup(&mesh, &[0, 1, 0, 1, 1]);
    let excluded_faces = vec![0u8, 1, 0, 1, 1];
    let cases = [
        (6.0, false, false, 16_000_000, 0, 0),
        (6.0, true, false, 16_000_000, 0, 0),
        (4.5, false, true, 16_000_000, 0, 0),
        (4.5, false, false, 6, 0, 0),
        (4.5, false, false, 4, 0, 0),
        (4.5, false, false, 16_000_000, 1, 1),
        (4.5, false, false, 16_000_000, 2, 3),
        (4.5, false, true, 16_000_000, 1, 2),
        (4.5, true, true, 16_000_000, 2, 0),
        (2.0, false, false, 16_000_000, 1, 1),
        (6.0, false, true, 16_000_000, 1, 1),
    ];
    for (max_edge, fast, use_excluded, safety_cap, within_mode, progress_mode) in cases {
        let soup = if use_excluded { &excluded_soup } else { &base };
        let mut input = soup_bytes(soup);
        if use_excluded {
            input.extend_from_slice(&excluded_faces);
        }
        let args = vec![
            "subdivide".into(),
            bits64(max_edge),
            u8::from(fast).to_string(),
            u8::from(use_excluded).to_string(),
            safety_cap.to_string(),
            within_mode.to_string(),
            progress_mode.to_string(),
        ];
        let expected = run_probe(&probe, &args, &input);
        let mut progress_calls = 0;
        let mut progress = |_fraction: f64, _triangles: usize, _longest: f64| -> bool {
            progress_calls += 1;
            match progress_mode {
                0 => true,
                1 => true,
                2 => false,
                _ => progress_calls < 2,
            }
        };
        let within = |p: &[f64; 3], r: f64| -> bool {
            match within_mode {
                1 => p[0] < 4.0 + r * 0.1,
                2 => p[2] > 2.0 - r * 0.05,
                _ => true,
            }
        };
        let result = subdivide(
            soup,
            SubdivideRequest {
                max_edge_length: max_edge,
                face_excluded: if use_excluded {
                    excluded_faces.as_slice()
                } else {
                    &[]
                },
                fast,
                safety_cap,
                on_progress: Some(&mut progress),
                within: if within_mode != 0 {
                    Some(&within)
                } else {
                    None
                },
            },
        );
        let mut bytes = soup_bytes(&result.geometry);
        push_u32(&mut bytes, result.face_parent_id.len() as u32);
        for id in &result.face_parent_id {
            push_i32(&mut bytes, *id);
        }
        push_u32(&mut bytes, u32::from(result.safety_cap_hit));
        assert_eq!(
            bytes, expected,
            "subdivide {max_edge} fast={fast} excluded={use_excluded} cap={safety_cap} within={within_mode} progress={progress_mode}"
        );
    }
}
