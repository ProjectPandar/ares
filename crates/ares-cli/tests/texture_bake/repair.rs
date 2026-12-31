use super::common::*;

#[test]
fn repair_matches_probe() {
    let Some(probe) = probe() else {
        return;
    };
    let grid = grid_soup(3);
    let t_junction = TriSoup {
        pos: vec![
            [0.0, 0.0, 0.0],
            [10.0, 0.0, 0.0],
            [0.0, 10.0, 0.0],
            [5.0, 0.0, 0.0],
            [10.0, 0.0, 0.0],
            [5.0, 5.0, 0.0],
            [5.0, 5.0, 0.0],
            [6.0, 5.0, 0.0],
            [5.0, 6.0, 0.0],
        ],
        nrm: vec![[0.0, 0.0, 0.0]; 9],
        exclude_weight: Vec::new(),
    };
    let soups = [&grid, &t_junction];
    for soup in soups {
        for quant in [WELD_GRID_EXPORT, WELD_GRID_GEOMETRY] {
            let input = soup_bytes(soup);
            let expected = run_probe(&probe, &["defects".into(), bits64(quant)], &input);
            let actual = count_edge_defects(soup, quant);
            let mut bytes = Vec::new();
            push_u32(&mut bytes, actual.open as u32);
            push_u32(&mut bytes, actual.non_manifold as u32);
            push_u32(&mut bytes, actual.triangles as u32);
            assert_eq!(bytes, expected, "defects");
            let expected = run_probe(&probe, &["slivers".into()], &input);
            let mut bytes = Vec::new();
            push_u32(&mut bytes, count_area_slivers(soup) as u32);
            assert_eq!(bytes, expected, "slivers");
        }
        for color_present in [false, true] {
            let colors: Vec<i32> = (0..soup.pos.len() / 3)
                .map(|t| if t % 2 == 0 { 3 } else { 7 })
                .collect();
            let input = repair_input(soup, &colors, color_present);
            for max_iters in [0, 1, 4] {
                let options = RepairOptions {
                    max_iters,
                    ..RepairOptions::default()
                };
                let args = vec![
                    "repair".into(),
                    bits64(options.weld_quant),
                    bits64(options.on_seg_tol),
                    options.max_iters.to_string(),
                    u8::from(color_present).to_string(),
                ];
                let expected = run_probe(&probe, &args, &input);
                let mut actual_colors = colors.clone();
                let color_arg = color_present.then_some(&mut actual_colors);
                let result = resolve_t_junctions(soup, &options, color_arg);
                let mut bytes = soup_bytes(&result);
                append_repair_colors(&mut bytes, &actual_colors, color_present);
                assert_eq!(
                    bytes, expected,
                    "repair color={color_present} iters={max_iters}"
                );
            }
        }
    }
}
