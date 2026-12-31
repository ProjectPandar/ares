use super::common::*;

#[test]
fn pipeline_matches_probe() {
    let Some(probe) = probe() else {
        return;
    };
    let soup = grid_soup(3);
    let nt = soup.pos.len() / 3;
    let excluded = (0..nt).map(|t| u8::from(t % 5 == 0)).collect::<Vec<_>>();
    struct Case {
        mode: PipelineMode,
        refine: f64,
        regularize: bool,
        relocate: bool,
        flip: bool,
        amplitude: f32,
        use_excluded: bool,
        max_triangles: usize,
        harvest_flat: bool,
        harvest_tol: f64,
        preserve: bool,
        clamp: bool,
        bottom_snap: f64,
        painted_mode: u32,
        within_mode: u32,
        color_mode: u32,
        sample_mode: u32,
        progress_mode: u32,
        safety_cap: i32,
    }
    let cases = [
        Case {
            mode: PipelineMode::Bake,
            refine: 5.0,
            regularize: true,
            relocate: false,
            flip: true,
            amplitude: 0.2,
            use_excluded: false,
            max_triangles: 750_000,
            harvest_flat: true,
            harvest_tol: 0.005,
            preserve: true,
            clamp: false,
            bottom_snap: 0.1,
            painted_mode: 0,
            within_mode: 0,
            color_mode: 0,
            sample_mode: 0,
            progress_mode: 0,
            safety_cap: 16_000_000,
        },
        Case {
            mode: PipelineMode::Bake,
            refine: 5.0,
            regularize: true,
            relocate: true,
            flip: true,
            amplitude: 0.3,
            use_excluded: true,
            max_triangles: 750_000,
            harvest_flat: true,
            harvest_tol: 0.005,
            preserve: true,
            clamp: true,
            bottom_snap: 0.2,
            painted_mode: 1,
            within_mode: 1,
            color_mode: 1,
            sample_mode: 0,
            progress_mode: 1,
            safety_cap: 16_000_000,
        },
        Case {
            mode: PipelineMode::Export,
            refine: 5.0,
            regularize: true,
            relocate: false,
            flip: true,
            amplitude: 0.2,
            use_excluded: false,
            max_triangles: 4,
            harvest_flat: true,
            harvest_tol: 0.005,
            preserve: true,
            clamp: false,
            bottom_snap: 0.1,
            painted_mode: 0,
            within_mode: 0,
            color_mode: 1,
            sample_mode: 0,
            progress_mode: 1,
            safety_cap: 16_000_000,
        },
        Case {
            mode: PipelineMode::Export,
            refine: 5.0,
            regularize: false,
            relocate: false,
            flip: false,
            amplitude: 0.0,
            use_excluded: true,
            max_triangles: 750_000,
            harvest_flat: true,
            harvest_tol: 0.005,
            preserve: true,
            clamp: false,
            bottom_snap: 0.0,
            painted_mode: 0,
            within_mode: 0,
            color_mode: 0,
            sample_mode: 1,
            progress_mode: 1,
            safety_cap: 16_000_000,
        },
        Case {
            mode: PipelineMode::Bake,
            refine: 5.0,
            regularize: true,
            relocate: false,
            flip: true,
            amplitude: 0.2,
            use_excluded: false,
            max_triangles: 750_000,
            harvest_flat: true,
            harvest_tol: 0.005,
            preserve: true,
            clamp: false,
            bottom_snap: 0.1,
            painted_mode: 0,
            within_mode: 0,
            color_mode: 0,
            sample_mode: 0,
            progress_mode: 2,
            safety_cap: 16_000_000,
        },
        Case {
            mode: PipelineMode::Bake,
            refine: 5.0,
            regularize: true,
            relocate: false,
            flip: true,
            amplitude: 0.2,
            use_excluded: false,
            max_triangles: 750_000,
            harvest_flat: true,
            harvest_tol: 0.005,
            preserve: true,
            clamp: false,
            bottom_snap: 0.1,
            painted_mode: 0,
            within_mode: 0,
            color_mode: 0,
            sample_mode: 0,
            progress_mode: 4,
            safety_cap: 16_000_000,
        },
        Case {
            mode: PipelineMode::Export,
            refine: 5.0,
            regularize: true,
            relocate: false,
            flip: true,
            amplitude: 0.2,
            use_excluded: false,
            max_triangles: 4,
            harvest_flat: true,
            harvest_tol: 0.005,
            preserve: true,
            clamp: false,
            bottom_snap: 0.1,
            painted_mode: 0,
            within_mode: 0,
            color_mode: 0,
            sample_mode: 0,
            progress_mode: 5,
            safety_cap: 16_000_000,
        },
        Case {
            mode: PipelineMode::Bake,
            refine: 5.0,
            regularize: false,
            relocate: false,
            flip: false,
            amplitude: 0.0,
            use_excluded: true,
            max_triangles: 750_000,
            harvest_flat: true,
            harvest_tol: 0.005,
            preserve: false,
            clamp: false,
            bottom_snap: 0.0,
            painted_mode: 2,
            within_mode: 2,
            color_mode: 2,
            sample_mode: 2,
            progress_mode: 1,
            safety_cap: 2,
        },
    ];
    for case in cases {
        let mut input = soup_bytes(&soup);
        if case.use_excluded {
            input.extend_from_slice(&excluded);
        }
        let settings = PipelineSettings {
            refine_length: case.refine,
            regularize: case.regularize,
            relocate: case.relocate,
            flip_edges: case.flip,
            displace: DisplaceSettings {
                amplitude: case.amplitude,
                ..DisplaceSettings::default()
            },
            max_triangles: case.max_triangles,
            harvest_flat: case.harvest_flat,
            harvest_tol: case.harvest_tol,
            preserve_untextured: case.preserve,
            clamp_below_plate: case.clamp,
            bottom_snap_tol: case.bottom_snap,
            safety_cap: case.safety_cap,
            painted: (case.painted_mode != 0).then(|| {
                let mode = case.painted_mode;
                Box::new(move |centroid: [f32; 3]| painted_value(mode, centroid))
                    as Box<dyn Fn([f32; 3]) -> bool>
            }),
            paint_within: (case.within_mode != 0).then(|| {
                let mode = case.within_mode;
                Box::new(move |p: &[f64; 3], r: f64| within_value(mode, p, r))
                    as Box<dyn Fn(&[f64; 3], f64) -> bool>
            }),
            ..PipelineSettings::default()
        };
        let bounds = DisplaceBounds {
            min: [0.0, 0.0, -1.0],
            max: [0.0, 0.0, 10.0],
        };
        let mut params = Vec::new();
        push_u32(&mut params, u32::from(case.mode == PipelineMode::Export));
        push_u64(&mut params, case.refine.to_bits());
        push_u32(&mut params, u32::from(case.regularize));
        push_u64(&mut params, 1.1f64.to_bits());
        push_u32(&mut params, u32::from(case.relocate));
        push_u32(&mut params, u32::from(case.flip));
        push_u32(&mut params, case.amplitude.to_bits());
        push_u32(&mut params, 0);
        push_u32(&mut params, settings.displace.bottom_angle_limit.to_bits());
        push_u32(&mut params, settings.displace.top_angle_limit.to_bits());
        push_u32(&mut params, u32::from(settings.displace.no_downward_z));
        push_u32(&mut params, settings.displace.boundary_falloff.to_bits());
        push_i32(&mut params, settings.displace.blend_normal_smoothing);
        push_u32(&mut params, bounds.min[2].to_bits());
        push_u32(&mut params, bounds.max[2].to_bits());
        push_u64(&mut params, case.max_triangles as u64);
        push_u32(&mut params, u32::from(case.harvest_flat));
        push_u64(&mut params, case.harvest_tol.to_bits());
        push_u32(&mut params, u32::from(case.preserve));
        push_u32(&mut params, u32::from(case.clamp));
        push_u64(&mut params, case.bottom_snap.to_bits());
        push_i32(&mut params, case.safety_cap);
        push_u32(&mut params, case.painted_mode);
        push_u32(&mut params, case.within_mode);
        push_u32(&mut params, case.color_mode);
        push_u32(&mut params, case.sample_mode);
        push_u32(&mut params, case.progress_mode);
        input.extend_from_slice(&params);
        let args = vec!["pipeline".into(), u8::from(case.use_excluded).to_string()];
        let expected = run_probe(&probe, &args, &input);
        let sample = |p: [f32; 3], sn: [f32; 3], bn: [f32; 3]| -> f32 {
            match case.sample_mode {
                1 => 0.5,
                2 => p[2] / 10.0,
                _ => probe_sample(p, sn, bn),
            }
        };
        let color_sample = |centroid: [f32; 3], _normal: [f32; 3]| -> i32 {
            color_value(case.color_mode, centroid)
        };
        let mut calls = 0;
        let mut progress = |stage: &str, fraction: f64| -> bool {
            calls += 1;
            match case.progress_mode {
                0 | 1 => true,
                2 => !(stage == "subdivide" && fraction > 0.0),
                3 => stage != "regularize",
                4 => stage != "align edges",
                5 => stage != "decimate",
                _ => calls < 3,
            }
        };
        let request = PipelineRequest {
            settings: &settings,
            bounds: &bounds,
            mode: case.mode,
            face_excluded: if case.use_excluded {
                excluded.as_slice()
            } else {
                &[]
            },
            on_progress: if case.progress_mode != 0 {
                Some(&mut progress)
            } else {
                None
            },
            color_sample: (case.color_mode != 0)
                .then_some(&color_sample as &ares_core::texture_bake::ColorSampleFn<'_>),
        };
        let result = run_pipeline(&soup, sample, request);
        let mut bytes = soup_bytes(&result.geometry);
        push_u32(&mut bytes, result.face_color.len() as u32);
        for c in &result.face_color {
            push_i32(&mut bytes, *c);
        }
        push_u32(&mut bytes, result.face_parent_id.len() as u32);
        for id in &result.face_parent_id {
            push_i32(&mut bytes, *id);
        }
        push_u32(&mut bytes, u32::from(result.safety_cap_hit));
        push_u32(&mut bytes, u32::from(result.locked_over_budget));
        push_u32(&mut bytes, result.collapse_count as u32);
        push_u32(&mut bytes, u32::from(result.canceled));
        push_u32(&mut bytes, result.triangles_refined as u32);
        push_u32(&mut bytes, result.triangles_budget as u32);
        push_u32(&mut bytes, u32::from(result.budget_limited));
        push_u32(&mut bytes, u32::from(result.simplified));
        assert_eq!(
            bytes,
            expected,
            "pipeline mode={:?} refine={} reg={} reloc={} flip={} excl={} painted={} within={} color={} sample={} progress={}",
            case.mode,
            case.refine,
            case.regularize,
            case.relocate,
            case.flip,
            case.use_excluded,
            case.painted_mode,
            case.within_mode,
            case.color_mode,
            case.sample_mode,
            case.progress_mode
        );
    }
}
