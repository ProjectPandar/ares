use std::io::{Cursor, Read};

use serde_json::Value;
use zip::ZipArchive;

fn paint_code(line: &str) -> Option<String> {
    let rest = line.trim().strip_prefix("<triangle ")?;
    let start = rest.find("paint_color=\"")?;
    let rest = &rest[start + 13..];
    let end = rest.find('"')?;
    Some(rest[..end].to_owned())
}

pub fn archive_facets(bytes: &[u8]) -> (Vec<String>, Vec<String>, Option<i32>, Option<i32>) {
    let mut archive = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut model_settings = String::new();
    archive
        .by_name("Metadata/model_settings.config")
        .unwrap()
        .read_to_string(&mut model_settings)
        .unwrap();
    let settings: Value = {
        let mut text = String::new();
        archive
            .by_name("Metadata/project_settings.config")
            .unwrap()
            .read_to_string(&mut text)
            .unwrap();
        serde_json::from_str(&text).unwrap()
    };
    let mut painted = Vec::new();
    for index in 0..archive.len() {
        let mut member = archive.by_index(index).unwrap();
        if member.name().starts_with("3D/Objects/") && member.name().ends_with(".model") {
            let mut text = String::new();
            member.read_to_string(&mut text).unwrap();
            painted.extend(text.lines().filter_map(paint_code));
        }
    }
    let colours = settings["filament_colour"]
        .as_array()
        .unwrap()
        .iter()
        .map(|value| value.as_str().unwrap().to_owned())
        .collect();
    let mut object_extruder = None;
    let mut part_extruder = None;
    for line in model_settings.lines() {
        if let Some(rest) = line.strip_prefix("    <metadata key=\"extruder\" value=\"") {
            object_extruder = rest.trim_end_matches("\"/>").parse().ok();
        } else if let Some(rest) = line.strip_prefix("      <metadata key=\"extruder\" value=\"") {
            part_extruder = rest.trim_end_matches("\"/>").parse().ok();
        }
    }
    (painted, colours, object_extruder, part_extruder)
}

#[derive(Debug, PartialEq)]
pub struct ArchiveGeometry {
    vertices: Vec<[f64; 3]>,
    triangles: Vec<[u64; 3]>,
    matrix: Vec<f64>,
    instance: Vec<f64>,
    source_offset: Vec<f64>,
}

fn attr_number(rest: &str, key: &str) -> f64 {
    let start = rest.find(key).unwrap() + key.len();
    let end = rest[start..].find('"').unwrap();
    rest[start..start + end].parse().unwrap()
}

fn parse_model(text: &str) -> (Vec<[f64; 3]>, Vec<[u64; 3]>) {
    let mut vertices = Vec::new();
    let mut triangles = Vec::new();
    for line in text.lines().map(str::trim) {
        if let Some(rest) = line.strip_prefix("<vertex ") {
            vertices.push([
                attr_number(rest, "x=\""),
                attr_number(rest, "y=\""),
                attr_number(rest, "z=\""),
            ]);
        }
        if let Some(rest) = line.strip_prefix("<triangle ") {
            triangles.push([
                attr_number(rest, "v1=\"") as u64,
                attr_number(rest, "v2=\"") as u64,
                attr_number(rest, "v3=\"") as u64,
            ]);
        }
    }
    (vertices, triangles)
}

fn quoted_numbers(line: &str) -> Vec<f64> {
    let value = line.split("value=\"").nth(1).unwrap();
    value[..value.find('"').unwrap()]
        .split_whitespace()
        .map(|item| item.parse().unwrap())
        .collect()
}

fn parse_settings(text: &str) -> (Vec<f64>, Vec<f64>) {
    let mut matrix = Vec::new();
    let mut source_offset = Vec::new();
    for line in text.lines() {
        if line.contains("key=\"matrix\"") {
            matrix = quoted_numbers(line);
        }
        if line.contains("key=\"source_offset_") {
            source_offset.extend(quoted_numbers(line));
        }
    }
    (matrix, source_offset)
}

fn parse_instance(text: &str) -> Vec<f64> {
    let Some(rest) = text
        .lines()
        .find_map(|line| line.trim().strip_prefix("<item "))
    else {
        return Vec::new();
    };
    let value = rest.split("transform=\"").nth(1).unwrap();
    value[..value.find('"').unwrap()]
        .split_whitespace()
        .map(|item| item.parse().unwrap())
        .collect()
}

pub fn archive_geometry(bytes: &[u8]) -> ArchiveGeometry {
    let mut archive = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut geometry = ArchiveGeometry {
        vertices: Vec::new(),
        triangles: Vec::new(),
        matrix: Vec::new(),
        instance: Vec::new(),
        source_offset: Vec::new(),
    };
    for index in 0..archive.len() {
        let mut member = archive.by_index(index).unwrap();
        let name = member.name().to_owned();
        if !name.starts_with("3D/Objects/")
            && name != "Metadata/model_settings.config"
            && name != "3D/3dmodel.model"
        {
            continue;
        }
        let mut text = String::new();
        member.read_to_string(&mut text).unwrap();
        if name.starts_with("3D/Objects/") {
            let (vertices, triangles) = parse_model(&text);
            geometry.vertices = vertices;
            geometry.triangles = triangles;
        } else if name == "Metadata/model_settings.config" {
            (geometry.matrix, geometry.source_offset) = parse_settings(&text);
        } else {
            geometry.instance = parse_instance(&text);
        }
    }
    geometry
}
