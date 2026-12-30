use ares_core::PlaterSession;

const MODIFIER: &[u8] =
    include_bytes!("../../../tests/parity/planar-cut/split-nonmodel-modifier.3mf");
const DROP: &[u8] = include_bytes!("../../../tests/parity/planar-cut/drop-parts.3mf");
const TWO: &[u8] = include_bytes!("../../../tests/parity/custom-gcode-overview/two-plates.3mf");

#[derive(Clone, Copy)]
enum Caps {
    Area(f64),
    One,
    Empty,
}

struct Row {
    name: &'static str,
    project: &'static str,
    plate: Option<usize>,
    add_plate: bool,
    translate: &'static [f64],
    delete_all: bool,
    normal: [f64; 3],
    ratio: f64,
    toolpath: Option<[[f64; 3]; 2]>,
    offset: Option<f64>,
    caps: Caps,
}

fn session_for(row: &Row) -> PlaterSession {
    let bytes = match row.project {
        "modifier" | "modifier-low" => MODIFIER,
        "drop" => DROP,
        _ => TWO,
    };
    let mut session = PlaterSession::load(bytes.to_vec()).unwrap();
    if row.project == "modifier-low" {
        session.set_auto_drop(&[0], false).unwrap();
        session.translate_instance(0, 0, [0.0, 0.0, -5.0]).unwrap();
    }
    if row.add_plate {
        session.add_plate().unwrap();
    }
    if let Some(plate) = row.plate {
        session.select_plate(plate).unwrap();
    }
    if !row.translate.is_empty() {
        session
            .translate_instance(1, 0, [row.translate[0], row.translate[1], row.translate[2]])
            .unwrap();
    }
    if row.delete_all {
        session.delete_all_objects().unwrap();
    }
    session
}

fn area_and_plane(points: &[f32], normal: [f64; 3], offset: f64) -> (f64, f64) {
    let mut area: f64 = 0.0;
    let mut worst: f64 = 0.0;
    for tri in points.chunks_exact(9) {
        let p = |i: usize| {
            [
                f64::from(tri[i]),
                f64::from(tri[i + 1]),
                f64::from(tri[i + 2]),
            ]
        };
        let (a, b, c) = (p(0), p(3), p(6));
        let e1 = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let e2 = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
        let cr = [
            e1[1] * e2[2] - e1[2] * e2[1],
            e1[2] * e2[0] - e1[0] * e2[2],
            e1[0] * e2[1] - e1[1] * e2[0],
        ];
        area += 0.5 * (cr[0] * cr[0] + cr[1] * cr[1] + cr[2] * cr[2]).sqrt();
        for q in [a, b, c] {
            let d = normal[0] * q[0] + normal[1] * q[1] + normal[2] * q[2] - (offset + 0.001);
            worst = worst.max(d.abs());
        }
    }
    (area, worst)
}

#[test]
fn section_caps_box_offsets_and_cap_counts() {
    let rows = [
        Row {
            name: "1a",
            project: "modifier",
            plate: None,
            add_plate: false,
            translate: &[],
            delete_all: false,
            normal: [1.0, 0.0, 0.0],
            ratio: 0.5,
            toolpath: None,
            offset: Some(85.0),
            caps: Caps::One,
        },
        Row {
            name: "1b",
            project: "modifier",
            plate: None,
            add_plate: false,
            translate: &[],
            delete_all: false,
            normal: [1.0, 0.0, 0.0],
            ratio: 0.25,
            toolpath: None,
            offset: Some(100.692355),
            caps: Caps::Area(144.0),
        },
        Row {
            name: "1e",
            project: "modifier-low",
            plate: None,
            add_plate: false,
            translate: &[],
            delete_all: false,
            normal: [1.0, 0.0, 0.0],
            ratio: 0.25,
            toolpath: None,
            offset: Some(100.692355),
            caps: Caps::Area(78.18),
        },
        Row {
            name: "1c",
            project: "modifier",
            plate: None,
            add_plate: false,
            translate: &[],
            delete_all: false,
            normal: [1.0, 0.0, 0.0],
            ratio: 0.1,
            toolpath: None,
            offset: Some(110.107768),
            caps: Caps::One,
        },
        Row {
            name: "1d",
            project: "modifier",
            plate: None,
            add_plate: false,
            translate: &[],
            delete_all: false,
            normal: [0.0, 0.0, 1.0],
            ratio: 0.25,
            toolpath: None,
            offset: Some(21.692355),
            caps: Caps::One,
        },
        Row {
            name: "2a",
            project: "drop",
            plate: None,
            add_plate: false,
            translate: &[],
            delete_all: false,
            normal: [0.0, 0.0, 1.0],
            ratio: 0.5,
            toolpath: None,
            offset: Some(25.0),
            caps: Caps::Area(400.0),
        },
        Row {
            name: "2b",
            project: "drop",
            plate: None,
            add_plate: false,
            translate: &[],
            delete_all: false,
            normal: [0.0, 0.0, 1.0],
            ratio: 0.25,
            toolpath: None,
            offset: Some(32.5),
            caps: Caps::One,
        },
        Row {
            name: "3a",
            project: "two",
            plate: Some(0),
            add_plate: false,
            translate: &[],
            delete_all: false,
            normal: [1.0, 0.0, 0.0],
            ratio: 0.25,
            toolpath: None,
            offset: Some(114.330127),
            caps: Caps::Area(100.0),
        },
        Row {
            name: "3b",
            project: "two",
            plate: Some(1),
            add_plate: false,
            translate: &[],
            delete_all: false,
            normal: [1.0, 0.0, 0.0],
            ratio: 0.25,
            toolpath: None,
            offset: Some(378.330127),
            caps: Caps::Area(100.0),
        },
        Row {
            name: "4a",
            project: "two",
            plate: Some(2),
            add_plate: true,
            translate: &[],
            delete_all: false,
            normal: [1.0, 0.0, 0.0],
            ratio: 0.5,
            toolpath: None,
            offset: Some(242.0),
            caps: Caps::One,
        },
        Row {
            name: "4b",
            project: "two",
            plate: Some(2),
            add_plate: true,
            translate: &[],
            delete_all: false,
            normal: [1.0, 0.0, 0.0],
            ratio: 0.02,
            toolpath: None,
            offset: Some(373.695066),
            caps: Caps::Area(100.0),
        },
        Row {
            name: "5a",
            project: "two",
            plate: Some(2),
            add_plate: true,
            translate: &[600.0, 0.0, 0.0],
            delete_all: false,
            normal: [1.0, 0.0, 0.0],
            ratio: 0.5,
            toolpath: None,
            offset: Some(542.0),
            caps: Caps::One,
        },
        Row {
            name: "5b",
            project: "two",
            plate: Some(2),
            add_plate: true,
            translate: &[900.0, 0.0, 0.0],
            delete_all: false,
            normal: [1.0, 0.0, 0.0],
            ratio: 0.5,
            toolpath: None,
            offset: Some(110.0),
            caps: Caps::Area(100.0),
        },
        Row {
            name: "6a",
            project: "two",
            plate: Some(2),
            add_plate: true,
            translate: &[],
            delete_all: true,
            normal: [1.0, 0.0, 0.0],
            ratio: 0.5,
            toolpath: None,
            offset: None,
            caps: Caps::Empty,
        },
        Row {
            name: "6b",
            project: "two",
            plate: Some(2),
            add_plate: true,
            translate: &[],
            delete_all: true,
            normal: [0.0, 1.0, 0.0],
            ratio: 0.25,
            toolpath: Some([[10.0, 20.0, 0.2], [30.0, 60.0, 20.2]]),
            offset: Some(52.247449),
            caps: Caps::One,
        },
    ];
    for row in rows {
        let mut session = session_for(&row);
        let out = session
            .section_caps(row.normal, row.ratio, row.toolpath)
            .unwrap();
        match (row.offset, row.caps) {
            (None, Caps::Empty) => {
                assert!(
                    out.is_empty(),
                    "{}: expected empty, got len {}",
                    row.name,
                    out.len()
                );
                println!("{} offset expected - got {}", row.name, "-");
            }
            (Some(expected), caps) => {
                assert!(!out.is_empty(), "{}: expected plane", row.name);
                let got = f64::from(out[0]);
                let tris = &out[1..];
                let (area, worst) = area_and_plane(tris, row.normal, got);
                println!(
                    "ROW {} offset expected {expected:.6} got {got:.6} area {area:.4} worst {worst:.6} nums {}",
                    row.name,
                    out.len()
                );
                assert!(
                    (got - expected).abs() < 0.0001,
                    "{}: expected offset {expected}, got {got}",
                    row.name
                );
                match caps {
                    Caps::One => assert!(
                        tris.is_empty(),
                        "{}: expected one number, got {} trailing",
                        row.name,
                        tris.len()
                    ),
                    Caps::Area(expected_area) => {
                        assert!(
                            (area - expected_area).abs() < 0.05,
                            "{}: expected area {expected_area}, got {area}",
                            row.name
                        );
                        assert!(worst < 0.0001, "{}: cap off plane by {worst}", row.name);
                    }
                    Caps::Empty => panic!("unreachable"),
                }
            }
            _ => panic!("bad row {}", row.name),
        }
    }
}

#[test]
fn section_pixels_plate_two_fixture() {
    let mut session =
        PlaterSession::load(include_bytes!("fixtures/section-pixels.3mf").to_vec()).unwrap();
    let out = session.section_caps([0.0, -1.0, 0.0], 0.5, None).unwrap();
    let max_x = out[1..].iter().step_by(3).fold(f32::MIN, |m, &v| m.max(v));
    assert!(max_x > 400.0, "max cap x {max_x}, len {}", out.len());
}
