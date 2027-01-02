//! Fixtures and JSON shapes for the emboss probe comparison.

use std::path::PathBuf;

use ares_core::emboss::{HorizontalAlign, TextShapeOptions, VerticalAlign};
use serde_json::Value;

use crate::runner::repo_root;

pub(super) const FONT: &str = "HarmonyOS_Sans_SC_Regular.ttf";
pub(super) const OTF: &str = "tests/parity/emboss/texgyreheros-regular.otf";

pub(super) struct Case {
    pub(super) name: &'static str,
    pub(super) text: &'static str,
    pub(super) font: FontSource,
    pub(super) collection: u32,
    pub(super) height: f32,
    pub(super) char_gap: Option<i32>,
    pub(super) line_gap: Option<i32>,
    pub(super) boldness: Option<f32>,
    pub(super) skew: Option<f32>,
    pub(super) horizontal: HorizontalAlign,
    pub(super) vertical: VerticalAlign,
    pub(super) depth: f64,
    pub(super) is_outside: bool,
    pub(super) from_surface: Option<f32>,
}

pub(super) enum FontSource {
    Bundled(&'static str),
    Otf,
    Ttc,
}

pub(super) fn shape_options(case: &Case) -> TextShapeOptions {
    TextShapeOptions {
        height: case.height,
        char_gap: case.char_gap,
        line_gap: case.line_gap,
        boldness: case.boldness,
        skew: case.skew,
        collection: case.collection,
        horizontal: case.horizontal,
        vertical: case.vertical,
    }
}

pub(super) fn fonts_root() -> PathBuf {
    repo_root().join("OrcaSlicer/resources/fonts")
}

pub(super) fn build_ttc(first: &[u8], second: &[u8]) -> Vec<u8> {
    let header_len = 12 + 8;
    let shift = |data: &[u8], base: u32| -> Vec<u8> {
        let mut output = data.to_vec();
        let table_count = u16::from_be_bytes([data[4], data[5]]) as usize;
        for index in 0..table_count {
            let record = 12 + index * 16;
            let offset = u32::from_be_bytes([
                data[record + 8],
                data[record + 9],
                data[record + 10],
                data[record + 11],
            ]);
            output[record + 8..record + 12].copy_from_slice(&(offset + base).to_be_bytes());
        }
        output
    };
    let first_base = header_len as u32;
    let second_base = (first_base + first.len() as u32 + 3) & !3;
    let mut ttc = Vec::new();
    ttc.extend_from_slice(b"ttcf");
    ttc.extend_from_slice(&0x0001_0000u32.to_be_bytes());
    ttc.extend_from_slice(&2u32.to_be_bytes());
    ttc.extend_from_slice(&first_base.to_be_bytes());
    ttc.extend_from_slice(&second_base.to_be_bytes());
    ttc.extend_from_slice(&shift(first, first_base));
    while ttc.len() < second_base as usize {
        ttc.push(0);
    }
    ttc.extend_from_slice(&shift(second, second_base));
    ttc
}

fn canonical_loop(points: &[[i64; 2]]) -> Vec<[i64; 2]> {
    let Some(start) = points
        .iter()
        .enumerate()
        .min_by_key(|(_, point)| **point)
        .map(|(index, _)| index)
    else {
        return Vec::new();
    };
    points[start..]
        .iter()
        .chain(&points[..start])
        .copied()
        .collect()
}

pub(super) type CanonicalExpolygon = (Vec<[i64; 2]>, Vec<Vec<[i64; 2]>>);

fn canonical_expolygon(contour: &[[i64; 2]], holes: &[Vec<[i64; 2]>]) -> CanonicalExpolygon {
    let mut holes: Vec<Vec<[i64; 2]>> = holes.iter().map(|hole| canonical_loop(hole)).collect();
    holes.sort();
    (canonical_loop(contour), holes)
}

fn canonical_expolygons(list: Vec<CanonicalExpolygon>) -> Vec<CanonicalExpolygon> {
    let mut list = list;
    list.sort();
    list
}

pub(super) fn ares_expolygons(list: &[ares_core::emboss::ExPolygon]) -> Vec<CanonicalExpolygon> {
    canonical_expolygons(
        list.iter()
            .map(|expolygon| {
                let contour: Vec<[i64; 2]> = expolygon
                    .contour()
                    .points()
                    .iter()
                    .map(|point| [point.x(), point.y()])
                    .collect();
                let holes: Vec<Vec<[i64; 2]>> = expolygon
                    .holes()
                    .iter()
                    .map(|hole| {
                        hole.points()
                            .iter()
                            .map(|point| [point.x(), point.y()])
                            .collect()
                    })
                    .collect();
                canonical_expolygon(&contour, &holes)
            })
            .collect(),
    )
}

fn json_loop(value: &Value) -> Vec<[i64; 2]> {
    value
        .as_array()
        .unwrap()
        .iter()
        .map(|point| {
            let point = point.as_array().unwrap();
            [point[0].as_i64().unwrap(), point[1].as_i64().unwrap()]
        })
        .collect()
}

pub(super) fn json_expolygons(value: &Value) -> Vec<CanonicalExpolygon> {
    canonical_expolygons(
        value
            .as_array()
            .unwrap()
            .iter()
            .map(|expolygon| {
                let contour = json_loop(&expolygon["contour"]);
                let holes: Vec<Vec<[i64; 2]>> = expolygon["holes"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(json_loop)
                    .collect();
                canonical_expolygon(&contour, &holes)
            })
            .collect(),
    )
}

pub(super) fn glyph_meta(shape: &ares_core::emboss::EmbossTextShape) -> Vec<(u32, bool)> {
    shape
        .glyphs
        .iter()
        .map(|glyph| (glyph.id, glyph.is_healed))
        .collect()
}

pub(super) fn canonical_triangles(
    vertices: &[[f32; 3]],
    indices: &[[u32; 3]],
) -> Vec<[[f32; 3]; 3]> {
    let mut triangles: Vec<[[f32; 3]; 3]> = indices
        .iter()
        .map(|triangle| {
            let mut points = triangle.map(|index| vertices[index as usize]);
            points.sort_by(|a, b| {
                a[0].total_cmp(&b[0])
                    .then(a[1].total_cmp(&b[1]))
                    .then(a[2].total_cmp(&b[2]))
            });
            points
        })
        .collect();
    triangles.sort_by(|a, b| {
        a.iter()
            .zip(b.iter())
            .fold(std::cmp::Ordering::Equal, |order, (a, b)| {
                if order != std::cmp::Ordering::Equal {
                    return order;
                }
                a[0].total_cmp(&b[0])
                    .then(a[1].total_cmp(&b[1]))
                    .then(a[2].total_cmp(&b[2]))
            })
    });
    triangles
}

pub(super) fn cases() -> Vec<Case> {
    let mut cases = vec![
        Case {
            name: "latin-default",
            text: "Embossed text",
            font: FontSource::Bundled(FONT),
            collection: 0,
            height: 10.0,
            char_gap: None,
            line_gap: None,
            boldness: None,
            skew: None,
            horizontal: HorizontalAlign::Center,
            vertical: VerticalAlign::Center,
            depth: 1.0,
            is_outside: true,
            from_surface: None,
        },
        Case {
            name: "chinese",
            text: "浮雕文本",
            font: FontSource::Bundled(FONT),
            collection: 0,
            height: 12.0,
            char_gap: None,
            line_gap: None,
            boldness: None,
            skew: None,
            horizontal: HorizontalAlign::Center,
            vertical: VerticalAlign::Center,
            depth: 2.0,
            is_outside: false,
            from_surface: None,
        },
        Case {
            name: "missing-glyph",
            text: "A\u{10FFFF}",
            font: FontSource::Bundled(FONT),
            collection: 0,
            height: 10.0,
            char_gap: None,
            line_gap: None,
            boldness: None,
            skew: None,
            horizontal: HorizontalAlign::Left,
            vertical: VerticalAlign::Bottom,
            depth: 1.0,
            is_outside: true,
            from_surface: None,
        },
    ];
    for (horizontal, h_name) in [
        (HorizontalAlign::Left, "left"),
        (HorizontalAlign::Center, "center"),
        (HorizontalAlign::Right, "right"),
    ] {
        for (vertical, v_name) in [
            (VerticalAlign::Top, "top"),
            (VerticalAlign::Center, "middle"),
            (VerticalAlign::Bottom, "bottom"),
        ] {
            let name: &'static str = Box::leak(format!("align-{h_name}-{v_name}").into_boxed_str());
            cases.push(Case {
                name,
                text: "Ag\nBq\nCj",
                font: FontSource::Bundled("HarmonyOS_Sans_SC_Bold.ttf"),
                collection: 0,
                height: 8.0,
                char_gap: None,
                line_gap: None,
                boldness: None,
                skew: None,
                horizontal,
                vertical,
                depth: 1.5,
                is_outside: true,
                from_surface: None,
            });
        }
    }
    for (name, char_gap, line_gap, boldness, skew) in [
        ("gap-positive", Some(120), Some(80), None, None),
        ("gap-negative", Some(-120), Some(-60), None, None),
        ("bold-positive", None, None, Some(0.25), None),
        ("bold-negative", None, None, Some(-0.2), None),
        ("skew-positive", None, None, None, Some(0.3)),
        ("skew-negative", None, None, None, Some(-0.3)),
        ("overlap-heal", Some(-500), None, None, None),
    ] {
        cases.push(Case {
            name,
            text: "AV\nTo",
            font: FontSource::Bundled(FONT),
            collection: 0,
            height: 10.0,
            char_gap,
            line_gap,
            boldness,
            skew,
            horizontal: HorizontalAlign::Center,
            vertical: VerticalAlign::Center,
            depth: 1.0,
            is_outside: true,
            from_surface: None,
        });
    }
    for (name, height) in [("height-small", 0.1), ("height-large", 500.0)] {
        cases.push(Case {
            name,
            text: "Ag",
            font: FontSource::Bundled(FONT),
            collection: 0,
            height,
            char_gap: None,
            line_gap: None,
            boldness: None,
            skew: None,
            horizontal: HorizontalAlign::Center,
            vertical: VerticalAlign::Center,
            depth: 1.0,
            is_outside: true,
            from_surface: None,
        });
    }
    for collection in [0, 1] {
        let name: &'static str = Box::leak(format!("ttc-{collection}").into_boxed_str());
        cases.push(Case {
            name,
            text: "Ab",
            font: FontSource::Ttc,
            collection,
            height: 10.0,
            char_gap: None,
            line_gap: None,
            boldness: None,
            skew: None,
            horizontal: HorizontalAlign::Center,
            vertical: VerticalAlign::Center,
            depth: 1.0,
            is_outside: true,
            from_surface: None,
        });
    }
    cases.push(Case {
        name: "compound-glyphs",
        text: "\u{00C1}\u{00E9}\u{00C5}\u{00F1}",
        font: FontSource::Bundled(FONT),
        collection: 0,
        height: 10.0,
        char_gap: None,
        line_gap: None,
        boldness: None,
        skew: None,
        horizontal: HorizontalAlign::Center,
        vertical: VerticalAlign::Center,
        depth: 1.0,
        is_outside: true,
        from_surface: Some(0.5),
    });
    cases.push(Case {
        name: "otf-cff",
        text: "Ab",
        font: FontSource::Otf,
        collection: 0,
        height: 10.0,
        char_gap: None,
        line_gap: None,
        boldness: None,
        skew: None,
        horizontal: HorizontalAlign::Center,
        vertical: VerticalAlign::Center,
        depth: 1.0,
        is_outside: true,
        from_surface: None,
    });
    cases
}
