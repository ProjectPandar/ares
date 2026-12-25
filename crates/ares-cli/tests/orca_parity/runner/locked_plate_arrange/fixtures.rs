use std::fs;
use std::io::{Cursor, Read, Write};
use std::path::Path;

use super::super::first_3mf_open_errors::{Observation, observe};
use crate::{orca_job_appdir, runner::OrcaRunner};

const TWO_PLATES: &[u8] =
    include_bytes!("../../../../../../tests/parity/custom-gcode-overview/two-plates.3mf");

pub(super) struct Placement {
    pub(super) plate: u32,
    pub(super) x: f64,
    pub(super) y: f64,
    pub(super) listed_plate: Option<u32>,
}

impl Placement {
    pub(super) const fn on(plate: u32, x: f64, y: f64) -> Self {
        Self {
            plate,
            x,
            y,
            listed_plate: Some(plate),
        }
    }

    pub(super) const fn listed(mut self, plate: Option<u32>) -> Self {
        self.listed_plate = plate;
        self
    }
}

pub(super) struct ProjectSpec<'a> {
    pub(super) placements: &'a [Placement],
    pub(super) locked_plates: &'a [u32],
    pub(super) plate_names: &'a [(u32, &'a str)],
}

pub(super) fn build_project(spec: &ProjectSpec<'_>) -> Vec<u8> {
    let mut input = zip::ZipArchive::new(Cursor::new(TWO_PLATES)).unwrap();
    let mut object_path = String::new();
    let mut entries = Vec::new();
    for index in 0..input.len() {
        let mut member = input.by_index(index).unwrap();
        let name = member.name().to_owned();
        if name == "Metadata/custom_gcode_per_layer.xml" {
            continue;
        }
        if name.starts_with("3D/Objects/") && name.ends_with(".model") {
            object_path = format!("/{name}");
        }
        let compression = member.compression();
        let mut data = Vec::new();
        member.read_to_end(&mut data).unwrap();
        entries.push((name, compression, data));
    }
    assert!(!object_path.is_empty(), "missing sub-model in base fixture");

    let model_xml = render_model_xml(spec, &object_path);
    let model_settings = render_model_settings(spec);

    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, compression, mut data) in entries {
        if name == "3D/3dmodel.model" {
            data = model_xml.as_bytes().to_vec();
        } else if name == "Metadata/model_settings.config" {
            data = model_settings.as_bytes().to_vec();
        }
        let options = zip::write::SimpleFileOptions::default().compression_method(compression);
        output.start_file(name, options).unwrap();
        output.write_all(&data).unwrap();
    }
    output.finish().unwrap().into_inner()
}

fn render_model_xml(spec: &ProjectSpec<'_>, object_path: &str) -> String {
    let mut xml = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <model unit=\"millimeter\" xml:lang=\"en-US\" \
         xmlns=\"http://schemas.microsoft.com/3dmanufacturing/core/2015/02\" \
         xmlns:BambuStudio=\"http://schemas.bambulab.com/package/2021\" \
         xmlns:p=\"http://schemas.microsoft.com/3dmanufacturing/production/2015/06\" \
         requiredextensions=\"p\">\n\
         \x20<metadata name=\"Application\">OrcaSlicer-2.5.0</metadata>\n\
         \x20<metadata name=\"BambuStudio:3mfVersion\">1</metadata>\n\
         \x20<resources>\n",
    );
    for idx in 0..spec.placements.len() {
        let oid = 2 + idx;
        xml.push_str(&format!(
            "  <object id=\"{oid}\" p:UUID=\"000000{oid:02x}-61cb-4c03-9d28-80fed5dfa1dc\" type=\"model\">\n\
             \x20  <components>\n\
             \x20   <component p:path=\"{object_path}\" objectid=\"1\" \
             p:UUID=\"00{oid:02x}0000-b206-40ff-9872-83e8017abed1\" transform=\"1 0 0 0 1 0 0 0 1 0 0 0\"/>\n\
             \x20  </components>\n\
             \x20 </object>\n"
        ));
    }
    xml.push_str(" </resources>\n <build p:UUID=\"2c7c17d8-22b5-4d84-8835-1976022ea369\">\n");
    for (idx, p) in spec.placements.iter().enumerate() {
        let oid = 2 + idx;
        let uuid = oid + 10;
        xml.push_str(&format!(
            "  <item objectid=\"{oid}\" p:UUID=\"000000{uuid:02x}-b1ec-4553-aec9-835e5b724bb4\" \
             transform=\"1 0 0 0 1 0 0 0 1 {} {} 5\" printable=\"1\" auto_drop=\"1\"/>\n",
            p.x, p.y
        ));
    }
    xml.push_str(" </build>\n</model>\n");
    xml
}

fn render_model_settings(spec: &ProjectSpec<'_>) -> String {
    let max_plate = spec.placements.iter().map(|p| p.plate).max().unwrap_or(1);
    let mut xml = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<config>\n");
    for idx in 0..spec.placements.len() {
        let oid = 2 + idx;
        let label = idx + 1;
        xml.push_str(&format!(
            "  <object id=\"{oid}\">\n\
             \x20   <metadata key=\"name\" value=\"cube_{label}.stl\"/>\n\
             \x20   <metadata key=\"extruder\" value=\"1\"/>\n\
             \x20   <part id=\"1\" subtype=\"normal_part\">\n\
             \x20     <metadata key=\"name\" value=\"cube_{label}.stl\"/>\n\
             \x20     <metadata key=\"matrix\" value=\"1 0 0 0 0 1 0 0 0 0 1 0 0 0 0 1\"/>\n\
             \x20     <metadata key=\"source_file\" value=\"cube10.stl\"/>\n\
             \x20     <metadata key=\"source_object_id\" value=\"0\"/>\n\
             \x20     <metadata key=\"source_volume_id\" value=\"0\"/>\n\
             \x20     <metadata key=\"source_offset_x\" value=\"0\"/>\n\
             \x20     <metadata key=\"source_offset_y\" value=\"0\"/>\n\
             \x20     <metadata key=\"source_offset_z\" value=\"0\"/>\n\
             \x20     <mesh_stat edges_fixed=\"0\" degenerate_facets=\"0\" facets_removed=\"0\" \
             facets_reversed=\"0\" backwards_edges=\"0\"/>\n\
             \x20   </part>\n\
             \x20 </object>\n"
        ));
    }
    for pid in 1..=max_plate {
        let locked = spec.locked_plates.contains(&pid);
        let name = spec
            .plate_names
            .iter()
            .find_map(|(id, name)| (*id == pid).then_some(*name))
            .unwrap_or("");
        xml.push_str(&format!(
            "  <plate>\n\
             \x20   <metadata key=\"plater_id\" value=\"{pid}\"/>\n\
             \x20   <metadata key=\"plater_name\" value=\"{name}\"/>\n\
             \x20   <metadata key=\"locked\" value=\"{locked}\"/>\n\
             \x20   <metadata key=\"filament_map_mode\" value=\"Auto For Flush\"/>\n\
             \x20   <metadata key=\"gcode_file\" value=\"\"/>\n"
        ));
        for (idx, p) in spec.placements.iter().enumerate() {
            if p.listed_plate == Some(pid) {
                let oid = 2 + idx;
                let ident = 14 + idx;
                xml.push_str(&format!(
                    "    <model_instance>\n\
                     \x20     <metadata key=\"object_id\" value=\"{oid}\"/>\n\
                     \x20     <metadata key=\"instance_id\" value=\"0\"/>\n\
                     \x20     <metadata key=\"identify_id\" value=\"{ident}\"/>\n\
                     \x20   </model_instance>\n"
                ));
            }
        }
        xml.push_str("  </plate>\n");
    }
    xml.push_str("  <assemble>\n  </assemble>\n</config>\n");
    xml
}

fn sort_model_settings_objects(xml: &str) -> String {
    let Some(first) = xml.find("  <object ") else {
        return xml.to_owned();
    };
    let Some(after) = xml
        .rfind("</object>\n")
        .map(|pos| pos + "</object>\n".len())
    else {
        return xml.to_owned();
    };
    let mut blocks: Vec<(u32, &str)> = Vec::new();
    let mut rest = &xml[first..after];
    while !rest.is_empty() {
        let end = rest.find("</object>\n").unwrap() + "</object>\n".len();
        let block = &rest[..end];
        let id = block
            .split("id=\"")
            .nth(1)
            .and_then(|s| s.split('"').next())
            .and_then(|s| s.parse::<u32>().ok())
            .unwrap_or(0);
        blocks.push((id, block));
        rest = &rest[end..];
    }
    blocks.sort_by_key(|(id, _)| *id);
    let mut out = String::with_capacity(xml.len());
    out.push_str(&xml[..first]);
    for (_, block) in blocks {
        out.push_str(block);
    }
    out.push_str(&xml[after..]);
    out
}

fn canonicalize_model_settings(
    root: &Path,
    (fixture, route, lane): (&str, &str, &str),
    obs: &mut Observation,
) {
    let cwd = root.join("run").join(fixture).join(route).join(lane);
    for (key, digest) in &mut obs.contents {
        if let Some(rel) = key.strip_suffix("!Metadata/model_settings.config") {
            let bytes = fs::read(cwd.join(rel)).unwrap();
            let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
            let mut member = zip.by_name("Metadata/model_settings.config").unwrap();
            let mut text = String::new();
            member.read_to_string(&mut text).unwrap();
            let canonical = sort_model_settings_objects(&text);
            *digest = crate::runner::native_api_cli::sha(canonical.as_bytes());
        }
    }
}

pub(super) fn run_matrix(
    prefix: &str,
    cases: Vec<(&'static str, Vec<u8>)>,
    rows: &[(&'static str, &'static str, &[&str])],
) -> Vec<(String, String, Observation)> {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return Vec::new();
    };
    let root = tempfile::Builder::new()
        .prefix(prefix)
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let inputs = root.join("in");
    fs::create_dir(&inputs).unwrap();
    let paths: Vec<(&str, std::path::PathBuf)> = cases
        .into_iter()
        .map(|(name, bytes)| {
            let path = inputs.join(format!("{name}.3mf"));
            fs::write(&path, bytes).unwrap();
            (name, path)
        })
        .collect();
    let job = orca_job_appdir::job_appdir(root.join("native-job"));
    let mut results = Vec::new();
    for &(fixture, route, args) in rows {
        let input = &paths.iter().find(|(name, _)| *name == fixture).unwrap().1;
        let mut native = observe(
            runner.bin(),
            (&root, &job),
            (fixture, route, "native"),
            args,
            input,
        );
        let mut ares = observe(
            Path::new(env!("CARGO_BIN_EXE_ares")),
            (&root, &job),
            (fixture, route, "ares"),
            args,
            input,
        );
        canonicalize_model_settings(&root, (fixture, route, "native"), &mut native);
        canonicalize_model_settings(&root, (fixture, route, "ares"), &mut ares);
        assert_eq!(native, ares, "fixture {fixture} route {route} at {root:?}");
        results.push((fixture.to_owned(), route.to_owned(), native));
    }
    results
}
