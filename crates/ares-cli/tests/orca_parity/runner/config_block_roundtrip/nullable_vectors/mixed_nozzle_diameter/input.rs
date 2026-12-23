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
}

impl Shape {
    /// Half the size of the third cube's bottom face.
    fn bottom(self) -> Option<[&'static str; 2]> {
        match self {
            Shape::Overhang | Shape::Stepped => Some(["0.5", "0.5"]),
            Shape::Touching | Shape::Separate => Some(["1", "1"]),
            Shape::Ridge => Some(["0.6", "3"]),
            Shape::Cubes(_) | Shape::Spread | Shape::Painted | Shape::Joined => None,
        }
    }

    /// Scale and offset along X of the third cube as a part of the first object.
    fn part(self) -> Option<[&'static str; 2]> {
        match self {
            Shape::Joined => Some(["0.1", "5.5"]),
            Shape::Stepped => Some(["1", "10"]),
            Shape::Touching => Some(["0.5", "7.5"]),
            Shape::Separate => Some(["0.5", "25"]),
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
        Shape::Joined | Shape::Stepped | Shape::Touching | Shape::Separate => &[1],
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
            let text = match shape.part() {
                Some(part) => join_parts(text, part),
                None => text.to_owned(),
            };
            let text = retain(&text, "<object id=\"", "</object>", kept);
            Some(retain(
                &text,
                "<model_instance>\n      <metadata key=\"object_id\" value=\"",
                "</model_instance>",
                kept,
            ))
        }
        "3D/Objects/cube-3.stl_3.model" => {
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
