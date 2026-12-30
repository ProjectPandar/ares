use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use ares_core::{
    CliModel, ConvexHull3d, ProjectVolumeType, convex_hull_3d, load_indexed_stl, load_project,
};
use sha2::{Digest, Sha256};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn orca_path(relative: &str) -> PathBuf {
    repo_root().join("OrcaSlicer").join(relative)
}

fn point_f32(point: &ares_core::Point3d) -> [f32; 3] {
    [point.x as f32, point.y as f32, point.z as f32]
}

fn parse_points(text: &str) -> Vec<[f32; 3]> {
    let mut tokens = text.split_ascii_whitespace();
    let count: usize = tokens.next().unwrap().parse().unwrap();
    (0..count)
        .map(|_| std::array::from_fn(|_| tokens.next().unwrap().parse().unwrap()))
        .collect()
}

fn read_drc(relative: &str, name: &str) -> Vec<[f32; 3]> {
    let bytes = std::fs::read(orca_path(relative)).unwrap();
    let CliModel::Drc(volume, _) = CliModel::drc(&bytes, name).unwrap() else {
        panic!("DRC did not load as a volume");
    };
    volume.mesh().vertices().iter().map(point_f32).collect()
}

fn read_3mf(relative: &str) -> Vec<[f32; 3]> {
    let bytes = std::fs::read(repo_root().join(relative)).unwrap();
    let project = load_project(bytes).unwrap();
    project
        .objects()
        .iter()
        .flat_map(|object| object.volumes())
        .filter(|volume| volume.volume_type() == ProjectVolumeType::ModelPart)
        .flat_map(|volume| volume.mesh().vertices())
        .map(point_f32)
        .collect()
}

fn read_obj(relative: &str) -> Vec<[f32; 3]> {
    std::fs::read_to_string(orca_path(relative))
        .unwrap()
        .lines()
        .filter_map(|line| {
            let mut fields = line.split_ascii_whitespace();
            if fields.next()? != "v" {
                return None;
            }
            Some(std::array::from_fn(|_| {
                fields.next().unwrap().parse().unwrap()
            }))
        })
        .collect()
}

fn table_meshes() -> Vec<(String, Vec<[f32; 3]>)> {
    let mut cases = vec![
        (
            "cube10".to_owned(),
            load_indexed_stl(include_bytes!("fixtures/qhull_golden/cube10.stl"))
                .unwrap()
                .vertices,
        ),
        ("frog-legs".to_owned(), read_obj("tests/data/frog_legs.obj")),
        (
            "benchy".to_owned(),
            read_drc("resources/handy_models/3DBenchy.drc", "3DBenchy.drc"),
        ),
        (
            "bunny".to_owned(),
            read_drc(
                "resources/handy_models/Stanford_Bunny.drc",
                "Stanford_Bunny.drc",
            ),
        ),
        (
            "orcacube".to_owned(),
            read_drc("resources/handy_models/OrcaCube_v2.drc", "OrcaCube_v2.drc"),
        ),
        (
            "object-too-small".to_owned(),
            read_3mf("tests/parity/cli-failure-reports/object-too-small.3mf"),
        ),
        (
            "orca-sliced".to_owned(),
            read_3mf("OrcaSlicer/resources/handy_models/OrcaSliced.3mf"),
        ),
    ];
    if let Some(path) = std::env::var_os("ARES_QHULL_BALL_STL") {
        cases.push((
            "ball".to_owned(),
            load_indexed_stl(std::fs::read(path).unwrap())
                .unwrap()
                .vertices,
        ));
    }
    cases
}

fn degenerate_cases() -> Vec<(String, Vec<[f32; 3]>)> {
    let mut cases: Vec<(String, Vec<[f32; 3]>)> = [
        ("empty", vec![]),
        ("one", vec![[0.0, 0.0, 0.0]]),
        (
            "three",
            vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
        ),
        (
            "coplanar-square",
            vec![
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [1.0, 1.0, 0.0],
                [0.0, 1.0, 0.0],
            ],
        ),
        (
            "collinear",
            vec![
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [2.0, 0.0, 0.0],
                [3.0, 0.0, 0.0],
            ],
        ),
        (
            "duplicate-tetra",
            vec![
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [0.0, 1.0, 0.0],
                [0.0, 0.0, 1.0],
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
            ],
        ),
        (
            "tetrahedron",
            vec![
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [0.0, 1.0, 0.0],
                [0.0, 0.0, 1.0],
            ],
        ),
        (
            "near-coplanar",
            vec![
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [0.0, 1.0, 0.0],
                [1.0, 1.0, 1.0e-6],
                [0.5, 0.5, 2.0e-6],
            ],
        ),
        (
            "nan",
            vec![
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [0.0, 1.0, 0.0],
                [0.0, 0.0, f32::NAN],
            ],
        ),
        (
            "infinite",
            vec![
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [0.0, 1.0, 0.0],
                [0.0, 0.0, f32::INFINITY],
            ],
        ),
        (
            "tiny",
            vec![
                [0.0, 0.0, 0.0],
                [1.0e-20, 0.0, 0.0],
                [0.0, 1.0e-20, 0.0],
                [0.0, 0.0, 1.0e-20],
            ],
        ),
        (
            "huge",
            vec![
                [0.0, 0.0, 0.0],
                [1.0e20, 0.0, 0.0],
                [0.0, 1.0e20, 0.0],
                [0.0, 0.0, 1.0e20],
            ],
        ),
        (
            "grid",
            (0..5)
                .flat_map(|x| (0..5).map(move |y| [x as f32, y as f32, 0.0]))
                .collect(),
        ),
    ]
    .into_iter()
    .map(|(name, points)| (name.to_owned(), points))
    .collect();
    for (name, source) in [
        (
            "qhull-duplicate",
            include_str!("fixtures/qhull_qt/duplicate-minimal.points"),
        ),
        (
            "qhull-mirror",
            include_str!("fixtures/qhull_qt/mirror-minimal.points"),
        ),
        ("qhull-7549", include_str!("fixtures/qhull_qt/7549.points")),
        (
            "qhull-11719",
            include_str!("fixtures/qhull_qt/11719.points"),
        ),
        (
            "qhull-14413",
            include_str!("fixtures/qhull_qt/14413.points"),
        ),
        (
            "qhull-15526",
            include_str!("fixtures/qhull_qt/15526.points"),
        ),
        (
            "qhull-18730",
            include_str!("fixtures/qhull_qt/18730.points"),
        ),
        (
            "qhull-19578",
            include_str!("fixtures/qhull_qt/19578.points"),
        ),
    ] {
        cases.push((name.to_owned(), parse_points(source)));
    }
    cases
}

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    fn coordinate(&mut self) -> f32 {
        let value = (self.next() % 400_001) as i64 - 200_000;
        (value as f64 / 997.0) as f32
    }
}

fn random_cases() -> Vec<(String, Vec<[f32; 3]>)> {
    (0..200)
        .map(|case| {
            let mut rng =
                Rng(0x51_7cc1_b727_220a ^ (case as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15));
            let count = 4 + (rng.next() % 61) as usize;
            let points = (0..count)
                .map(|index| {
                    let mut point = [rng.coordinate(), rng.coordinate(), rng.coordinate()];
                    if case % 11 == 0 {
                        point[2] = 0.0;
                    }
                    if case % 17 == 0 && index == 1 {
                        point = [0.0, 0.0, 0.0];
                    }
                    point
                })
                .collect();
            (format!("random-{case:03}"), points)
        })
        .collect()
}

fn digest(name: &str, points: &[[f32; 3]]) -> String {
    let Some(hull) = convex_hull_3d(points) else {
        return format!("{name}\tnone");
    };
    let (vertices, facets, normals) = hashes(&hull);
    format!(
        "{name}\t{}\t{}\t{vertices}\t{facets}\t{normals}",
        hull.vertices.len(),
        hull.facets.len()
    )
}

fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        write!(out, "{byte:02x}").unwrap();
    }
    out
}

fn hashes(hull: &ConvexHull3d) -> (String, String, String) {
    let mut vertices = Sha256::new();
    for point in &hull.vertices {
        for value in point {
            vertices.update(value.to_bits().to_le_bytes());
        }
    }
    let mut facets = Sha256::new();
    for facet in &hull.facets {
        for value in facet {
            facets.update(value.to_le_bytes());
        }
    }
    let mut normals = Sha256::new();
    for normal in &hull.normals {
        for value in normal {
            normals.update(value.to_bits().to_le_bytes());
        }
    }
    (
        hex(&vertices.finalize()[..]),
        hex(&facets.finalize()[..]),
        hex(&normals.finalize()[..]),
    )
}

fn all_cases() -> Vec<(String, Vec<[f32; 3]>)> {
    let mut cases = table_meshes();
    cases.extend(degenerate_cases());
    cases.extend(random_cases());
    cases
}

fn golden_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/qhull_golden/hashes.txt")
}

#[test]
fn stored_hulls_match() {
    let cases = all_cases();
    let path = golden_path();
    if std::env::var_os("ARES_QHULL_UPDATE_GOLDEN").is_some() {
        let mut output = String::new();
        for (name, points) in cases {
            output.push_str(&digest(&name, &points));
            output.push('\n');
        }
        std::fs::write(&path, &output).unwrap();
        return;
    }
    let expected = std::fs::read_to_string(&path).unwrap();
    let expected: std::collections::BTreeMap<String, String> = expected
        .lines()
        .map(|line| {
            let name = line.split('\t').next().unwrap().to_owned();
            (name, line.to_owned())
        })
        .collect();
    let ball_available = std::env::var_os("ARES_QHULL_BALL_STL").is_some();
    let mut seen = std::collections::BTreeSet::new();
    for (name, points) in cases {
        seen.insert(name.clone());
        let got = digest(&name, &points);
        let want = expected
            .get(&name)
            .unwrap_or_else(|| panic!("missing stored hull for {name}"));
        assert_eq!(&got, want, "hull changed for {name}");
    }
    for name in expected.keys() {
        if name == "ball" && !ball_available {
            continue;
        }
        assert!(seen.contains(name), "stored hull case {name} was not run");
    }
}
