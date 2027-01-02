//! SVG probe fixture names and canonical polygon JSON helpers.

use ares_core::emboss::ExPolygon;
use serde_json::Value;

pub(super) const SVG_FIXTURES: &[&str] = &[
    "fill_nonzero.svg",
    "fill_evenodd.svg",
    "stroke_only.svg",
    "dash.svg",
    "nested_transforms.svg",
    "viewbox_scale.svg",
    "viewbox_meet.svg",
    "tiny.svg",
    "huge.svg",
    "text_element.svg",
    "gradient_fill.svg",
    "image_element.svg",
    "broken_xml.svg",
    "empty.svg",
    "opacity_display.svg",
    "shapes.svg",
    "arcs.svg",
    "units.svg",
    "open_fill.svg",
    "thin_stroke.svg",
    "stroke_joins.svg",
    "attributes_limit.svg",
];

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

type CanonicalExpolygon = (Vec<[i64; 2]>, Vec<Vec<[i64; 2]>>);

fn canonical_expolygon(contour: &[[i64; 2]], holes: &[Vec<[i64; 2]>]) -> CanonicalExpolygon {
    let mut holes: Vec<Vec<[i64; 2]>> = holes.iter().map(|hole| canonical_loop(hole)).collect();
    holes.sort();
    (canonical_loop(contour), holes)
}

pub(super) fn ares_expolygons(list: &[ExPolygon]) -> Vec<CanonicalExpolygon> {
    let mut result: Vec<CanonicalExpolygon> = list
        .iter()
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
        .collect();
    result.sort();
    result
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
    let mut result: Vec<CanonicalExpolygon> = value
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
        .collect();
    result.sort();
    result
}
