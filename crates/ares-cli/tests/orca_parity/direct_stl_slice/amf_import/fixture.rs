use std::{
    fmt::Write as _,
    io::{Cursor, Write as _},
};

const VERTICES: [[f32; 3]; 8] = [
    [108.0, 122.0, 0.0],
    [118.0, 122.0, 0.0],
    [118.0, 132.0, 0.0],
    [108.0, 132.0, 0.0],
    [108.0, 122.0, 10.0],
    [118.0, 122.0, 10.0],
    [118.0, 132.0, 10.0],
    [108.0, 132.0, 10.0],
];
const TRIANGLES: [[u32; 3]; 12] = [
    [0, 3, 2],
    [0, 2, 1],
    [4, 5, 6],
    [4, 6, 7],
    [0, 1, 5],
    [0, 5, 4],
    [1, 2, 6],
    [1, 6, 5],
    [2, 3, 7],
    [2, 7, 6],
    [3, 0, 4],
    [3, 4, 7],
];

pub(super) fn document(
    unit: &str,
    objects: &[(&str, Option<&str>, [f32; 3])],
    instances: &[(&str, &str)],
) -> Vec<u8> {
    let mut xml = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    writeln!(xml, "<amf unit=\"{unit}\">").unwrap();
    xml.push_str(" <metadata type=\"cad\">AresTest</metadata>\n");
    for (id, name, offset) in objects {
        writeln!(xml, " <object id=\"{id}\">").unwrap();
        if let Some(name) = name {
            writeln!(xml, "  <metadata type=\"name\">{name}</metadata>").unwrap();
        }
        xml.push_str("  <mesh><vertices>\n");
        for [x, y, z] in VERTICES {
            writeln!(
                xml,
                "   <vertex><coordinates><x>{}</x><y>{}</y><z>{}</z></coordinates></vertex>",
                x + offset[0],
                y + offset[1],
                z + offset[2]
            )
            .unwrap();
        }
        xml.push_str("  </vertices><volume>\n");
        for [a, b, c] in TRIANGLES {
            writeln!(
                xml,
                "   <triangle><v1>{a}</v1><v2>{b}</v2><v3>{c}</v3></triangle>"
            )
            .unwrap();
        }
        xml.push_str("  </volume></mesh></object>\n");
    }
    if !instances.is_empty() {
        xml.push_str(" <constellation id=\"1\">\n");
        for (id, fields) in instances {
            writeln!(xml, "  <instance objectid=\"{id}\">{fields}</instance>").unwrap();
        }
        xml.push_str(" </constellation>\n");
    }
    xml.push_str("</amf>\n");
    xml.into_bytes()
}

pub(super) fn plain() -> Vec<u8> {
    document("millimeter", &[("0", None, [0.0; 3])], &[])
}

pub(super) fn zipped(xml: &[u8]) -> Vec<u8> {
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    writer
        .start_file("cube.amf", zip::write::SimpleFileOptions::default())
        .unwrap();
    writer.write_all(xml).unwrap();
    writer.finish().unwrap().into_inner()
}
