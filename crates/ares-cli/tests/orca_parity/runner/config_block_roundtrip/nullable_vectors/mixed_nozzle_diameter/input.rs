//! The saved four-filament H2C project with a 0.4 mm and a 0.6 mm nozzle.

use serde_json::{Value, json};

use crate::runner::profile_entry::plater_archive::rewrite_archive;

const PROJECT: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/parity/filament-group-flush-mechanisms/h2c_auto_flush_four_pla.3mf"
));
const MODEL: &str = "3D/3dmodel.model";
const MODEL_SETTINGS: &str = "Metadata/model_settings.config";

#[derive(Clone, Copy)]
pub(crate) enum Shape {
    Cubes(&'static [u32]),
    /// The first and the third cube, far enough apart to print one after the other.
    Spread,
    /// The third cube with a small bottom face, so that its sides need support.
    Overhang,
    /// The third cube with a narrow bottom face.
    Ridge,
    /// The first and the third cube; the third has painted fuzzy skin.
    Painted,
    /// The first cube and a thin slab of the third as two parts of one object.
    Joined,
    /// The first and the third cube as two parts of one object; the third has a small bottom face.
    Stepped,
    /// The first cube and a tapered part that touches it only above the first layer.
    Touching,
    /// The same tapered part, far enough away to stay a separate volume group on every layer.
    Separate,
    /// A corner gap of 0.1 mm on the first layer, 0.2 mm above it.
    GapFirst,
    /// A corner gap of 0.2 mm on the first layer, 0.1 mm above it.
    GapUpper,
    /// The second part sits inside a hole of the first.
    Hole,
    /// A cube with a many-segment negative cylinder through the bottom face.
    NegativeCylinder,
}

impl Shape {
    /// Half the size of the third cube's bottom face.
    fn bottom(self) -> Option<[&'static str; 2]> {
        match self {
            Shape::Overhang | Shape::Stepped => Some(["0.5", "0.5"]),
            Shape::Touching | Shape::Separate => Some(["1", "1"]),
            Shape::Ridge => Some(["0.6", "3"]),
            Shape::Cubes(_)
            | Shape::Spread
            | Shape::Painted
            | Shape::Joined
            | Shape::GapFirst
            | Shape::GapUpper
            | Shape::Hole
            | Shape::NegativeCylinder => None,
        }
    }

    /// Scale and offset along X of the third cube as a part of the first object.
    fn part(self) -> Option<[&'static str; 2]> {
        match self {
            Shape::Joined => Some(["0.1", "5.5"]),
            Shape::Stepped => Some(["1", "10"]),
            Shape::Touching => Some(["0.5", "7.5"]),
            Shape::Separate => Some(["0.5", "25"]),
            Shape::GapFirst | Shape::GapUpper | Shape::Hole | Shape::NegativeCylinder => {
                Some(["1", "0"])
            }
            _ => None,
        }
    }
}

/// `height` scales the 10 mm cubes; `update` replaces project settings.
pub(crate) fn project(shape: Shape, height: f64, update: Value) -> Vec<u8> {
    let mut settings = json!({
        "bridge_line_width": "0.35",
        "extruder_nozzle_stats": ["Standard#1", "Standard#6"],
        "nozzle_diameter": ["0.4", "0.6"],
    });
    settings
        .as_object_mut()
        .unwrap()
        .extend(update.as_object().unwrap().clone());
    let project = super::super::input::settings_variant(PROJECT, settings.as_object().unwrap());
    let cubes: &[u32] = match shape {
        Shape::Cubes(cubes) => cubes,
        Shape::Spread | Shape::Painted => &[1, 3],
        Shape::Overhang | Shape::Ridge => &[3],
        Shape::Joined
        | Shape::Stepped
        | Shape::Touching
        | Shape::Separate
        | Shape::GapFirst
        | Shape::GapUpper
        | Shape::Hole
        | Shape::NegativeCylinder => &[1],
    };
    let kept = |id: &str| cubes.contains(&(id.parse::<u32>().unwrap() / 2));
    rewrite_archive(&project, |name, text| match name {
        MODEL => {
            let text = retain(text, "<item objectid=\"", "/>", kept);
            let text = text
                .lines()
                .map(|line| {
                    if !line.contains("<item ") {
                        return line.to_owned();
                    }
                    let line = line.replace("0 1 0 0 0 1 ", &format!("0 1 0 0 0 {height} "));
                    line.replace(" 5\" printable", &format!(" {}\" printable", 5.0 * height))
                })
                .collect::<Vec<_>>()
                .join("\n");
            Some(match (shape, shape.part()) {
                (_, Some(part)) => join_components(&text, part),
                (Shape::Spread, None) => text.replace(" 127.4 ", " 227.4 "),
                _ => text,
            })
        }
        MODEL_SETTINGS => {
            let mut text = match shape.part() {
                Some(part) => join_parts(text, part),
                None => text.to_owned(),
            };
            if matches!(shape, Shape::NegativeCylinder) {
                let start = text.find("<part id=\"5\"").unwrap();
                let end = start + text[start..].find("</part>").unwrap();
                let part = text[start..end]
                    .replace("subtype=\"normal_part\"", "subtype=\"negative_part\"")
                    .replace("<metadata key=\"extruder\" value=\"3\" />", "");
                text.replace_range(start..end, &part);
            }
            let text = retain(&text, "<object id=\"", "</object>", kept);
            Some(retain(
                &text,
                "<model_instance>\n      <metadata key=\"object_id\" value=\"",
                "</model_instance>",
                kept,
            ))
        }
        "3D/Objects/cube-1.stl_1.model" if matches!(shape, Shape::Hole) => Some(ring_mesh_xml(1)),
        "3D/Objects/cube-1.stl_1.model" if matches!(shape, Shape::NegativeCylinder) => Some(
            combine_mesh_xml(1, &[box_mesh((-1.0, 1.0, -1.0, 1.0, -5.0, 5.0))]),
        ),
        "3D/Objects/cube-3.stl_3.model" => {
            match shape {
                Shape::GapFirst => {
                    return Some(combine_mesh_xml(
                        5,
                        &[
                            box_mesh((5.0999995, 6.0999995, 5.0999995, 7.0999995, -5.0, -4.0)),
                            box_mesh((5.2, 6.2, 5.2, 7.2, -4.0, 5.0)),
                        ],
                    ));
                }
                Shape::GapUpper => {
                    return Some(combine_mesh_xml(
                        5,
                        &[
                            box_mesh((5.2, 6.2, 5.2, 7.2, -5.0, -4.0)),
                            box_mesh((5.0999995, 6.0999995, 5.0999995, 7.0999995, -4.0, 5.0)),
                        ],
                    ));
                }
                Shape::Hole => {
                    return Some(combine_mesh_xml(
                        5,
                        &[box_mesh((-0.5, 0.5, -1.0, 1.0, -5.0, 5.0))],
                    ));
                }
                Shape::NegativeCylinder => {
                    let (vertices, triangles) = cylinder_mesh(0.5, 10.0, 720);
                    return Some(mesh_xml(5, &vertices, &triangles));
                }
                _ => {}
            }
            if matches!(shape, Shape::Painted) {
                assert_eq!(text.matches("<triangle ").count(), 12);
                return Some(text.replacen("<triangle ", "<triangle paint_fuzzy_skin=\"4\" ", 5));
            }
            let [x, y] = shape.bottom()?;
            assert_eq!(text.matches("z=\"-5\"").count(), 4);
            Some(
                text.lines()
                    .map(|line| {
                        if !line.contains("z=\"-5\"") {
                            return line.to_owned();
                        }
                        line.replace("x=\"5\"", &format!("x=\"{x}\""))
                            .replace("x=\"-5\"", &format!("x=\"-{x}\""))
                            .replace("y=\"5\"", &format!("y=\"{y}\""))
                            .replace("y=\"-5\"", &format!("y=\"-{y}\""))
                    })
                    .collect::<Vec<_>>()
                    .join("\n"),
            )
        }
        _ => None,
    })
}

type Mesh = (Vec<[f64; 3]>, Vec<[usize; 3]>);

fn box_mesh((x0, x1, y0, y1, z0, z1): (f64, f64, f64, f64, f64, f64)) -> Mesh {
    let vertices = vec![
        [x0, y0, z0],
        [x1, y0, z0],
        [x0, y1, z0],
        [x1, y1, z0],
        [x0, y0, z1],
        [x1, y0, z1],
        [x0, y1, z1],
        [x1, y1, z1],
    ];
    let triangles = vec![
        [0, 1, 2],
        [2, 1, 3],
        [4, 5, 6],
        [6, 5, 7],
        [0, 1, 4],
        [1, 5, 4],
        [2, 3, 6],
        [3, 7, 6],
        [0, 2, 4],
        [2, 6, 4],
        [1, 3, 5],
        [3, 7, 5],
    ];
    (vertices, triangles)
}

fn ring_mesh() -> Mesh {
    let points = [
        [-5.0, -5.0],
        [5.0, -5.0],
        [5.0, 5.0],
        [-5.0, 5.0],
        [-2.0, -3.0],
        [2.0, -3.0],
        [2.0, 3.0],
        [-2.0, 3.0],
    ];
    let mut vertices = Vec::with_capacity(16);
    for z in [-5.0, 5.0] {
        vertices.extend(points.iter().map(|&[x, y]| [x, y, z]));
    }
    let mut triangles = Vec::new();
    for i in 0..4 {
        let j = (i + 1) % 4;
        triangles.push([i, j, 8 + i]);
        triangles.push([j, 8 + j, 8 + i]);
    }
    for i in 4..8 {
        let j = 4 + (i - 4 + 1) % 4;
        triangles.push([i, 8 + i, j]);
        triangles.push([j, 8 + i, 8 + j]);
    }
    for i in 0..4 {
        let j = (i + 1) % 4;
        triangles.push([8 + i, 8 + j, 12 + i]);
        triangles.push([8 + j, 12 + j, 12 + i]);
        triangles.push([i, j, 4 + i]);
        triangles.push([j, 4 + j, 4 + i]);
    }
    (vertices, triangles)
}

fn combine_mesh_xml(object_id: u32, meshes: &[Mesh]) -> String {
    let mut vertices = Vec::new();
    let mut triangles = Vec::new();
    for (mesh_vertices, mesh_triangles) in meshes {
        let offset = vertices.len();
        vertices.extend(mesh_vertices.iter().copied());
        triangles.extend(
            mesh_triangles
                .iter()
                .map(|&[a, b, c]| [a + offset, b + offset, c + offset]),
        );
    }
    mesh_xml(object_id, &vertices, &triangles)
}

fn cylinder_mesh(radius: f64, height: f64, segments: usize) -> Mesh {
    let mut vertices = Vec::with_capacity(segments * 2 + 2);
    for z in [-height / 2.0, height / 2.0] {
        for index in 0..segments {
            let angle = 2.0 * std::f64::consts::PI * index as f64 / segments as f64;
            vertices.push([radius * angle.cos(), radius * angle.sin(), z]);
        }
    }
    let bottom_center = vertices.len();
    vertices.push([0.0, 0.0, -height / 2.0]);
    let top_center = vertices.len();
    vertices.push([0.0, 0.0, height / 2.0]);
    let ring = |layer: usize, index: usize| layer * segments + index % segments;
    let mut triangles = Vec::with_capacity(segments * 4);
    for index in 0..segments {
        let (a, b) = (ring(0, index), ring(0, index + 1));
        let (c, d) = (ring(1, index), ring(1, index + 1));
        triangles.push([a, b, c]);
        triangles.push([b, d, c]);
        triangles.push([bottom_center, ring(0, index + 1), ring(0, index)]);
        triangles.push([top_center, ring(1, index), ring(1, index + 1)]);
    }
    (vertices, triangles)
}

fn ring_mesh_xml(object_id: u32) -> String {
    let (vertices, triangles) = ring_mesh();
    mesh_xml(object_id, &vertices, &triangles)
}

fn mesh_xml(object_id: u32, vertices: &[[f64; 3]], triangles: &[[usize; 3]]) -> String {
    let mut text = format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n\
         <model xmlns=\"http://schemas.microsoft.com/3dmanufacturing/core/2015/02\" \
         xmlns:p=\"http://schemas.microsoft.com/3dmanufacturing/production/2015/06\" \
         unit=\"millimeter\" xml:lang=\"en-US\" requiredextensions=\"p\">\n\
         <metadata name=\"BambuStudio:3mfVersion\">1</metadata>\n\
         <resources>\n\
         <object id=\"{object_id}\" p:UUID=\"00030000-81cb-4c03-9d28-80fed5dfa1dc\" type=\"model\">\n\
         <mesh>\n<vertices>\n"
    );
    for [x, y, z] in vertices {
        text.push_str(&format!("<vertex x=\"{x}\" y=\"{y}\" z=\"{z}\" />\n"));
    }
    text.push_str("</vertices>\n<triangles>\n");
    for [a, b, c] in triangles {
        text.push_str(&format!("<triangle v1=\"{a}\" v2=\"{b}\" v3=\"{c}\" />\n"));
    }
    text.push_str("</triangles>\n</mesh>\n</object>\n</resources>\n<build />\n</model>\n");
    text
}

/// Drops each `open ID ... close` block whose object ID is not kept.
fn retain(text: &str, open: &str, close: &str, kept: impl Fn(&str) -> bool) -> String {
    let mut output = String::new();
    let mut rest = text;
    while let Some(start) = rest.find(open) {
        let end = start + rest[start..].find(close).unwrap() + close.len();
        let id = rest[start + open.len()..].split('"').next().unwrap();
        output.push_str(&rest[..start]);
        if kept(id) {
            output.push_str(&rest[start..end]);
        }
        rest = &rest[end..];
    }
    output + rest
}

fn join_components(text: &str, [scale, offset]: [&str; 2]) -> String {
    let start = text
        .find("<component p:path=\"/3D/Objects/cube-3.stl_3.model\"")
        .unwrap();
    let end = start + text[start..].find("/>").unwrap() + 2;
    let part = text[start..end].replace(
        "\"1 0 0 0 1 0 0 0 1 0 0 0\"",
        &format!("\"{scale} 0 0 0 1 0 0 0 1 {offset} 0 0\""),
    );
    let mut text = text.to_owned();
    text.insert_str(text.find("</components>").unwrap(), &part);
    text
}

fn join_parts(text: &str, [scale, offset]: [&str; 2]) -> String {
    let start = text.find("<part id=\"5\"").unwrap();
    let end = start + text[start..].find("</part>").unwrap() + "</part>".len();
    let name = "<metadata key=\"name\" value=\"cube-3.stl\" />";
    let part = text[start..end]
        .replace(
            name,
            &format!("{name}<metadata key=\"extruder\" value=\"3\" />"),
        )
        .replace("1 0 0 0 0 1 0 0", &format!("{scale} 0 0 {offset} 0 1 0 0"));
    let mut text = text.to_owned();
    text.insert_str(text.find("</part>").unwrap() + "</part>".len(), &part);
    text
}
