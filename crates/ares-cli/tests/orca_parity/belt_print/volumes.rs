use std::{
    fmt::Write as _,
    io::{Cursor, Read, Write as _},
};

use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

#[path = "volumes/stock_multipart_copies.rs"]
mod stock_multipart_copies;
#[path = "volumes/stock_multipart_region_overrides.rs"]
mod stock_multipart_region_overrides;
#[path = "volumes/stock_multipart_slots.rs"]
mod stock_multipart_slots;

const CUBE_MESH: &str = "3D/Objects/cube10.stl_1.model";
const ACROSS: &[u8] = include_bytes!("../../../../../tests/parity/belt-placement/across.3mf");
const PLACEMENT_VOLUME: Volume = Volume {
    subtype: "normal_part",
    scale: [1.0; 3],
    offset: [2.0, 6.0, 0.0],
    options: &[("wall_loops", "3")],
};
const PARTITION_LAYER: &str = "76.2965";
const STOCK_IR3_CONTROL: &[u8] =
    include_bytes!("../../../../../tests/parity/belt-placement/ir3-v2-single-part.3mf");
const STOCK_IR3_NEGATIVE: &[u8] =
    include_bytes!("../../../../../tests/parity/belt-placement/ir3-v2-negative-volume.3mf");
const STOCK_IR3_SECOND_NEGATIVE: &[u8] =
    include_bytes!("../../../../../tests/parity/belt-placement/ir3-v2-second-negative-volume.3mf");
const STOCK_IR3_TWO_NEGATIVES: &[u8] =
    include_bytes!("../../../../../tests/parity/belt-placement/ir3-v2-two-negative-volumes.3mf");
const PART: Volume = Volume {
    subtype: "normal_part",
    scale: [1.0, 1.0, 1.0],
    offset: [0.0, 6.0, 0.0],
    options: &[],
};
const MODIFIER: Volume = Volume {
    subtype: "modifier_part",
    scale: [0.6, 1.0, 1.0],
    offset: [4.0, 0.0, 0.0],
    options: &[("wall_loops", "4"), ("sparse_infill_density", "40%")],
};

#[test]
fn slices_overlapping_model_parts_to_the_end_of_the_belt_span() {
    compare("overlapping-parts", &[PART]);
}

#[test]
fn applies_region_settings_inside_the_belt_modifier() {
    compare("wall-modifier", &[MODIFIER]);
}

#[test]
fn applies_one_belt_modifier_to_both_model_parts() {
    compare(
        "modifier-spans-parts",
        &[
            Volume {
                offset: [8.0, 6.0, 0.0],
                ..PART
            },
            Volume {
                scale: [1.0, 1.6, 1.0],
                ..MODIFIER
            },
        ],
    );
}

#[test]
fn slices_single_part_on_stock_ir3_v2() {
    super::compare_project("stock-ir3-v2-single-part", STOCK_IR3_CONTROL.to_vec());
}

#[test]
fn cuts_negative_volume_from_single_placement_on_stock_ir3_v2() {
    super::compare_project_with_native(
        "stock-ir3-v2-negative-volume",
        STOCK_IR3_NEGATIVE.to_vec(),
        |native| {
            assert!(
                native
                    .lines()
                    .any(|line| line == "; total layer number: 41")
            );
        },
    );
}

#[test]
fn cuts_second_negative_volume_from_single_placement_on_stock_ir3_v2() {
    super::compare_project_with_native(
        "stock-ir3-v2-second-negative-volume",
        STOCK_IR3_SECOND_NEGATIVE.to_vec(),
        |native| {
            assert!(
                native
                    .lines()
                    .any(|line| line == "G1 X94.8 Y.415 Z104.505 E.00043")
            );
        },
    );
}

#[test]
fn cuts_two_negative_volumes_from_single_placement_on_stock_ir3_v2() {
    super::compare_project_with_native(
        "stock-ir3-v2-two-negative-volumes",
        STOCK_IR3_TWO_NEGATIVES.to_vec(),
        |native| {
            assert!(
                native
                    .lines()
                    .any(|line| line == "; total layer number: 41")
            );
            assert!(
                native
                    .lines()
                    .any(|line| line == "; filament used [mm] = 92.21")
            );
        },
    );
}

#[test]
fn applies_wall_modifier_after_negative_volume_on_stock_ir3_v2() {
    compare_stock_ir3_v2_cutter_and_modifier(
        "stock-ir3-v2-cutter-then-wall-modifier",
        include_bytes!(
            "../../../../../tests/parity/belt-placement/ir3-v2-cutter-then-wall-modifier.3mf"
        ),
    );
}

#[test]
fn cuts_modified_regions_with_negative_volume_on_stock_ir3_v2() {
    compare_stock_ir3_v2_cutter_and_modifier(
        "stock-ir3-v2-wall-modifier-then-cutter",
        include_bytes!(
            "../../../../../tests/parity/belt-placement/ir3-v2-wall-modifier-then-cutter.3mf"
        ),
    );
}

#[test]
fn applies_wall_modifier_without_negative_volume_on_stock_ir3_v2() {
    super::compare_project(
        "stock-ir3-v2-wall-modifier-only",
        include_bytes!("../../../../../tests/parity/belt-placement/ir3-v2-wall-modifier-only.3mf")
            .to_vec(),
    );
}

#[test]
fn slices_modifier_with_stock_wall_count_on_stock_ir3_v2() {
    super::compare_project(
        "stock-ir3-v2-modifier-stock-walls",
        include_bytes!(
            "../../../../../tests/parity/belt-placement/ir3-v2-modifier-stock-walls.3mf"
        )
        .to_vec(),
    );
}

fn compare_stock_ir3_v2_cutter_and_modifier(name: &str, project: &[u8]) {
    super::compare_project_with_native(name, project.to_vec(), |native| {
        assert!(
            native
                .lines()
                .any(|line| line == "; total layer number: 41")
        );
    });
}

#[test]
fn placement_overlapping_parts_extend_both_copies() {
    super::compare_project_with_native(
        "belt-placement-overlapping-parts",
        with_volumes(ACROSS, &[PLACEMENT_VOLUME]),
        |native| {
            let [left, right] = wall_x(native, "Outer wall", None);
            assert!(left.iter().any(|x| *x < 54.0), "extended left copy");
            assert!(right.iter().any(|x| *x < 144.0), "extended right copy");
        },
    );
}

#[test]
fn placement_modifier_partitions_both_copies() {
    let modifier = Volume {
        subtype: "modifier_part",
        ..PLACEMENT_VOLUME
    };
    super::compare_project_with_native(
        "belt-placement-modifier",
        with_volumes(ACROSS, &[modifier]),
        |native| {
            let [left, right] = wall_x(native, "Inner wall", Some(PARTITION_LAYER));
            assert!(has_x(&left, 56.082), "modifier wall in left copy");
            assert!(has_x(&right, 146.082), "modifier wall in right copy");
        },
    );
}

#[test]
fn placement_negative_volume_cuts_both_copies() {
    let cutter = Volume {
        subtype: "negative_part",
        ..PLACEMENT_VOLUME
    };
    super::compare_project_with_native(
        "belt-placement-negative",
        with_volumes(ACROSS, &[cutter]),
        |native| {
            let [left, right] = wall_x(native, "Outer wall", Some(PARTITION_LAYER));
            assert!(has_x(&left, 63.225), "cut boundary in left copy");
            assert!(has_x(&right, 153.225), "cut boundary in right copy");
            let [left, right] = wall_x(native, "Inner wall", Some(PARTITION_LAYER));
            assert!(!left.is_empty() && left.iter().all(|x| *x > 63.0));
            assert!(!right.is_empty() && right.iter().all(|x| *x > 153.0));
        },
    );
}

#[test]
fn placement_single_part_control_keeps_unmodified_walls() {
    super::compare_project_with_native(
        "belt-placement-volume-control",
        ACROSS.to_vec(),
        |native| {
            let [left, right] = wall_x(native, "Outer wall", None);
            assert!(!left.is_empty() && left.iter().all(|x| (55.0..=65.0).contains(x)));
            assert!(!right.is_empty() && right.iter().all(|x| (145.0..=155.0).contains(x)));
            let [left, right] = wall_x(native, "Outer wall", Some(PARTITION_LAYER));
            assert!(!has_x(&left, 63.225) && !has_x(&right, 153.225));
            let [left, right] = wall_x(native, "Inner wall", Some(PARTITION_LAYER));
            assert!(has_x(&left, 55.675) && has_x(&right, 145.675));
            assert!(!has_x(&left, 56.082) && !has_x(&right, 146.082));
        },
    );
}

#[test]
fn placement_volumes_with_an_unused_second_slot_match_native() {
    let input =
        super::rewrite_project(&with_volumes(ACROSS, &[PLACEMENT_VOLUME]), |name, bytes| {
            if name != "Metadata/project_settings.config" {
                return bytes;
            }
            let mut config = serde_json::from_slice(&bytes).unwrap();
            super::multi_filament::configure_filaments(&mut config, 2);
            serde_json::to_vec(&config).unwrap()
        });
    super::compare_project("placement-volume-unused-second-slot", input);
}

#[test]
fn placement_volumes_reject_support_enforcer() {
    let enforcer = Volume {
        subtype: "support_enforcer",
        ..PLACEMENT_VOLUME
    };
    let input = super::rewrite_project(&with_volumes(ACROSS, &[enforcer]), |name, bytes| {
        if name != "Metadata/project_settings.config" {
            return bytes;
        }
        let mut config: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        config["enable_support"] = serde_json::json!("1");
        serde_json::to_vec(&config).unwrap()
    });
    super::rejects_project(Some("volumes"), input);
}

#[test]
fn placement_volumes_require_model_part() {
    let input = super::rewrite_project(ACROSS, |name, bytes| {
        if name != "Metadata/model_settings.config" {
            return bytes;
        }
        let xml = std::str::from_utf8(&bytes).unwrap();
        let part = "subtype=\"normal_part\"";
        assert_eq!(xml.matches(part).count(), 1);
        xml.replace(part, "subtype=\"modifier_part\"").into_bytes()
    });
    super::rejects_project(None, input);
}

fn wall_x(gcode: &str, wall: &str, layer: Option<&str>) -> [Vec<f64>; 2] {
    let mut by_copy = [Vec::new(), Vec::new()];
    let (mut role, mut z) = ("", "");
    for line in gcode
        .lines()
        .take_while(|line| *line != "; CONFIG_BLOCK_START")
    {
        if let Some(kind) = line.strip_prefix(";TYPE:") {
            role = kind;
        }
        if let Some(height) = line.strip_prefix(";Z:") {
            z = height;
        }
        if role == wall
            && layer.is_none_or(|height| height == z)
            && super::multi_filament::extrudes(line)
            && let Some(x) = line
                .split_ascii_whitespace()
                .take_while(|word| !word.starts_with(';'))
                .find_map(|word| word.strip_prefix('X')?.parse::<f64>().ok())
        {
            by_copy[usize::from(x > 110.0)].push(x);
        }
    }
    by_copy
}

fn has_x(xs: &[f64], x: f64) -> bool {
    xs.iter().any(|value| (value - x).abs() < 0.0001)
}

pub(super) struct Volume {
    pub(super) subtype: &'static str,
    pub(super) scale: [f64; 3],
    pub(super) offset: [f64; 3],
    pub(super) options: &'static [(&'static str, &'static str)],
}

fn compare(name: &str, volumes: &[Volume]) {
    let project = super::project(true, false, &[], false);
    super::compare_project(name, with_volumes(&project, volumes));
}

pub(super) fn with_volumes(project: &[u8], volumes: &[Volume]) -> Vec<u8> {
    let mut archive = ZipArchive::new(Cursor::new(project)).unwrap();
    let mut output = ZipWriter::new(Cursor::new(Vec::new()));
    let mut mesh = String::new();
    archive
        .by_name(CUBE_MESH)
        .unwrap()
        .read_to_string(&mut mesh)
        .unwrap();

    let mut components = String::new();
    let mut relationships = String::new();
    let mut parts = String::new();
    for (index, volume) in volumes.iter().enumerate() {
        let id = index + 3;
        let path = format!("3D/Objects/belt-volume-{id}.model");
        let Volume {
            subtype,
            scale: [sx, sy, sz],
            offset: [x, y, z],
            options,
        } = volume;
        write!(components, r#"<component p:path="/{path}" objectid="{id}" transform="{sx} 0 0 0 {sy} 0 0 0 {sz} {x} {y} {z}"/>"#).unwrap();
        write!(relationships, r#"<Relationship Target="/{path}" Id="rel-{id}" Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"/>"#).unwrap();
        write!(parts, r#"<part id="{id}" subtype="{subtype}"><metadata key="name" value="volume-{id}"/><metadata key="matrix" value="{sx} 0 0 {x} 0 {sy} 0 {y} 0 0 {sz} {z} 0 0 0 1"/>"#).unwrap();
        for (key, value) in *options {
            write!(parts, r#"<metadata key="{key}" value="{value}"/>"#).unwrap();
        }
        parts.push_str("</part>");
        output
            .start_file(path, SimpleFileOptions::default())
            .unwrap();
        let model = mesh
            .replace("id=\"1\"", &format!("id=\"{id}\""))
            .replace("00010000-", &format!("{id:04}0000-"));
        output.write_all(model.as_bytes()).unwrap();
    }

    for i in 0..archive.len() {
        let mut file = archive.by_index(i).unwrap();
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).unwrap();
        let xml = match file.name() {
            "3D/3dmodel.model" => Some(("</components>", &components)),
            "3D/_rels/3dmodel.model.rels" => Some(("</Relationships>", &relationships)),
            "Metadata/model_settings.config" => Some(("</object>", &parts)),
            _ => None,
        };
        if let Some((end, insertion)) = xml {
            bytes = String::from_utf8(bytes)
                .unwrap()
                .replace(end, &format!("{insertion}{end}"))
                .into_bytes();
        }
        output
            .start_file(file.name(), SimpleFileOptions::default())
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}
