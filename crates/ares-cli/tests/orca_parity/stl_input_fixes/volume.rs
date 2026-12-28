use std::io::{Cursor, Write};

use zip::{ZipWriter, write::SimpleFileOptions};

use super::support::{assert_cli_equal, invoke, new_root};

const VERTICES: [[f32; 3]; 8] = [
    [
        f32::from_bits(0x43676c05),
        f32::from_bits(0xc382d00b),
        f32::from_bits(0xc09db01f),
    ],
    [
        f32::from_bits(0x438190d0),
        f32::from_bits(0xc382d00b),
        f32::from_bits(0xc09db01f),
    ],
    [
        f32::from_bits(0x438190d0),
        f32::from_bits(0xc37148c4),
        f32::from_bits(0xc09db01f),
    ],
    [
        f32::from_bits(0x43676c05),
        f32::from_bits(0xc37148c4),
        f32::from_bits(0xc09db01f),
    ],
    [
        f32::from_bits(0x43676c05),
        f32::from_bits(0xc382d00b),
        f32::from_bits(0x41c0cd3b),
    ],
    [
        f32::from_bits(0x438190d0),
        f32::from_bits(0xc382d00b),
        f32::from_bits(0x41c0cd3b),
    ],
    [
        f32::from_bits(0x438190d0),
        f32::from_bits(0xc37148c4),
        f32::from_bits(0x41c0cd3b),
    ],
    [
        f32::from_bits(0x43676c05),
        f32::from_bits(0xc37148c4),
        f32::from_bits(0x41c0cd3b),
    ],
];
const FACES: [[usize; 3]; 12] = [
    [0, 2, 1],
    [0, 3, 2],
    [4, 5, 6],
    [4, 6, 7],
    [0, 1, 5],
    [0, 5, 4],
    [2, 3, 7],
    [2, 7, 6],
    [0, 4, 7],
    [0, 7, 3],
    [1, 2, 6],
    [1, 6, 5],
];
const EXPECTED_VOLUME: &str = "volume = 16361.303711";

#[test]
fn info_stl_volume_uses_loaded_mesh_before_centering() {
    let input = volume_box_stl();
    for (case, extra) in [
        ("info", &["--info"][..]),
        ("info-repair", &["--repair", "--info"][..]),
    ] {
        let (runner, root) = new_root(case);
        let invocation = invoke(
            &runner,
            &root,
            &[("volume_box.stl", &input)],
            extra,
            &["volume_box.stl"],
        );
        assert!(invocation.native.status.success(), "{case}");
        assert!(
            String::from_utf8_lossy(&invocation.native.stdout).contains(EXPECTED_VOLUME),
            "{case}: Native volume fixture changed"
        );
        assert_cli_equal(case, &invocation);
    }
}

#[test]
fn info_amf_and_3mf_volumes_match_native() {
    for (case, name, bytes) in [
        ("amf", "volume_box.amf", volume_box_amf()),
        ("3mf", "volume_box.3mf", volume_box_3mf()),
    ] {
        let (runner, root) = new_root(case);
        let invocation = invoke(&runner, &root, &[(name, &bytes)], &["--info"], &[name]);
        assert!(invocation.native.status.success(), "{case}");
        assert!(
            String::from_utf8_lossy(&invocation.native.stdout).contains(EXPECTED_VOLUME),
            "{case}: Native volume fixture changed"
        );
        assert_cli_equal(case, &invocation);
    }
}

#[test]
fn info_shared_mesh_volume_matches_native() {
    let input =
        include_bytes!("../../../../../tests/parity/shared-mesh-centering/volume-settings.3mf");
    let (runner, root) = new_root("info-shared-volume");
    let invocation = invoke(
        &runner,
        &root,
        &[("volume-settings.3mf", input)],
        &["--info"],
        &["volume-settings.3mf"],
    );
    assert!(invocation.native.status.success());
    assert_cli_equal("shared-mesh-volume", &invocation);
}

#[test]
fn info_step_volume_matches_native() {
    let input = include_bytes!("../../../../../tests/parity/export-stl-direct/cube.step");
    let (runner, root) = new_root("info-step");
    let invocation = invoke(
        &runner,
        &root,
        &[("cube.step", input)],
        &["--info"],
        &["cube.step"],
    );
    assert_cli_equal("step", &invocation);
}

fn volume_box_stl() -> Vec<u8> {
    let mut bytes = vec![0u8; 84 + FACES.len() * 50];
    bytes[..5].copy_from_slice(b"solid");
    bytes[80..84].copy_from_slice(&(FACES.len() as u32).to_le_bytes());
    for (index, [a, b, c]) in FACES.into_iter().enumerate() {
        let start = 84 + index * 50;
        for (corner, vertex) in [a, b, c].into_iter().enumerate() {
            let offset = start + 12 + corner * 12;
            for (axis, value) in VERTICES[vertex].iter().enumerate() {
                bytes[offset + axis * 4..offset + axis * 4 + 4]
                    .copy_from_slice(&value.to_le_bytes());
            }
        }
    }
    bytes
}

fn volume_box_amf() -> Vec<u8> {
    let mut text = String::from(
        "<?xml version=\"1.0\"?>\n<amf unit=\"millimeter\"><object id=\"0\"><mesh><vertices>\n",
    );
    for vertex in VERTICES {
        text.push_str(&format!(
            "<vertex><coordinates><x>{:.9}</x><y>{:.9}</y><z>{:.9}</z></coordinates></vertex>\n",
            vertex[0], vertex[1], vertex[2]
        ));
    }
    text.push_str("</vertices><volume>\n");
    for [a, b, c] in FACES {
        text.push_str(&format!(
            "<triangle><v1>{a}</v1><v2>{b}</v2><v3>{c}</v3></triangle>\n"
        ));
    }
    text.push_str("</volume></mesh></object></amf>\n");
    text.into_bytes()
}

fn volume_box_3mf() -> Vec<u8> {
    let mut model = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<model unit=\"millimeter\" xml:lang=\"en-US\" xmlns=\"http://schemas.microsoft.com/3dmanufacturing/core/2015/02\">\n <resources><object id=\"1\" type=\"model\"><mesh><vertices>\n",
    );
    for vertex in VERTICES {
        model.push_str(&format!(
            "<vertex x=\"{:.9}\" y=\"{:.9}\" z=\"{:.9}\"/>\n",
            vertex[0], vertex[1], vertex[2]
        ));
    }
    model.push_str("</vertices><triangles>\n");
    for [a, b, c] in FACES {
        model.push_str(&format!("<triangle v1=\"{a}\" v2=\"{b}\" v3=\"{c}\"/>\n"));
    }
    model.push_str("</triangles></mesh></object></resources>\n <build><item objectid=\"1\" printable=\"1\"/></build>\n</model>\n");
    let content_types = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"model\" ContentType=\"application/vnd.ms-package.3dmanufacturing-3dmodel+xml\"/></Types>";
    let rels = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Target=\"/3D/3dmodel.model\" Id=\"rel0\" Type=\"http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel\"/></Relationships>";
    let mut cursor = Cursor::new(Vec::new());
    {
        let mut zip = ZipWriter::new(&mut cursor);
        let options = SimpleFileOptions::default();
        zip.start_file("[Content_Types].xml", options).unwrap();
        zip.write_all(content_types.as_bytes()).unwrap();
        zip.start_file("_rels/.rels", options).unwrap();
        zip.write_all(rels.as_bytes()).unwrap();
        zip.start_file("3D/3dmodel.model", options).unwrap();
        zip.write_all(model.as_bytes()).unwrap();
        zip.finish().unwrap();
    }
    cursor.into_inner()
}
