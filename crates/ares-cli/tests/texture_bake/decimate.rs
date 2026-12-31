use super::common::*;

#[test]
fn decimate_matches_probe() {
    let Some(probe) = probe() else {
        return;
    };
    let soup = grid_soup(3);
    let nt = soup.pos.len() / 3;
    let locked = (0..nt).map(|t| u8::from(t % 7 == 0)).collect::<Vec<_>>();
    let colors: Vec<i32> = (0..nt).map(|t| (t % 3) as i32).collect();
    let cases = [
        (4usize, false, 0.005, false, false, 0),
        (4, true, 0.005, false, false, 0),
        (4, true, 0.005, true, false, 0),
        (4, true, 0.5, true, true, 0),
        (0, true, 0.005, true, true, 0),
        (4, true, 0.005, false, false, 1),
        (4, true, 0.005, false, false, 2),
        (4, true, 0.005, false, false, 3),
    ];
    for (target, harvest_flat, harvest_tol, use_locked, use_color, progress_mode) in cases {
        let mut input = soup_bytes(&soup);
        if use_locked {
            input.extend_from_slice(&locked);
        }
        if use_color {
            push_u32(&mut input, colors.len() as u32);
            for c in &colors {
                push_i32(&mut input, *c);
            }
        }
        let args = vec![
            "decimate".into(),
            target.to_string(),
            u8::from(harvest_flat).to_string(),
            bits64(harvest_tol),
            u8::from(use_locked).to_string(),
            u8::from(use_color).to_string(),
            progress_mode.to_string(),
        ];
        let expected = run_probe(&probe, &args, &input);
        let mut calls = 0;
        let mut progress = |_fraction: f64| -> bool {
            calls += 1;
            match progress_mode {
                0 | 1 => true,
                2 => false,
                _ => calls < 2,
            }
        };
        let result = decimate(
            &soup,
            DecimateRequest {
                target_triangles: target,
                harvest_flat,
                harvest_tol,
                locked_faces: if use_locked { locked.as_slice() } else { &[] },
                on_progress: if progress_mode != 0 {
                    Some(&mut progress)
                } else {
                    None
                },
                face_color: if use_color { colors.as_slice() } else { &[] },
            },
        );
        let mut bytes = soup_bytes(&result.geometry);
        push_u32(&mut bytes, result.face_color.len() as u32);
        for c in &result.face_color {
            push_i32(&mut bytes, *c);
        }
        push_u32(&mut bytes, u32::from(result.locked_over_budget));
        push_u32(&mut bytes, u32::from(result.target_cost_detail));
        assert_eq!(
            bytes, expected,
            "decimate target={target} harvest={harvest_flat} locked={use_locked} color={use_color} progress={progress_mode}"
        );
    }
}
