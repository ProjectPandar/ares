use super::*;

struct Generator(u64);

impl Generator {
    fn new(seed: u64) -> Self {
        Self(seed)
    }

    fn next_u32(&mut self) -> u32 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 32) as u32
    }

    fn between(&mut self, low: i64, high: i64) -> i64 {
        let span = (high - low + 1) as u32;
        low + i64::from(self.next_u32() % span)
    }
}

fn make_slice(contour: &[(i64, i64)], hole: Option<&[(i64, i64)]>) -> ExPolygon {
    let contour = Polygon::new(
        contour
            .iter()
            .map(|&(x, y)| Point::new(x, y))
            .collect::<Vec<_>>(),
    );
    let holes = hole
        .map(|points| {
            vec![Polygon::new(
                points.iter().map(|&(x, y)| Point::new(x, y)).collect(),
            )]
        })
        .unwrap_or_default();
    ExPolygon::new(contour, holes)
}

fn brute_signed_distance(slices: &[ExPolygon], point: (f32, f32), scale: CoordinateScale) -> f32 {
    let scaled = Point::new(
        scale
            .checked_scale(f64::from(point.0))
            .expect("query X is scalable"),
        scale
            .checked_scale(f64::from(point.1))
            .expect("query Y is scalable"),
    );
    let inside = slices.iter().any(|slice| {
        slice.contour().contains(&scaled)
            && !slice.holes().iter().any(|hole| hole.contains(&scaled))
    });
    let mut segments = Vec::new();
    for slice in slices {
        for polygon in std::iter::once(slice.contour()).chain(slice.holes()) {
            let points = polygon.points();
            if points.is_empty() {
                continue;
            }
            for index in 0..points.len() {
                let start = points[index];
                let end = points[(index + 1) % points.len()];
                segments.push((
                    (
                        scale.unscale(start.x()) as f32,
                        scale.unscale(start.y()) as f32,
                    ),
                    (scale.unscale(end.x()) as f32, scale.unscale(end.y()) as f32),
                ));
            }
        }
    }
    let distance = segments
        .iter()
        .map(|&(start, end)| point_segment_distance(point, start, end))
        .reduce(f32::min)
        .unwrap_or(f32::INFINITY);
    if inside { -distance } else { distance }
}

fn assert_matches(
    index: &SliceDistanceIndex<'_>,
    slices: &[ExPolygon],
    point: (f32, f32),
    scale: CoordinateScale,
    label: &str,
) {
    let actual = index.signed_distance(point, scale);
    let expected = brute_signed_distance(slices, point, scale);
    if expected.is_nan() {
        assert!(actual.is_nan(), "{label}: expected NaN, got {actual:?}");
    } else {
        assert_eq!(
            actual.to_bits(),
            expected.to_bits(),
            "{label}: actual={actual:?} expected={expected:?}"
        );
    }
}

fn mm(scale: CoordinateScale, x: i64, y: i64) -> (f32, f32) {
    (scale.unscale(x) as f32, scale.unscale(y) as f32)
}

#[test]
fn slice_distance_pruning_matches_brute_force_on_generated_slices() {
    let scale = CoordinateScale::Normal;
    let mut generator = Generator::new(0x9e37_79b9_7f4a_7c15);

    for case in 0..24_i64 {
        let count = 5 + (case % 5) as usize;
        let mut contour = (0..count)
            .map(|_| {
                (
                    generator.between(-20_000_000, 40_000_000),
                    generator.between(-20_000_000, 40_000_000),
                )
            })
            .collect::<Vec<_>>();
        if case % 2 == 0 {
            let duplicate = contour[(case as usize) % contour.len()];
            contour.insert(1, duplicate);
        }
        let hole = (case % 3 == 0).then(|| {
            vec![
                (5_000_000, 5_000_000),
                (9_000_000, 5_000_000),
                (9_000_000, 9_000_000),
                (5_000_000, 9_000_000),
            ]
        });
        let slices = vec![make_slice(&contour, hole.as_deref())];
        let index = SliceDistanceIndex::new(&slices, scale);
        let min_x = contour.iter().map(|point| point.0).min().expect("nonempty");
        let max_x = contour.iter().map(|point| point.0).max().expect("nonempty");
        let min_y = contour.iter().map(|point| point.1).min().expect("nonempty");
        let max_y = contour.iter().map(|point| point.1).max().expect("nonempty");
        let mid_x = (min_x + max_x) / 2;
        let mid_y = (min_y + max_y) / 2;
        for vertex in &contour {
            assert_matches(
                &index,
                &slices,
                mm(scale, vertex.0, vertex.1),
                scale,
                "small vertex",
            );
        }
        for boundary in [
            (min_x, mid_y),
            (max_x, mid_y),
            (mid_x, min_y),
            (mid_x, max_y),
            (min_x, min_y),
            (max_x, max_y),
        ] {
            assert_matches(
                &index,
                &slices,
                mm(scale, boundary.0, boundary.1),
                scale,
                "small box boundary",
            );
        }
        for _ in 0..4 {
            assert_matches(
                &index,
                &slices,
                mm(
                    scale,
                    generator.between(min_x - 5_000_000, max_x + 5_000_000),
                    generator.between(min_y - 5_000_000, max_y + 5_000_000),
                ),
                scale,
                "small random",
            );
        }
        let first = contour[0];
        let second = contour[1];
        let mid = ((first.0 + second.0) / 2, (first.1 + second.1) / 2);
        assert_matches(
            &index,
            &slices,
            mm(scale, mid.0 + 1, mid.1 - 1),
            scale,
            "small near-tie",
        );
    }

    let large_base = 1_000_000_000_000_i64;
    for case in 0..16_i64 {
        let count = 6 + (case % 4) as usize;
        let mut contour = (0..count)
            .map(|_| {
                (
                    large_base + generator.between(-2_000_000, 2_000_000),
                    large_base + generator.between(-2_000_000, 2_000_000),
                )
            })
            .collect::<Vec<_>>();
        if case % 2 == 0 {
            let duplicate = contour[(case as usize) % contour.len()];
            contour.push(duplicate);
        }
        let slices = vec![make_slice(&contour, None)];
        let index = SliceDistanceIndex::new(&slices, scale);
        for vertex in &contour {
            assert_matches(
                &index,
                &slices,
                mm(scale, vertex.0, vertex.1),
                scale,
                "large vertex",
            );
        }
        for _ in 0..4 {
            let point = mm(
                scale,
                large_base + generator.between(-3_000_000, 3_000_000),
                large_base + generator.between(-3_000_000, 3_000_000),
            );
            assert_matches(&index, &slices, point, scale, "large random");
        }
    }

    // The long segment's rounded `end - start` moves its clamped closest point
    // outside its own box; its computed distance is 0 while the box lower bound
    // is sqrt(2). The second node must not be pruned after the 0.5 segment.
    let large = 100_000_000_000_000_i64;
    let twice_large = 200_000_000_000_000_i64;
    let crafted = vec![
        make_slice(&[(500_000, 0)], None),
        make_slice(&[(750_000, 100_000)], None),
        make_slice(&[(1_000_000, 200_000)], None),
        make_slice(&[(1_250_000, 300_000)], None),
        make_slice(
            &[(large, large), (1_000_000, 1_000_000), (large, large)],
            None,
        ),
        make_slice(&[(twice_large, twice_large)], None),
    ];
    let index = SliceDistanceIndex::new(&crafted, scale);
    assert_matches(&index, &crafted, (0.0, 0.0), scale, "large near-tie");
    assert_matches(&index, &crafted, (0.0, 1.0), scale, "large boundary");
}
