use super::common::*;

#[test]
fn flip_matches_probe() {
    let Some(probe) = probe() else {
        return;
    };
    let soup = grid_soup(3);
    let nt = soup.pos.len() / 3;
    let parent = vec![0i32; nt];
    let locked = (0..nt).map(|t| u8::from(t % 4 == 0)).collect::<Vec<_>>();
    let cases = [
        (FlipSettings::default(), false, false, 0),
        (FlipSettings::default(), true, false, 0),
        (FlipSettings::default(), true, true, 0),
        (
            FlipSettings {
                passes: 5,
                min_gain_fraction: 0.005,
                min_planar_cos: 0.9,
            },
            true,
            true,
            0,
        ),
        (
            FlipSettings {
                passes: 1,
                ..FlipSettings::default()
            },
            false,
            false,
            1,
        ),
    ];
    for (settings, use_parent, use_locked, sample_mode) in cases {
        let mut input = soup_bytes(&soup);
        push_u32(&mut input, if use_parent { parent.len() as u32 } else { 0 });
        if use_parent {
            for id in &parent {
                push_i32(&mut input, *id);
            }
        }
        if use_locked {
            input.extend_from_slice(&locked);
        }
        let args = vec![
            "flip".into(),
            settings.passes.to_string(),
            bits64(settings.min_gain_fraction),
            bits64(settings.min_planar_cos),
            u8::from(use_locked).to_string(),
            sample_mode.to_string(),
        ];
        let expected = run_probe(&probe, &args, &input);
        let result = flip_edges_to_height(
            &soup,
            if use_parent { &parent } else { &[] },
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
        push_u32(&mut bytes, result.face_parent_id.len() as u32);
        for id in &result.face_parent_id {
            push_i32(&mut bytes, *id);
        }
        push_u32(&mut bytes, result.flipped as u32);
        assert_eq!(bytes, expected, "flip {settings:?}");
    }
}
