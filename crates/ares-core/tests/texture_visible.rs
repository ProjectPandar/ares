use std::io::{Cursor, Read, Write};
use std::path::PathBuf;
use std::process::Command;

use ares_core::{PaintTool, PlaterSession, ProjectVolumeType, TextureTarget, TextureView};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

const TEMPLATE: &[u8] =
    include_bytes!("../../../tests/parity/saved-texture-displacement/tex-ref.3mf");

type Part = (Vec<[f32; 3]>, Vec<[u32; 3]>);

struct Case {
    name: &'static str,
    parts: Vec<Part>,
    eye: [f64; 3],
    forward: [f64; 3],
    ortho: bool,
    view: TextureView,
}

fn read_f32(b: &[u8], off: &mut usize) -> f32 {
    let v = f32::from_le_bytes(b[*off..*off + 4].try_into().unwrap());
    *off += 4;
    v
}
fn read_u32(b: &[u8], off: &mut usize) -> u32 {
    let v = u32::from_le_bytes(b[*off..*off + 4].try_into().unwrap());
    *off += 4;
    v
}
fn read_f64(b: &[u8], off: &mut usize) -> f64 {
    let v = f64::from_le_bytes(b[*off..*off + 8].try_into().unwrap());
    *off += 8;
    v
}

fn parse_case(name: &'static str, bytes: &[u8]) -> Case {
    let mut off = 0usize;
    let nparts = read_u32(bytes, &mut off) as usize;
    let mut parts = Vec::new();
    for _ in 0..nparts {
        let nv = read_u32(bytes, &mut off) as usize;
        let nt = read_u32(bytes, &mut off) as usize;
        let mut vertices = Vec::with_capacity(nv);
        for _ in 0..nv {
            vertices.push([
                read_f32(bytes, &mut off),
                read_f32(bytes, &mut off),
                read_f32(bytes, &mut off),
            ]);
        }
        let mut indices = Vec::with_capacity(nt);
        for _ in 0..nt {
            indices.push([
                read_u32(bytes, &mut off),
                read_u32(bytes, &mut off),
                read_u32(bytes, &mut off),
            ]);
        }
        for _ in 0..16 {
            read_f64(bytes, &mut off);
        }
        parts.push((vertices, indices));
    }
    for _ in 0..16 {
        read_f64(bytes, &mut off);
    }
    let eye = [
        read_f64(bytes, &mut off),
        read_f64(bytes, &mut off),
        read_f64(bytes, &mut off),
    ];
    let forward = [
        read_f64(bytes, &mut off),
        read_f64(bytes, &mut off),
        read_f64(bytes, &mut off),
    ];
    let ortho = read_u32(bytes, &mut off) != 0;
    let _instance = read_u32(bytes, &mut off);
    let _mode = read_u32(bytes, &mut off);
    Case {
        name,
        parts,
        eye,
        forward,
        ortho,
        view: TextureView {
            eye,
            forward,
            ortho,
        },
    }
}

fn model_xml(parts: &[Part]) -> String {
    let mut xml = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<model unit=\"millimeter\" xml:lang=\"en-US\" xmlns=\"http://schemas.microsoft.com/3dmanufacturing/core/2015/02\"><resources>",
    );
    for (i, (vertices, indices)) in parts.iter().enumerate() {
        let id = i + 1;
        xml.push_str(&format!(
            "<object id=\"{id}\" type=\"model\"><mesh><vertices>"
        ));
        for v in vertices {
            xml.push_str(&format!(
                "<vertex x=\"{}\" y=\"{}\" z=\"{}\"/>",
                v[0], v[1], v[2]
            ));
        }
        xml.push_str("</vertices><triangles>");
        for t in indices {
            xml.push_str(&format!(
                "<triangle v1=\"{}\" v2=\"{}\" v3=\"{}\"/>",
                t[0], t[2], t[1]
            ));
        }
        xml.push_str("</triangles></mesh></object>");
    }
    let parent = parts.len() + 1;
    xml.push_str(&format!(
        "<object id=\"{parent}\" type=\"model\"><components>"
    ));
    for i in 0..parts.len() {
        xml.push_str(&format!("<component objectid=\"{}\"/>", i + 1));
    }
    xml.push_str("</components></object></resources><build>");
    xml.push_str(&format!("<item objectid=\"{parent}\"/>"));
    xml.push_str("</build></model>");
    xml
}

fn make_3mf(case: &Case) -> Vec<u8> {
    let mut archive = ZipArchive::new(Cursor::new(TEMPLATE)).unwrap();
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    let xml = model_xml(&case.parts);
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).unwrap();
        let name = entry.name().to_owned();
        let mut data = Vec::new();
        entry.read_to_end(&mut data).unwrap();
        if name == "3D/3dmodel.model" {
            data = xml.as_bytes().to_vec();
        } else if name == "Metadata/model_settings.config" {
            data = b"<config/>".to_vec();
        }
        writer
            .start_file(&name, SimpleFileOptions::default())
            .unwrap();
        writer.write_all(&data).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

fn probe_lists(probe: &PathBuf, case: &Case) -> Vec<Vec<u32>> {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("in.bin");
    let output = dir.path().join("out.bin");
    let mut bytes = Vec::new();
    bytes.extend_from_slice(&(case.parts.len() as u32).to_le_bytes());
    for (vertices, indices) in &case.parts {
        bytes.extend_from_slice(&(vertices.len() as u32).to_le_bytes());
        bytes.extend_from_slice(&(indices.len() as u32).to_le_bytes());
        for v in vertices {
            for x in v {
                bytes.extend_from_slice(&x.to_le_bytes());
            }
        }
        for t in indices {
            for x in t {
                bytes.extend_from_slice(&x.to_le_bytes());
            }
        }
        let identity = [
            1.0f64, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
        ];
        for x in identity {
            bytes.extend_from_slice(&x.to_le_bytes());
        }
    }
    let identity = [
        1.0f64, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
    ];
    for x in identity {
        bytes.extend_from_slice(&x.to_le_bytes());
    }
    for x in case.eye {
        bytes.extend_from_slice(&x.to_le_bytes());
    }
    for x in case.forward {
        bytes.extend_from_slice(&x.to_le_bytes());
    }
    bytes.extend_from_slice(&(u32::from(case.ortho)).to_le_bytes());
    bytes.extend_from_slice(&0u32.to_le_bytes());
    bytes.extend_from_slice(&0u32.to_le_bytes());
    std::fs::write(&input, bytes).unwrap();
    let out = Command::new(probe)
        .arg(&input)
        .arg(&output)
        .output()
        .unwrap();
    assert!(out.status.success(), "probe {} failed: {out:?}", case.name);
    let result = std::fs::read(&output).unwrap();
    let mut off = 4;
    let n = u32::from_le_bytes(result[0..4].try_into().unwrap()) as usize;
    let mut lists = Vec::new();
    for _ in 0..n {
        let count = read_u32(&result, &mut off) as usize;
        let mut indices = Vec::with_capacity(count);
        for _ in 0..count {
            indices.push(read_u32(&result, &mut off));
        }
        lists.push(indices);
    }
    lists
}

fn actual_corners(positions: &[f32]) -> Vec<[u32; 3]> {
    let mut actual = Vec::new();
    for tri in positions.as_chunks::<9>().0 {
        for corner in tri.as_chunks::<3>().0 {
            actual.push([
                corner[0].to_bits(),
                corner[1].to_bits(),
                corner[2].to_bits(),
            ]);
        }
    }
    actual.sort_unstable();
    actual
}

fn bbox_center(vertices: &[[f32; 3]]) -> [f32; 3] {
    let mut lo = [f32::MAX; 3];
    let mut hi = [f32::MIN; 3];
    for v in vertices {
        for k in 0..3 {
            lo[k] = lo[k].min(v[k]);
            hi[k] = hi[k].max(v[k]);
        }
    }
    [
        0.5 * (lo[0] + hi[0]),
        0.5 * (lo[1] + hi[1]),
        0.5 * (lo[2] + hi[2]),
    ]
}

fn corners_of(
    part: &(Vec<[f32; 3]>, Vec<[u32; 3]>),
    facets: &[u32],
    shift: [f32; 3],
) -> Vec<[u32; 3]> {
    let mut out = Vec::new();
    for &f in facets {
        let tri = part.1[f as usize];
        for corner in [
            part.0[tri[0] as usize],
            part.0[tri[1] as usize],
            part.0[tri[2] as usize],
        ] {
            out.push([
                (corner[0] - shift[0]).to_bits(),
                (corner[1] - shift[1]).to_bits(),
                (corner[2] - shift[2]).to_bits(),
            ]);
        }
    }
    out.sort_unstable();
    out
}

#[test]
fn texture_visible_matches_original_facet_lists() {
    let probe = PathBuf::from(
        std::env::var_os("ARES_TEXTURE_VISIBLE_BIN")
            .expect("ARES_TEXTURE_VISIBLE_BIN must point to the texture-visible probe"),
    );
    let expected_counts: [&[u32]; 6] = [&[2], &[6], &[2, 2], &[0, 2], &[536], &[2, 2, 2, 2, 2]];
    let names = [
        "case1-front-cube",
        "case2-corner-cube",
        "case3-L",
        "case4-stacked",
        "case5-sphere",
        "case6-hole",
    ];
    for (index, name) in names.iter().enumerate() {
        let bin = std::fs::read(format!(
            "{}/../../tests/parity/texture-visible/{name}.bin",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap();
        let case = parse_case(name, &bin);
        let expected = probe_lists(&probe, &case);
        let counts: Vec<u32> = expected.iter().map(|l| l.len() as u32).collect();
        assert_eq!(counts, expected_counts[index], "{name}: probe counts");
        let bytes = make_3mf(&case);
        let mut session = PlaterSession::load(bytes).expect("load generated 3MF");
        let object_id = session.project().objects()[0].id();
        let inst_m = session.project().objects()[0].instances()[0]
            .transform()
            .to_column_major();
        let inst_shift = [inst_m[12] as f32, inst_m[13] as f32, inst_m[14] as f32];
        let parts: Vec<(u32, [f32; 3])> = session.project().objects()[0]
            .volumes()
            .iter()
            .filter(|v| v.volume_type() == ProjectVolumeType::ModelPart)
            .map(|v| {
                let m = v.transform().to_column_major();
                (
                    v.id(),
                    [
                        m[12] as f32 + inst_shift[0],
                        m[13] as f32 + inst_shift[1],
                        m[14] as f32 + inst_shift[2],
                    ],
                )
            })
            .collect();
        assert_eq!(parts.len(), case.parts.len(), "{name}: parts");
        session
            .select_texture_visible_faces(
                TextureTarget {
                    object: object_id,
                    instance: 0,
                    slot: 0,
                },
                case.view,
            )
            .unwrap();
        for (part_index, (part_id, _shift)) in parts.iter().enumerate() {
            let painted = session
                .texture_painted_facets((object_id, *part_id), 0)
                .unwrap();
            let actual_triangles = painted.positions.len() / 9;
            assert_eq!(
                actual_triangles as u32, counts[part_index],
                "{name}: part {part_index} painted triangle count"
            );
            let actual = actual_corners(&painted.positions);
            let (vertices, _) = &case.parts[part_index];
            let center = bbox_center(vertices);
            let expected_corners =
                corners_of(&case.parts[part_index], &expected[part_index], center);
            assert_eq!(
                actual, expected_corners,
                "{name}: part {part_index} complete facet corners differ"
            );
        }
    }
}

#[test]
fn visible_faces_reset_the_live_texture_selector() {
    let case = parse_case(
        "case1-front-cube",
        &std::fs::read(format!(
            "{}/../../tests/parity/texture-visible/case1-front-cube.bin",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap(),
    );
    let mut session = PlaterSession::load(make_3mf(&case)).unwrap();
    let object_id = session.project().objects()[0].id();
    let part_id = session.project().objects()[0]
        .volumes()
        .iter()
        .find(|v| v.volume_type() == ProjectVolumeType::ModelPart)
        .unwrap()
        .id();
    session.begin_texture_paint(object_id, 0).unwrap();
    session
        .select_texture_visible_faces(
            TextureTarget {
                object: object_id,
                instance: 0,
                slot: 0,
            },
            case.view,
        )
        .unwrap();
    let painted = session
        .texture_painted_facets((object_id, part_id), 0)
        .unwrap();
    assert_eq!(
        painted.positions.len() / 9,
        2,
        "visible faces answer from the live selector"
    );
    let (vertices, _) = &case.parts[0];
    let tri = case.parts[0].1[0];
    let hit = [
        (vertices[tri[0] as usize][0]
            + vertices[tri[1] as usize][0]
            + vertices[tri[2] as usize][0])
            / 3.0
            - 0.5,
        (vertices[tri[0] as usize][1]
            + vertices[tri[1] as usize][1]
            + vertices[tri[2] as usize][1])
            / 3.0
            - 0.5,
        (vertices[tri[0] as usize][2]
            + vertices[tri[1] as usize][2]
            + vertices[tri[2] as usize][2])
            / 3.0
            - 0.5,
    ];
    session
        .paint_texture_facets((object_id, part_id), 0, (0, hit), (PaintTool::Triangle, 1))
        .unwrap();
    session.release_texture_paint(object_id, 0).unwrap();
    let painted = session
        .texture_painted_facets((object_id, part_id), 0)
        .unwrap();
    assert_eq!(
        painted.positions.len() / 9,
        3,
        "visible faces plus one face press"
    );
}
