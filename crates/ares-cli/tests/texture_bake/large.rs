use super::common::*;

fn torus_soup() -> TriSoup {
    const NU: usize = 96;
    const NV: usize = 48;
    let (big_r, small_r) = (20.0f64, 6.0f64);
    let mut points = Vec::with_capacity(NU * NV);
    for i in 0..NU {
        let u = 2.0 * std::f64::consts::PI * i as f64 / NU as f64;
        for j in 0..NV {
            let v = 2.0 * std::f64::consts::PI * j as f64 / NV as f64;
            let radius = big_r + small_r * v.cos();
            points.push([
                (radius * u.cos()) as f32,
                (radius * u.sin()) as f32,
                (small_r * v.sin()) as f32,
            ]);
        }
    }
    let mut pos = Vec::with_capacity(NU * NV * 6);
    for i in 0..NU {
        for j in 0..NV {
            let a = i * NV + j;
            let b = ((i + 1) % NU) * NV + j;
            let c = i * NV + (j + 1) % NV;
            let d = ((i + 1) % NU) * NV + (j + 1) % NV;
            for t in [[a, b, c], [b, d, c]] {
                pos.extend(t.map(|vertex| points[vertex]));
            }
        }
    }
    TriSoup {
        nrm: vec![[0.0; 3]; pos.len()],
        pos,
        exclude_weight: Vec::new(),
    }
}

pub fn box_soup() -> TriSoup {
    const W: f64 = 40.0;
    const D: f64 = 30.0;
    const H: f64 = 8.0;
    let mut pos = Vec::new();
    let mut push = |tri: [[f32; 3]; 3]| pos.extend_from_slice(&tri);
    for i in 0..60 {
        let x0 = W * i as f64 / 60.0;
        let x1 = W * (i + 1) as f64 / 60.0;
        for j in 0..45 {
            let y0 = D * j as f64 / 45.0;
            let y1 = D * (j + 1) as f64 / 45.0;
            let a = [x0 as f32, y0 as f32, H as f32];
            let b = [x1 as f32, y0 as f32, H as f32];
            let c = [x0 as f32, y1 as f32, H as f32];
            let d = [x1 as f32, y1 as f32, H as f32];
            push([a, b, c]);
            push([b, d, c]);
        }
    }
    let bottom = [
        [0.0f32, 0.0, 0.0],
        [W as f32, 0.0, 0.0],
        [W as f32, D as f32, 0.0],
        [0.0, D as f32, 0.0],
    ];
    let top = [
        [0.0f32, 0.0, H as f32],
        [W as f32, 0.0, H as f32],
        [W as f32, D as f32, H as f32],
        [0.0, D as f32, H as f32],
    ];
    push([bottom[0], bottom[2], bottom[1]]);
    push([bottom[0], bottom[3], bottom[2]]);
    for k in 0..4 {
        let k2 = (k + 1) % 4;
        push([bottom[k], bottom[k2], top[k2]]);
        push([bottom[k], top[k2], top[k]]);
    }
    TriSoup {
        nrm: vec![[0.0; 3]; pos.len()],
        pos,
        exclude_weight: Vec::new(),
    }
}

fn cone_soup() -> TriSoup {
    const N: usize = 200;
    const R: f64 = 10.0;
    const H: f64 = 15.0;
    let tip = [0.0f32, 0.0, H as f32];
    let base: Vec<[f32; 3]> = (0..N)
        .map(|i| {
            let a = 2.0 * std::f64::consts::PI * i as f64 / N as f64;
            [(R * a.cos()) as f32, (R * a.sin()) as f32, 0.0]
        })
        .collect();
    let mut pos = Vec::new();
    for i in 0..N {
        pos.extend_from_slice(&[tip, base[i], base[(i + 1) % N]]);
    }
    for i in 1..N - 1 {
        pos.extend_from_slice(&[base[0], base[i], base[i + 1]]);
    }
    TriSoup {
        nrm: vec![[0.0; 3]; pos.len()],
        pos,
        exclude_weight: Vec::new(),
    }
}

fn check_large_stages(probe: &Path, base: &TriSoup, refine: f64, bounds: DisplaceBounds) {
    let input = soup_bytes(base);
    let args = vec![
        "subdivide".into(),
        bits64(refine),
        "0".into(),
        "0".into(),
        "16000000".into(),
        "0".into(),
        "0".into(),
    ];
    let expected = run_probe(probe, &args, &input);
    let sub = subdivide(
        base,
        SubdivideRequest {
            max_edge_length: refine,
            safety_cap: 16_000_000,
            ..SubdivideRequest::default()
        },
    );
    assert!(
        sub.geometry.pos.len() / 3 >= 200_000,
        "{}",
        sub.geometry.pos.len() / 3
    );
    assert!(
        sub.geometry.pos.len() / 3 <= 400_000,
        "{}",
        sub.geometry.pos.len() / 3
    );
    assert_eq!(subdivide_result_bytes(&sub), expected, "large subdivide");
    let refined = sub.geometry;

    let input = soup_bytes(&refined);
    let args = vec![
        "regularize".into(),
        bits64(refine),
        bits64(RegularizeOptions::default().aspect_threshold),
        bits64(RegularizeOptions::default().slack),
        bits64(RegularizeOptions::default().aggressive_slack),
        bits64(RegularizeOptions::default().extreme_sliver_aspect),
        bits64(RegularizeOptions::default().max_normal_delta_cos),
        bits64(RegularizeOptions::default().aggressive_normal_delta_cos),
        bits64(RegularizeOptions::default().sharp_edge_cos),
        RegularizeOptions::default().maxrounds.to_string(),
        "0".into(),
    ];
    let expected = run_probe(probe, &args, &input);
    let reg = regularize_mesh(&refined, &[], refine, &RegularizeOptions::default());
    assert_eq!(regularize_result_bytes(&reg), expected, "large regularize");

    let relocate_settings = RelocateSettings::default();
    let args = vec![
        "relocate".into(),
        relocate_settings.iterations.to_string(),
        bits64(relocate_settings.max_move_fraction),
        bits64(relocate_settings.min_gradient_fraction),
        bits64(relocate_settings.contour_level),
        bits64(relocate_settings.gradient_step_fraction),
        "0".into(),
        "0".into(),
    ];
    let expected = run_probe(probe, &args, &input);
    let rel = relocate_to_contours(&refined, probe_sample, &relocate_settings, &[]);
    let mut bytes = soup_bytes(&rel.geometry);
    push_u32(&mut bytes, rel.moved as u32);
    push_u32(&mut bytes, rel.rejected as u32);
    assert_eq!(bytes, expected, "large relocate");

    let flip_settings = FlipSettings::default();
    let mut flip_input = input.clone();
    push_u32(&mut flip_input, 0);
    let args = vec![
        "flip".into(),
        flip_settings.passes.to_string(),
        bits64(flip_settings.min_gain_fraction),
        bits64(flip_settings.min_planar_cos),
        "0".into(),
        "0".into(),
    ];
    let expected = run_probe(probe, &args, &flip_input);
    let fl = flip_edges_to_height(&refined, &[], probe_sample, &flip_settings, &[]);
    let mut bytes = soup_bytes(&fl.geometry);
    push_u32(&mut bytes, fl.face_parent_id.len() as u32);
    for id in &fl.face_parent_id {
        push_i32(&mut bytes, *id);
    }
    push_u32(&mut bytes, fl.flipped as u32);
    assert_eq!(bytes, expected, "large flip");

    let displace_settings = DisplaceSettings::default();
    let args = vec![
        "displace".into(),
        bits(displace_settings.amplitude),
        u8::from(displace_settings.symmetric).to_string(),
        bits(displace_settings.bottom_angle_limit),
        bits(displace_settings.top_angle_limit),
        u8::from(displace_settings.no_downward_z).to_string(),
        bits(displace_settings.boundary_falloff),
        displace_settings.blend_normal_smoothing.to_string(),
        bits(bounds.min[2]),
        "0".into(),
        "0".into(),
    ];
    let expected = run_probe(probe, &args, &input);
    let disp = apply_displacement(&refined, probe_sample, &displace_settings, &bounds);
    assert_eq!(soup_bytes(&disp), expected, "large displace");

    let harvest_tol = (refine / 32.0).clamp(0.005, 0.05);
    let decimate_args = vec![
        "decimate".into(),
        "50000".into(),
        "1".into(),
        bits64(harvest_tol),
        "0".into(),
        "0".into(),
        "0".into(),
    ];
    let expected = run_probe(probe, &decimate_args, &input);
    let dec = decimate(
        &refined,
        DecimateRequest {
            target_triangles: 50_000,
            harvest_flat: true,
            harvest_tol,
            ..DecimateRequest::default()
        },
    );
    let mut bytes = soup_bytes(&dec.geometry);
    push_u32(&mut bytes, dec.face_color.len() as u32);
    push_u32(&mut bytes, u32::from(dec.locked_over_budget));
    push_u32(&mut bytes, u32::from(dec.target_cost_detail));
    assert_eq!(bytes, expected, "large decimate");
    let decimated = dec.geometry;

    let repair_input = soup_bytes(&decimated);
    let args = vec![
        "repair".into(),
        bits64(RepairOptions::default().weld_quant),
        bits64(RepairOptions::default().on_seg_tol),
        RepairOptions::default().max_iters.to_string(),
        "0".into(),
    ];
    let expected = run_probe(probe, &args, &repair_input);
    let repaired = resolve_t_junctions(&decimated, &RepairOptions::default(), None);
    let mut bytes = soup_bytes(&repaired);
    push_u32(&mut bytes, 0);
    assert_eq!(bytes, expected, "large repair");

    for (mode, max_triangles) in [
        (PipelineMode::Bake, 750_000),
        (PipelineMode::Export, 750_000),
        (PipelineMode::Export, 50_000),
    ] {
        let settings = PipelineSettings {
            refine_length: refine,
            regularize: false,
            displace: DisplaceSettings {
                amplitude: 1.0,
                bottom_angle_limit: 0.0,
                top_angle_limit: 0.0,
                blend_normal_smoothing: 32,
                ..DisplaceSettings::default()
            },
            max_triangles,
            harvest_flat: true,
            harvest_tol,
            preserve_untextured: true,
            clamp_below_plate: true,
            bottom_snap_tol: 0.1,
            ..PipelineSettings::default()
        };
        let mut pipe_input = soup_bytes(base);
        pipe_input.extend_from_slice(&pipeline_params(mode, &settings, &bounds));
        let expected = run_probe(probe, &["pipeline".into(), "0".into()], &pipe_input);
        let request = PipelineRequest {
            settings: &settings,
            bounds: &bounds,
            mode,
            face_excluded: &[],
            on_progress: None,
            color_sample: None,
        };
        let result = run_pipeline(base, probe_sample, request);
        assert_eq!(
            pipeline_result_bytes(&result),
            expected,
            "large pipeline mode={mode:?} budget={max_triangles}"
        );
    }
}

#[test]
fn large_torus_stages_match_probe() {
    let Some(probe) = probe() else {
        return;
    };
    check_large_stages(
        &probe,
        &torus_soup(),
        0.3,
        DisplaceBounds {
            min: [0.0, 0.0, -6.0],
            max: [0.0, 0.0, 6.0],
        },
    );
}

#[test]
fn large_box_stages_match_probe() {
    let Some(probe) = probe() else {
        return;
    };
    check_large_stages(
        &probe,
        &box_soup(),
        0.25,
        DisplaceBounds {
            min: [0.0, 0.0, 0.0],
            max: [0.0, 0.0, 8.0],
        },
    );
}

#[test]
fn large_cone_stages_match_probe() {
    let Some(probe) = probe() else {
        return;
    };
    check_large_stages(
        &probe,
        &cone_soup(),
        0.4,
        DisplaceBounds {
            min: [0.0, 0.0, 0.0],
            max: [0.0, 0.0, 15.0],
        },
    );
}
