use super::common::*;

#[test]
fn displacement_matches_probe() {
    let Some(probe) = probe() else {
        return;
    };
    let (mesh, _) = fixture();
    let soup = to_soup(&mesh, &[0, 1, 0, 1, 1]);
    let input = soup_bytes(&soup);
    let cases = [
        (DisplaceSettings::default(), DisplaceBounds::default(), 0),
        (
            DisplaceSettings {
                amplitude: 0.4,
                symmetric: true,
                bottom_angle_limit: 30.0,
                top_angle_limit: 30.0,
                no_downward_z: true,
                boundary_falloff: 0.0,
                blend_normal_smoothing: 0,
            },
            DisplaceBounds {
                min: [0.0, 0.0, 0.0],
                max: [10.0, 10.0, 10.0],
            },
            0,
        ),
        (
            DisplaceSettings {
                amplitude: 1.25,
                symmetric: true,
                bottom_angle_limit: 45.0,
                top_angle_limit: 20.0,
                no_downward_z: true,
                boundary_falloff: 4.0,
                blend_normal_smoothing: 3,
            },
            DisplaceBounds {
                min: [0.0, 0.0, -1.0],
                max: [10.0, 10.0, 10.0],
            },
            0,
        ),
        (
            DisplaceSettings {
                amplitude: 0.4,
                symmetric: false,
                bottom_angle_limit: 0.0,
                top_angle_limit: 0.0,
                no_downward_z: false,
                boundary_falloff: 0.0,
                blend_normal_smoothing: 2,
            },
            DisplaceBounds::default(),
            1,
        ),
    ];
    for (settings, bounds, sample_mode) in cases {
        let args = vec![
            "displace".into(),
            bits(settings.amplitude),
            u8::from(settings.symmetric).to_string(),
            bits(settings.bottom_angle_limit),
            bits(settings.top_angle_limit),
            u8::from(settings.no_downward_z).to_string(),
            bits(settings.boundary_falloff),
            settings.blend_normal_smoothing.to_string(),
            bits(bounds.min[2]),
            sample_mode.to_string(),
            "0".into(),
        ];
        let expected = run_probe(&probe, &args, &input);
        let actual = apply_displacement(
            &soup,
            |p, sn, bn| {
                if sample_mode == 1 {
                    0.5
                } else {
                    probe_sample(p, sn, bn)
                }
            },
            &settings,
            &bounds,
        );
        assert_eq!(soup_bytes(&actual), expected, "displace {settings:?}");
    }
}
