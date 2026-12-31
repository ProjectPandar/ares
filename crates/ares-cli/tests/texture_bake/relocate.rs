use super::common::*;

#[test]
fn relocate_matches_probe() {
    let Some(probe) = probe() else {
        return;
    };
    let soup = grid_soup(3);
    let nt = soup.pos.len() / 3;
    let locked = (0..nt).map(|t| u8::from(t % 5 == 0)).collect::<Vec<_>>();
    let cases = [
        (RelocateSettings::default(), false, 0),
        (RelocateSettings::default(), true, 0),
        (
            RelocateSettings {
                iterations: 5,
                max_move_fraction: 0.5,
                min_gradient_fraction: 0.01,
                contour_level: 0.35,
                gradient_step_fraction: 0.1,
            },
            true,
            0,
        ),
        (RelocateSettings::default(), false, 1),
        (
            RelocateSettings {
                iterations: 1,
                ..RelocateSettings::default()
            },
            true,
            1,
        ),
    ];
    for (settings, use_locked, sample_mode) in cases {
        let mut input = soup_bytes(&soup);
        if use_locked {
            input.extend_from_slice(&locked);
        }
        let args = vec![
            "relocate".into(),
            settings.iterations.to_string(),
            bits64(settings.max_move_fraction),
            bits64(settings.min_gradient_fraction),
            bits64(settings.contour_level),
            bits64(settings.gradient_step_fraction),
            u8::from(use_locked).to_string(),
            sample_mode.to_string(),
        ];
        let expected = run_probe(&probe, &args, &input);
        let result = relocate_to_contours(
            &soup,
            |p, sn, bn| {
                if sample_mode == 1 {
                    0.5
                } else {
                    probe_sample(p, sn, bn)
                }
            },
            &settings,
            if use_locked { &locked } else { &[] },
        );
        let mut bytes = soup_bytes(&result.geometry);
        push_u32(&mut bytes, result.moved as u32);
        push_u32(&mut bytes, result.rejected as u32);
        assert_eq!(bytes, expected, "relocate {settings:?}");
    }
}
