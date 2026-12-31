use super::common::*;

#[test]
fn regularize_matches_probe() {
    let Some(probe) = probe() else {
        return;
    };
    let (mesh, _) = fixture();
    let soup = to_soup(&mesh, &[]);
    let weighted = to_soup(&mesh, &[0, 1, 0, 1, 1]);
    let parents = vec![0, 1, 2, 3, 4];
    let cases: Vec<(f64, RegularizeOptions, bool, bool)> = vec![
        (8.0, RegularizeOptions::default(), false, false),
        (8.0, RegularizeOptions::default(), true, false),
        (8.0, RegularizeOptions::default(), true, true),
        (
            20.0,
            RegularizeOptions {
                maxrounds: 3,
                preserve_excluded: true,
                ..RegularizeOptions::default()
            },
            true,
            false,
        ),
        (
            5.0,
            RegularizeOptions {
                aspect_threshold: 2.0,
                slack: 2.0,
                aggressive_slack: 5.0,
                extreme_sliver_aspect: 4.0,
                maxrounds: 2,
                preserve_excluded: true,
                ..RegularizeOptions::default()
            },
            true,
            true,
        ),
        (
            3.0,
            RegularizeOptions {
                slack: 1.0,
                aggressive_slack: 2.0,
                maxrounds: 1,
                preserve_excluded: true,
                ..RegularizeOptions::default()
            },
            true,
            true,
        ),
    ];
    for (max_edge, options, with_parent, weighted_soup) in cases {
        let input_soup = if weighted_soup { &weighted } else { &soup };
        let parent: &[i32] = if with_parent { &parents } else { &[] };
        let mut input = soup_bytes(input_soup);
        push_u32(&mut input, parent.len() as u32);
        for id in parent {
            push_i32(&mut input, *id);
        }
        let args = vec![
            "regularize".into(),
            bits64(max_edge),
            bits64(options.aspect_threshold),
            bits64(options.slack),
            bits64(options.aggressive_slack),
            bits64(options.extreme_sliver_aspect),
            bits64(options.max_normal_delta_cos),
            bits64(options.aggressive_normal_delta_cos),
            bits64(options.sharp_edge_cos),
            options.maxrounds.to_string(),
            u8::from(options.preserve_excluded).to_string(),
        ];
        let expected = run_probe(&probe, &args, &input);
        let result = regularize_mesh(input_soup, parent, max_edge, &options);
        let mut bytes = soup_bytes(&result.geometry);
        push_u32(&mut bytes, result.face_parent_id.len() as u32);
        for id in &result.face_parent_id {
            push_i32(&mut bytes, *id);
        }
        push_u32(&mut bytes, result.collapse_count as u32);
        let stats = &result.reject_stats;
        for value in [
            stats.frozen,
            stats.wing_count,
            stats.link_condition,
            stats.edge_cap,
            stats.normal_change,
            stats.degenerate,
            stats.folded_apex,
        ] {
            push_u32(&mut bytes, value as u32);
        }
        assert_eq!(bytes, expected, "regularize {max_edge} {options:?}");
    }
}
