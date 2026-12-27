//! Belt printer 3MF fixtures derived from the parity project fixtures.

use regex::Regex;
use serde_json::Value;
use std::io::{Cursor, Read, Write};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

pub(super) const ALONG_REVERSE: &[u8] =
    include_bytes!("../../../../../tests/parity/belt-placement/along-reverse.3mf");
pub(super) const TWO_PART_RENAMED: &[u8] =
    include_bytes!("../../../../../tests/parity/belt-placement/two-part-renamed.3mf");

pub(super) struct PlateSpec {
    pub(super) plates: usize,
    pub(super) local: (f64, f64),
    pub(super) edits: Vec<(String, Value)>,
}

pub(super) fn build(source: &[u8], spec: PlateSpec) -> Vec<u8> {
    let mut archive = ZipArchive::new(Cursor::new(source)).unwrap();
    let mut entries = Vec::new();
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        entries.push((entry.name().to_owned(), bytes, entry.compression()));
    }
    let index_of = |entries: &[(String, Vec<u8>, zip::CompressionMethod)], name: &str| {
        entries
            .iter()
            .position(|(entry, _, _)| entry == name)
            .unwrap()
    };
    let settings_pos = index_of(&entries, "Metadata/project_settings.config");
    let mut settings: Value = serde_json::from_slice(&entries[settings_pos].1).unwrap();
    for (key, value) in &spec.edits {
        settings[key.as_str()] = value.clone();
    }
    let points: Vec<(f64, f64)> = settings["printable_area"]
        .as_array()
        .unwrap()
        .iter()
        .map(|point| {
            let (x, y) = point.as_str().unwrap().split_once('x').unwrap();
            (x.parse().unwrap(), y.parse().unwrap())
        })
        .collect();
    let min_x = points.iter().map(|p| p.0).fold(f64::INFINITY, f64::min);
    let max_x = points.iter().map(|p| p.0).fold(f64::NEG_INFINITY, f64::max);
    let min_y = points.iter().map(|p| p.1).fold(f64::INFINITY, f64::min);
    let max_y = points.iter().map(|p| p.1).fold(f64::NEG_INFINITY, f64::max);
    let (width, depth) = (max_x - min_x, max_y - min_y);
    let root = (spec.plates as f64).sqrt();
    let rounded = root.round();
    let cols = if root > rounded {
        rounded as usize + 1
    } else {
        rounded as usize
    };
    let origin = |index: usize| {
        (
            (index % cols) as f64 * width * 1.2,
            -((index / cols) as f64 * depth * 1.2),
        )
    };

    let model_pos = index_of(&entries, "3D/3dmodel.model");
    let model = String::from_utf8(entries[model_pos].1.clone()).unwrap();
    let item = Regex::new(r"<item\b[^>]*?/>")
        .unwrap()
        .find(&model)
        .unwrap()
        .as_str()
        .to_owned();
    let model_settings_pos = index_of(&entries, "Metadata/model_settings.config");
    let model_settings = String::from_utf8(entries[model_settings_pos].1.clone()).unwrap();
    let plate_block = Regex::new(r"(?s)<plate>.*?</plate>")
        .unwrap()
        .find(&model_settings)
        .unwrap()
        .as_str()
        .to_owned();
    let instance = Regex::new(r"(?s)<model_instance>.*?</model_instance>")
        .unwrap()
        .find(&plate_block)
        .unwrap()
        .as_str()
        .to_owned();
    let transform_re = Regex::new(r#"transform="[^"]*""#).unwrap();
    let mut build_items = Vec::new();
    let mut assigned = vec![0usize; spec.plates];
    for (ordinal, plate) in (0..spec.plates).rev().enumerate() {
        assigned[plate] = ordinal;
        let (ox, oy) = origin(plate);
        let (x, y) = (spec.local.0 + ox, spec.local.1 + oy);
        let transform = format!(r#"transform="1 0 0 0 1 0 0 0 1 {x} {y} 0""#);
        build_items.push(transform_re.replace(&item, transform).into_owned());
    }
    let build_re = Regex::new(r"(?s)(<build\b[^>]*>).*?(</build>)").unwrap();
    let model = build_re
        .replace(&model, |caps: &regex::Captures<'_>| {
            format!("{}{}{}", &caps[1], build_items.join("\n  "), &caps[2])
        })
        .into_owned();

    let instance_re = Regex::new(r"(?s)<model_instance>.*?</model_instance>").unwrap();
    let base_plate = instance_re.replace_all(&plate_block, "");
    let plater_re = Regex::new(r#"<metadata key="plater_id" value="\d+"\s*/>"#).unwrap();
    let instance_id_re = Regex::new(r#"instance_id" value="\d+""#).unwrap();
    let identify_id_re = Regex::new(r#"identify_id" value="\d+""#).unwrap();
    let mut new_blocks = Vec::new();
    for (plate, &slot) in assigned.iter().enumerate() {
        let mut block = plater_re
            .replacen(
                &base_plate,
                1,
                format!(r#"<metadata key="plater_id" value="{}"/>"#, plate + 1),
            )
            .into_owned();
        let instance = instance_id_re
            .replace(&instance, format!(r#"instance_id" value="{slot}""#))
            .into_owned();
        let instance = identify_id_re
            .replace(
                &instance,
                format!(r#"identify_id" value="{}""#, 10000 + 5000 * plate),
            )
            .into_owned();
        let at = block.rfind("</plate>").unwrap();
        block.insert_str(at, &format!("{instance}\n  "));
        new_blocks.push(block);
    }
    let model_settings = model_settings.replacen(&plate_block, &new_blocks.join("\n  "), 1);

    for (name, bytes, _) in &mut entries {
        if name == "3D/3dmodel.model" {
            *bytes = model.as_bytes().to_vec();
        } else if name == "Metadata/model_settings.config" {
            *bytes = model_settings.as_bytes().to_vec();
        } else if name == "Metadata/project_settings.config" {
            *bytes = serde_json::to_vec(&settings).unwrap();
        } else if name == "Metadata/filament_sequence.json" {
            *bytes = extend_sequence(bytes, spec.plates);
        }
    }
    let mut output = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, bytes, compression) in entries {
        let options = SimpleFileOptions::default().compression_method(compression);
        output.start_file(name, options).unwrap();
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}

pub(super) fn edit_settings(source: &[u8], edits: &[(&str, Value)]) -> Vec<u8> {
    let mut archive = ZipArchive::new(Cursor::new(source)).unwrap();
    let mut entries = Vec::new();
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        let mut data = (entry.name().to_owned(), bytes, entry.compression());
        if data.0 == "Metadata/project_settings.config" {
            let mut settings: Value = serde_json::from_slice(&data.1).unwrap();
            for (key, value) in edits {
                settings[*key] = value.clone();
            }
            data.1 = serde_json::to_vec(&settings).unwrap();
        }
        entries.push(data);
    }
    let mut output = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, bytes, compression) in entries {
        let options = SimpleFileOptions::default().compression_method(compression);
        output.start_file(name, options).unwrap();
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}

fn extend_sequence(bytes: &[u8], plates: usize) -> Vec<u8> {
    let mut sequence: Value = serde_json::from_slice(bytes).unwrap();
    if let Some(object) = sequence.as_object_mut()
        && let Some(first) = object.get("plate_1").cloned()
    {
        for plate in 2..=plates {
            object.insert(format!("plate_{plate}"), first.clone());
        }
    }
    serde_json::to_vec(&sequence).unwrap()
}
