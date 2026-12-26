#![allow(unused_imports)]
use crate::BvError;
use crate::builder::Builder;
use crate::diagram::Diagram;
use crate::geometry::{Line, Point};

#[test]
fn sort_1() {
    type I = i32;

    let coord = |x, y| Point { x, y };

    let _v = [coord(10, 11), coord(0, 100), coord(10, 11), coord(0, 100)];

    let vb = Builder::<I>::default();
    assert!(vb.site_events_.is_empty());
    let mut vb = vb.with_vertices(_v.iter()).expect("sort_1");
    assert_eq!(vb.site_events_.len(), 4);
    {
        // emulating construct()

        let site_event_iterator_ = vb.init_sites_queue();
        assert_eq!(site_event_iterator_, 0);
        assert_eq!(vb.site_events_.len(), 2);
        let s0 = vb.site_events_.first().expect("sort_1");
        let s1 = vb.site_events_.get(1).expect("sort_1");
        assert!(s0.point0().x == 0 && s0.point0().y == 100);
        assert!(s0.point1().x == 0 && s0.point1().y == 100);
        assert!(s1.point0().x == 10 && s1.point0().y == 11);
        assert!(s1.point1().x == 10 && s1.point1().y == 11);
        //vb.init_beach_line(&mut site_event_iterator_, &mut output);
    }
}

#[test]
fn zero_length_segment_emits_three_boost_site_events() {
    use crate::diagram::ColorBits;

    let degenerate = Line::new(Point { x: 100_i64, y: 200 }, Point { x: 100, y: 200 });
    let vb = Builder::<i64>::default()
        .with_segments([degenerate])
        .expect("with_segments");
    assert_eq!(vb.site_events_.len(), 3);
    assert!(vb.site_events_.iter().all(|event| !event.is_segment()));
    let categories: Vec<_> = vb
        .site_events_
        .iter()
        .map(|event| event.source_category().0)
        .collect();
    assert_eq!(
        categories,
        vec![
            ColorBits::SEGMENT_START_POINT__BIT.0,
            ColorBits::SEGMENT_END_POINT__BIT.0,
            ColorBits::REVERSE_SEGMENT.0,
        ]
    );
}

#[test]
fn zero_length_contour_segment_matches_boost_introsort_survivor() {
    use crate::diagram::SourceCategory;

    // 30-segment painted contour rotated by PI/6 where segment 14 is zero-length
    // (916690, -834762) -> (916690, -834762) between segment 13 and segment 15.
    let vertices: [(i64, i64); 30] = [
        (11376621, -6188266),
        (11376621, -5948492),
        (11376621, 1792351),
        (11202338, 1832104),
        (8778430, 2261719),
        (8067767, 2359169),
        (6088853, 2630532),
        (4633194, 2781525),
        (3175224, 2932759),
        (538888, 3129696),
        (453360, 1015909),
        (408514, -92436),
        (371982, -720963),
        (346248, -1163697),
        (376496, -1181270),
        (376496, -1181270),
        (582923, -1384796),
        (651964, -1591612),
        (583634, -1798408),
        (378991, -2001994),
        (294783, -2050984),
        (152815, -4496144),
        (85885, -5648898),
        (-4080, -7198381),
        (806902, -7207944),
        (1222925, -7212850),
        (1294016, -7213688),
        (9891970, -7315081),
        (10213578, -7318874),
        (10431313, -7107212),
    ];
    let angle = std::f64::consts::PI / 6.0;
    let (cos, sin) = (angle.cos(), angle.sin());
    let rotated: Vec<Point<i64>> = vertices
        .iter()
        .map(|&(x, y)| {
            let (xf, yf) = (x as f64, y as f64);
            Point {
                x: (cos * xf - sin * yf).round() as i64,
                y: (cos * yf + sin * xf).round() as i64,
            }
        })
        .collect();
    let segments: Vec<Line<i64>> = (0..rotated.len())
        .map(|i| Line::new(rotated[i], rotated[(i + 1) % rotated.len()]))
        .collect();

    let builder = Builder::<i64>::default()
        .with_segments(segments)
        .expect("with_segments");
    assert_eq!(builder.site_events_.len(), 90);
    let diagram: Diagram = builder.build().expect("build");
    assert_eq!(diagram.num_cells(), 58);
    assert_eq!(diagram.cells()[11].source_index().usize(), 13);
    assert_eq!(
        diagram.cells()[11].source_category(),
        SourceCategory::SegmentEnd
    );
    assert!(
        diagram
            .cells()
            .iter()
            .all(|cell| cell.source_category() != SourceCategory::SinglePoint)
    );
}
