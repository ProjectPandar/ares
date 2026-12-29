use crate::runner::{OrcaRunner, application, native_api_cli::NativeCase};
use ares_core::{ConfigOverrides, GenerationMetadata, SlicerContext};
use serde_json::{Value, json};
use std::io::{Cursor, Read, Write};
use zip::write::SimpleFileOptions;

pub(super) mod mesh;

pub(super) fn rewrite_entries(source: &[u8], mut edit: impl FnMut(&str, &mut Vec<u8>)) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(Cursor::new(source)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        let name = entry.name().to_owned();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        edit(&name, &mut bytes);
        output.start_file(name, SimpleFileOptions::DEFAULT).unwrap();
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}

pub(super) fn edit_config(source: &[u8], update: impl FnOnce(&mut Value)) -> Vec<u8> {
    let mut update = Some(update);
    rewrite_entries(source, |name, bytes| {
        if name != "Metadata/project_settings.config" {
            return;
        }
        let mut config: Value = serde_json::from_slice(bytes).unwrap();
        update.take().unwrap()(&mut config);
        *bytes = serde_json::to_vec(&config).unwrap();
    })
}

pub(super) fn replace_entry(source: &[u8], target: &str, replacement: &[u8]) -> Vec<u8> {
    rewrite_entries(source, |name, bytes| {
        if name == target {
            *bytes = replacement.to_vec();
        }
    })
}

pub(super) fn find_from(text: &str, needle: &str, from: usize) -> usize {
    from + text[from..].find(needle).unwrap()
}

pub(super) fn mesh_xml(vertices: &[[f32; 3]], triangles: &[[usize; 3]]) -> Vec<u8> {
    let mut xml = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <model unit=\"millimeter\" xml:lang=\"en-US\" xmlns=\"http://schemas.microsoft.com/3dmanufacturing/core/2015/02\" xmlns:BambuStudio=\"http://schemas.bambulab.com/package/2021\" xmlns:p=\"http://schemas.microsoft.com/3dmanufacturing/production/2015/06\" requiredextensions=\"p\">\
         <resources><object id=\"1\" type=\"model\"><mesh><vertices>",
    );
    for [x, y, z] in vertices {
        xml.push_str(&format!("<vertex x=\"{x}\" y=\"{y}\" z=\"{z}\"/>"));
    }
    xml.push_str("</vertices><triangles>");
    for [a, b, c] in triangles {
        xml.push_str(&format!("<triangle v1=\"{a}\" v2=\"{b}\" v3=\"{c}\"/>"));
    }
    xml.push_str("</triangles></mesh></object></resources></model>");
    xml.into_bytes()
}

pub(super) fn custom_mesh_project(
    template: &[u8],
    mesh: (Vec<[f32; 3]>, Vec<[usize; 3]>),
    update: impl FnOnce(&mut Value),
) -> Vec<u8> {
    let replaced = replace_entry(
        template,
        "3D/Objects/ksr_fdmtest_v4.drc_2.model",
        &mesh_xml(&mesh.0, &mesh.1),
    );
    let placed = rewrite_entries(&replaced, |name, bytes| match name {
        "3D/3dmodel.model" => {
            let xml = String::from_utf8(std::mem::take(bytes)).unwrap();
            *bytes = xml
                .replace(
                    "transform=\"1 0 0 0 1 0 0 0 1 133.039205 115.992105 46\"",
                    "transform=\"1 0 0 0 1 0 0 0 1 108 108 0\"",
                )
                .into_bytes();
        }
        "Metadata/model_settings.config" => {
            let xml = String::from_utf8(std::mem::take(bytes)).unwrap();
            *bytes = xml
                .replace(
                    "<metadata key=\"source_offset_x\" value=\"128.5\"/>",
                    "<metadata key=\"source_offset_x\" value=\"0\"/>",
                )
                .replace(
                    "<metadata key=\"source_offset_y\" value=\"128.5\"/>",
                    "<metadata key=\"source_offset_y\" value=\"0\"/>",
                )
                .replace(
                    "<metadata key=\"source_offset_z\" value=\"46\"/>",
                    "<metadata key=\"source_offset_z\" value=\"0\"/>",
                )
                .into_bytes();
        }
        _ => {}
    });
    edit_config(&placed, update)
}

pub(super) fn width_project(source: &[u8], pattern: &str, bridge_width: Option<&str>) -> Vec<u8> {
    edit_config(source, |config| {
        config["nozzle_diameter"] = json!(["0.2"]);
        config["layer_height"] = json!("0.2");
        config["initial_layer_print_height"] = json!("0.2");
        config["skin_infill_line_width"] = json!("100%");
        config["skeleton_infill_line_width"] = json!("100%");
        config["thick_bridges"] = if bridge_width.is_some() {
            json!("0")
        } else {
            json!("1")
        };
        config["thick_internal_bridges"] = json!("1");
        config["sparse_infill_pattern"] = json!(pattern);
        config["enable_prime_tower"] = json!("0");
        config["enable_support"] = json!("0");
        config["skirt_loops"] = json!("0");
        if let Some(width) = bridge_width {
            config["bridge_line_width"] = json!(width);
        }
    })
}

pub(super) fn slice_native(project: &[u8], label: &str) -> String {
    let runner = OrcaRunner::from_env()
        .unwrap()
        .expect("Native oracle not configured");
    NativeCase::slice(&runner, project, label).native
}

pub(super) fn slice_ares(project: &[u8]) -> Result<String, String> {
    let root = tempfile::Builder::new()
        .prefix("orca255-ares-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let input = root.join("input.3mf");
    let output = root.join("ares.gcode");
    std::fs::write(&input, project).unwrap();
    let result = crate::runner::application::CliCommand::new(env!("CARGO_BIN_EXE_ares"))
        .args(["slice", "-o"])
        .arg(&output)
        .arg(&input)
        .output()
        .unwrap();
    if !result.status.success() {
        return Err(format!(
            "ares exit {:?}: {}{}",
            result.status.code(),
            String::from_utf8_lossy(&result.stdout),
            String::from_utf8_lossy(&result.stderr)
        ));
    }
    Ok(std::fs::read_to_string(&output).unwrap())
}

pub(super) fn slice_ares_api(project: &[u8]) -> Result<String, ares_core::SliceError> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    runtime
        .block_on(application::slice_project_plate_validated(
            project,
            GenerationMetadata::default(),
            None,
            &ConfigOverrides::default(),
            SlicerContext::new(0),
        ))
        .map(String::from_utf8)
        .map(Result::unwrap)
}

fn split_travel(line: &str) -> Option<(String, String)> {
    let mut words = line.split_whitespace();
    if words.next()? != "G1" {
        return None;
    }
    let rest = words.collect::<Vec<_>>();
    if rest.len() != 3
        || rest
            .iter()
            .any(|w| w.starts_with('E') || w.starts_with('F'))
    {
        return None;
    }
    let mut x = None;
    let mut y = None;
    let mut z = None;
    for word in rest {
        let (axis, value) = word.split_at(1);
        match axis {
            "X" => x = Some(value),
            "Y" => y = Some(value),
            "Z" => z = Some(value),
            _ => return None,
        }
    }
    Some((format!("G1 X{} Y{}", x?, y?), format!("G1 Z{}", z?)))
}

pub(super) fn normalized_executable(gcode: &str) -> Vec<String> {
    let mut output = Vec::new();
    let (mut header, mut config) = (false, false);
    for raw in gcode.lines() {
        let line = raw.trim();
        if line == "; HEADER_BLOCK_START" {
            header = true;
            continue;
        }
        if line == "; HEADER_BLOCK_END" {
            header = false;
            continue;
        }
        if line == "; CONFIG_BLOCK_START" {
            config = true;
            continue;
        }
        if line == "; CONFIG_BLOCK_END" {
            config = false;
            continue;
        }
        if header || config || line.starts_with("M73 ") || line.starts_with("; estimated ") {
            continue;
        }
        if let Some((xy, z)) = split_travel(line) {
            output.push(xy);
            output.push(z);
        } else {
            output.push(line.to_owned());
        }
    }
    output
}

pub(super) fn compare_normalized(project: &[u8], label: &str) {
    let reference = slice_native(project, label);
    let actual = slice_ares(project).unwrap_or_else(|error| panic!("{label}: {error:?}"));
    let expected = normalized_executable(&reference);
    let actual = normalized_executable(&actual);
    if expected != actual {
        let at = expected
            .iter()
            .zip(&actual)
            .position(|(a, b)| a != b)
            .unwrap_or(expected.len().min(actual.len()));
        panic!(
            "{label}: normalized body differs at line {}: expected {:?}, actual {:?} (lens {} {})",
            at + 1,
            expected.get(at),
            actual.get(at),
            expected.len(),
            actual.len()
        );
    }
}
