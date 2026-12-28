//! PrintObjectSlice.cpp:1194,1302 & ClipperUtils.cpp:704-711,490-495:
//! painted base-extruder `mine` cleanup uses `opening_paths` (`c2_offset2_closed`
//! to `Paths64`), avoiding the `PolyTree64` roundtrip of `opening_ex`.

use std::{
    f64::consts::TAU,
    fmt::Write as _,
    io::{Cursor, Read, Write},
};

use serde_json::{Value, json};

use crate::{OrcaRunner, runner::native_api_cli::NativeCase};

const BASE: &[u8] =
    include_bytes!("../../../../../tests/parity/interface-shells/two-region-prism.3mf");

#[test]
fn painted_base_region_opening_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let project = split_four_color_cylinder_project();
    let case = NativeCase::slice(&runner, &project, "painted-base-opening-");
    case.compare(ares_core::GenerationMetadata::deterministic(
        1980, 1, 1, 0, 0, 0,
    ));
}

fn split_four_color_cylinder_project() -> Vec<u8> {
    let mut source = zip::ZipArchive::new(Cursor::new(BASE)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..source.len() {
        let mut file = source.by_index(index).unwrap();
        if file.name() == "3D/Objects/overlay-box.stl_2.model" {
            continue;
        }
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).unwrap();
        match file.name() {
            "Metadata/project_settings.config" => {
                bytes = four_filament_settings(&bytes);
            }
            "3D/3dmodel.model" => {
                bytes = remove_overlay_tag(bytes, "<component ", "overlay-box.stl_2.model", "/>");
            }
            "3D/_rels/3dmodel.model.rels" => {
                bytes =
                    remove_overlay_tag(bytes, "<Relationship ", "overlay-box.stl_2.model", "/>");
            }
            "Metadata/model_settings.config" => {
                bytes = remove_overlay_tag(bytes, "<part id=\"2\"", "overlay-box.stl", "</part>");
            }
            "3D/Objects/base-box.stl_1.model" => {
                let mut xml = String::from_utf8(bytes).unwrap();
                let start = xml.find("<mesh>").unwrap();
                let end = xml.find("</mesh>").unwrap() + "</mesh>".len();
                xml.replace_range(start..end, &split_cylinder_mesh());
                bytes = xml.into_bytes();
            }
            _ => {}
        }
        output
            .start_file(file.name(), zip::write::SimpleFileOptions::DEFAULT)
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}

fn four_filament_settings(bytes: &[u8]) -> Vec<u8> {
    let mut config: Value = serde_json::from_slice(bytes).unwrap();
    let map = config.as_object_mut().unwrap();
    for (key, value) in map.iter_mut() {
        if let Some(items) = value.as_array_mut()
            && items.len() == 2
            && !matches!(
                key.as_str(),
                "bed_exclude_area"
                    | "printable_area"
                    | "thumbnails"
                    | "flush_volumes_matrix"
                    | "flush_volumes_vector"
                    | "extruder_offset"
            )
        {
            let first = items[0].clone();
            let second = items[1].clone();
            items.push(first);
            items.push(second);
        }
    }
    if let Some(group) = map.get_mut("inherits_group").and_then(Value::as_array_mut)
        && group.len() == 4
    {
        let f1 = group[2].clone();
        let f2 = group[3].clone();
        group.push(f1);
        group.push(f2);
    }
    map.insert("enable_prime_tower".into(), json!("0"));
    map.insert("top_color_penetration_layers".into(), json!("0"));
    map.insert("bottom_color_penetration_layers".into(), json!("0"));
    map.insert("filter_out_gap_fill".into(), json!("10"));
    map.insert("sparse_infill_density".into(), json!("0%"));
    map.insert("flush_volumes_matrix".into(), json!(vec!["0"; 16]));
    map.insert("flush_volumes_vector".into(), json!(vec!["140"; 8]));
    serde_json::to_vec(&config).unwrap()
}

fn remove_overlay_tag(bytes: Vec<u8>, start_tag: &str, needle: &str, end_tag: &str) -> Vec<u8> {
    let mut xml = String::from_utf8(bytes).unwrap();
    let marker = xml.find(needle).unwrap();
    let start = xml[..marker].rfind(start_tag).unwrap();
    let end = xml[marker..].find(end_tag).unwrap() + marker + end_tag.len();
    xml.replace_range(start..end, "");
    xml.into_bytes()
}

fn split_cylinder_mesh() -> String {
    const SIDES: usize = 8;
    const RADIUS: f64 = 10.0;
    const HEIGHT: f64 = 4.0;

    let mut verts = Vec::with_capacity(2 * SIDES + 2);
    for z in [0.0, HEIGHT] {
        for side in 0..SIDES {
            let angle = TAU * (side as f64) / (SIDES as f64);
            verts.push([RADIUS * angle.cos(), RADIUS * angle.sin(), z]);
        }
    }
    let bot_center = verts.len();
    verts.push([0.0, 0.0, 0.0]);
    let top_center = verts.len();
    verts.push([0.0, 0.0, HEIGHT]);

    let mut mesh = String::from("<mesh><vertices>");
    for [x, y, z] in &verts {
        write!(mesh, "<vertex x=\"{x:.6}\" y=\"{y:.6}\" z=\"{z:.6}\"/>").unwrap();
    }
    mesh.push_str("</vertices><triangles>");
    for side in 0..SIDES {
        let next = (side + 1) % SIDES;
        write!(
            mesh,
            "<triangle v1=\"{side}\" v2=\"{next}\" v3=\"{}\" paint_color=\"480C1C3\"/>",
            SIDES + next
        )
        .unwrap();
        write!(
            mesh,
            "<triangle v1=\"{side}\" v2=\"{}\" v3=\"{}\" paint_color=\"480C1C3\"/>",
            SIDES + next,
            SIDES + side
        )
        .unwrap();
        write!(
            mesh,
            "<triangle v1=\"{bot_center}\" v2=\"{next}\" v3=\"{side}\" paint_color=\"0C\"/>"
        )
        .unwrap();
        write!(
            mesh,
            "<triangle v1=\"{top_center}\" v2=\"{}\" v3=\"{}\" paint_color=\"8\"/>",
            SIDES + side,
            SIDES + next
        )
        .unwrap();
    }
    mesh.push_str("</triangles></mesh>");
    mesh
}
