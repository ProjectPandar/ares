use std::path::PathBuf;

use ares_core::Transform3d;
use serde_json::{Value, json};

#[derive(Clone)]
pub(super) struct CaseMesh {
    pub(super) vertices: Vec<[f32; 3]>,
    pub(super) triangles: Vec<[u32; 3]>,
    pub(super) transform: Transform3d,
    pub(super) density: f64,
    pub(super) json: Value,
}

pub(super) struct Instance {
    pub(super) solid: usize,
    pub(super) transform: Transform3d,
    pub(super) plate: i64,
}

pub(super) struct Case {
    pub(super) name: String,
    pub(super) solids: Vec<CaseMesh>,
    pub(super) negatives: Vec<CaseMesh>,
    pub(super) instances: Vec<Instance>,
    pub(super) slabs: usize,
}

pub(super) fn row_major(transform: Transform3d) -> [f64; 16] {
    let c = transform.to_column_major();
    [
        c[0], c[4], c[8], c[12], c[1], c[5], c[9], c[13], c[2], c[6], c[10], c[14], c[3], c[7],
        c[11], c[15],
    ]
}

fn box_mesh(lo: [f32; 3], hi: [f32; 3]) -> (Vec<[f32; 3]>, Vec<[u32; 3]>, Value) {
    let mut vertices = Vec::with_capacity(8);
    for i in 0..8 {
        vertices.push([
            if i & 1 == 0 { lo[0] } else { hi[0] },
            if i & 2 == 0 { lo[1] } else { hi[1] },
            if i & 4 == 0 { lo[2] } else { hi[2] },
        ]);
    }
    let faces: Vec<[u32; 3]> = [
        [0, 2, 1],
        [1, 2, 3],
        [4, 5, 6],
        [5, 7, 6],
        [0, 1, 4],
        [1, 5, 4],
        [2, 6, 3],
        [3, 6, 7],
        [0, 4, 2],
        [2, 4, 6],
        [1, 3, 5],
        [3, 7, 5],
    ]
    .to_vec();
    let json = json!({"min": lo, "max": hi});
    (vertices, faces, json)
}

fn make_mesh(
    mesh: Value,
    vertices: Vec<[f32; 3]>,
    triangles: Vec<[u32; 3]>,
    transform: Transform3d,
    density: f64,
) -> CaseMesh {
    CaseMesh {
        vertices,
        triangles,
        transform,
        density,
        json: mesh,
    }
}

fn box_case_mesh(lo: [f32; 3], hi: [f32; 3], transform: Transform3d, density: f64) -> CaseMesh {
    let (vertices, triangles, mesh) = box_mesh(lo, hi);
    make_mesh(mesh, vertices, triangles, transform, density)
}

fn real_model(path: &str) -> (Vec<CaseMesh>, Vec<CaseMesh>) {
    let repository = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let bytes = std::fs::read(repository.join(path)).unwrap();
    let project = ares_core::load_project(&bytes).unwrap();
    let mut solids = Vec::new();
    let mut negatives = Vec::new();
    for object in project.objects() {
        for volume in object.volumes() {
            let negative = volume.volume_type() == ares_core::ProjectVolumeType::NegativeVolume;
            if !negative && volume.volume_type() != ares_core::ProjectVolumeType::ModelPart {
                continue;
            }
            let vertices: Vec<[f32; 3]> = volume
                .mesh()
                .vertices()
                .iter()
                .map(|p| [p.x as f32, p.y as f32, p.z as f32])
                .collect();
            let triangles = volume.mesh().triangles().to_vec();
            let mesh = json!({"vertices": vertices, "triangles": triangles});
            let density = 1.24;
            let entry = make_mesh(mesh, vertices, triangles, volume.transform(), density);
            if negative {
                negatives.push(entry)
            } else {
                solids.push(entry)
            }
        }
    }
    (solids, negatives)
}

pub(super) fn cases() -> Vec<Case> {
    let mut cases = Vec::with_capacity(13);
    cases.push(Case {
        name: "one_part".into(),
        solids: vec![box_case_mesh(
            [-5., 0., 0.],
            [5., 10., 20.],
            Transform3d::IDENTITY,
            1.25,
        )],
        negatives: Vec::new(),
        instances: Vec::new(),
        slabs: 500,
    });
    cases.push(Case {
        name: "two_touching_parts".into(),
        solids: vec![
            box_case_mesh([0., 0., 0.], [10., 10., 10.], Transform3d::IDENTITY, 1.0),
            box_case_mesh([10., 0., 0.], [20., 10., 10.], Transform3d::IDENTITY, 2.0),
        ],
        negatives: Vec::new(),
        instances: Vec::new(),
        slabs: 500,
    });
    cases.push(Case {
        name: "two_separate_parts".into(),
        solids: vec![
            box_case_mesh([0., 0., 0.], [10., 10., 10.], Transform3d::IDENTITY, 1.0),
            box_case_mesh([12., 0., 0.], [22., 10., 10.], Transform3d::IDENTITY, 2.0),
        ],
        negatives: Vec::new(),
        instances: Vec::new(),
        slabs: 500,
    });
    cases.push(Case {
        name: "overlap_different_densities".into(),
        solids: vec![
            box_case_mesh([0., 0., 0.], [10., 10., 10.], Transform3d::IDENTITY, 1.0),
            box_case_mesh([5., 0., 0.], [15., 10., 10.], Transform3d::IDENTITY, 2.0),
        ],
        negatives: Vec::new(),
        instances: Vec::new(),
        slabs: 500,
    });
    cases.push(Case {
        name: "negative_cuts_part".into(),
        solids: vec![box_case_mesh(
            [0., 0., 0.],
            [20., 10., 10.],
            Transform3d::IDENTITY,
            1.3,
        )],
        negatives: vec![box_case_mesh(
            [8., -1., -1.],
            [12., 11., 11.],
            Transform3d::IDENTITY,
            0.,
        )],
        instances: Vec::new(),
        slabs: 500,
    });
    let mirrored = Transform3d::parse_3mf("-2 0 0 0 1.5 0 0 0 0.5 3 4 5").unwrap();
    cases.push(Case {
        name: "mirrored_scaled_instance".into(),
        solids: vec![box_case_mesh(
            [0., 0., 0.],
            [4., 6., 8.],
            Transform3d::IDENTITY,
            1.4,
        )],
        negatives: Vec::new(),
        instances: vec![Instance {
            solid: 0,
            transform: mirrored,
            plate: 0,
        }],
        slabs: 500,
    });
    let shifted = Transform3d::parse_3mf("1 0 0 0 1 0 0 0 1 50 0 0").unwrap();
    cases.push(Case {
        name: "two_plates".into(),
        solids: vec![
            box_case_mesh([0., 0., 0.], [10., 10., 10.], Transform3d::IDENTITY, 1.0),
            box_case_mesh([-5., -5., 0.], [5., 5., 20.], Transform3d::IDENTITY, 1.5),
        ],
        negatives: Vec::new(),
        instances: vec![
            Instance {
                solid: 0,
                transform: Transform3d::IDENTITY,
                plate: 0,
            },
            Instance {
                solid: 0,
                transform: shifted,
                plate: 1,
            },
        ],
        slabs: 500,
    });
    let mirror_x = Transform3d::parse_3mf("-1 0 0 0 1 0 0 0 1 30 0 0").unwrap();
    cases.push(Case {
        name: "mirrored_assembly_part".into(),
        solids: vec![
            box_case_mesh([0., 0., 0.], [10., 10., 10.], Transform3d::IDENTITY, 1.0),
            box_case_mesh([20., 0., 0.], [30., 10., 10.], mirror_x, 1.5),
        ],
        negatives: Vec::new(),
        instances: Vec::new(),
        slabs: 500,
    });
    let rotated =
        Transform3d::parse_3mf("0.8660254037844387 0.5 0 -0.5 0.8660254037844387 0 0 0 1 12 7 3")
            .unwrap();
    cases.push(Case {
        name: "rotated_part".into(),
        solids: vec![box_case_mesh([0., 0., 0.], [10., 20., 5.], rotated, 1.2)],
        negatives: Vec::new(),
        instances: vec![Instance {
            solid: 0,
            transform: rotated,
            plate: 0,
        }],
        slabs: 500,
    });
    let (cube_solids, cube_negatives) =
        real_model("tests/parity/mesh-edge-pairing/cube-control.3mf");
    let (overhang_solids, overhang_negatives) =
        real_model("tests/parity/planar-auto-brim-support/auto-grid.3mf");
    for (name, solids, negatives, slabs) in [
        (
            "real_cube_500",
            cube_solids.clone(),
            cube_negatives.clone(),
            500,
        ),
        (
            "real_overhang_500",
            overhang_solids.clone(),
            overhang_negatives.clone(),
            500,
        ),
        ("real_cube_100", cube_solids, cube_negatives, 100),
        (
            "real_overhang_100",
            overhang_solids,
            overhang_negatives,
            100,
        ),
    ] {
        cases.push(Case {
            name: name.into(),
            solids,
            negatives,
            instances: Vec::new(),
            slabs,
        });
    }
    cases
}
