use super::{compare_slice, temp_root};

use std::{ffi::OsString, fs, io::Write, path::Path};

use serde_json::{Map, Value, json};
use zip::write::SimpleFileOptions;

use crate::runner::{OrcaRunner, repo_root};

fn box_model_xml(obj_id: usize, x: (f32, f32), y: (f32, f32), h: f32) -> String {
    let (x0, x1) = x;
    let (y0, y1) = y;
    let verts = [
        (x0, y0, 0.0),
        (x1, y0, 0.0),
        (x1, y1, 0.0),
        (x0, y1, 0.0),
        (x0, y0, h),
        (x1, y0, h),
        (x1, y1, h),
        (x0, y1, h),
    ];
    let tris = [
        (0, 2, 1),
        (0, 3, 2),
        (4, 5, 6),
        (4, 6, 7),
        (0, 1, 5),
        (0, 5, 4),
        (1, 2, 6),
        (1, 6, 5),
        (2, 3, 7),
        (2, 7, 6),
        (3, 0, 4),
        (3, 4, 7),
    ];
    let mut xml = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <model unit=\"millimeter\" xml:lang=\"en-US\" \
         xmlns=\"http://schemas.microsoft.com/3dmanufacturing/core/2015/02\" \
         xmlns:BambuStudio=\"http://schemas.bambulab.com/package/2021\" \
         xmlns:p=\"http://schemas.microsoft.com/3dmanufacturing/production/2015/06\" \
         requiredextensions=\"p\">\n\
         <metadata name=\"BambuStudio:3mfVersion\">1</metadata>\n\
         <resources><object id=\"{obj_id}\" p:UUID=\"00010000-0000-4000-8000-{obj_id:012}\" type=\"model\"><mesh><vertices>\n"
    );
    for (x, y, z) in verts {
        xml.push_str(&format!("<vertex x=\"{x}\" y=\"{y}\" z=\"{z}\"/>\n"));
    }
    xml.push_str("</vertices><triangles>\n");
    for (a, b, c) in tris {
        xml.push_str(&format!("<triangle v1=\"{a}\" v2=\"{b}\" v3=\"{c}\"/>\n"));
    }
    xml.push_str("</triangles></mesh></object></resources><build/></model>\n");
    xml
}

fn write_three_extruder_3mf(path: &Path) {
    let file = fs::File::create(path).unwrap();
    let mut zip = zip::ZipWriter::new(file);
    let opts = SimpleFileOptions::DEFAULT;

    let content_types = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
        <Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">\n\
        <Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>\n\
        <Default Extension=\"model\" ContentType=\"application/vnd.ms-package.3dmanufacturing-3dmodel+xml\"/>\n\
        <Default Extension=\"config\" ContentType=\"text/xml\"/>\n\
        </Types>\n";
    zip.start_file("[Content_Types].xml", opts).unwrap();
    zip.write_all(content_types.as_bytes()).unwrap();

    let root_rels = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
        <Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\n\
        <Relationship Target=\"/3D/3dmodel.model\" Id=\"rel-1\" \
        Type=\"http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel\"/>\n\
        </Relationships>\n";
    zip.start_file("_rels/.rels", opts).unwrap();
    zip.write_all(root_rels.as_bytes()).unwrap();

    let model_rels = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
        <Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\n\
        <Relationship Target=\"/3D/Objects/p1.model\" Id=\"rel-1\" Type=\"http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel\"/>\n\
        <Relationship Target=\"/3D/Objects/p2.model\" Id=\"rel-2\" Type=\"http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel\"/>\n\
        <Relationship Target=\"/3D/Objects/p3.model\" Id=\"rel-3\" Type=\"http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel\"/>\n\
        </Relationships>\n";
    zip.start_file("3D/_rels/3dmodel.model.rels", opts).unwrap();
    zip.write_all(model_rels.as_bytes()).unwrap();

    for (id, name, x0, x1) in [
        (1, "3D/Objects/p1.model", -15.0, -5.0),
        (2, "3D/Objects/p2.model", -5.0, 5.0),
        (3, "3D/Objects/p3.model", 5.0, 15.0),
    ] {
        zip.start_file(name, opts).unwrap();
        zip.write_all(box_model_xml(id, (x0, x1), (-6.0, 6.0), 0.6).as_bytes())
            .unwrap();
    }

    let main_model = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
        <model unit=\"millimeter\" xml:lang=\"en-US\" \
        xmlns=\"http://schemas.microsoft.com/3dmanufacturing/core/2015/02\" \
        xmlns:BambuStudio=\"http://schemas.bambulab.com/package/2021\" \
        xmlns:p=\"http://schemas.microsoft.com/3dmanufacturing/production/2015/06\" \
        requiredextensions=\"p\">\n\
        <metadata name=\"Application\">OrcaSlicer-2.5.0</metadata>\n\
        <metadata name=\"OrcaSlicer\">2.5.0</metadata>\n\
        <metadata name=\"BambuStudio:3mfVersion\">1</metadata>\n\
        <resources><object id=\"4\" p:UUID=\"00030000-0000-4000-8000-000000000004\" type=\"model\"><components>\n\
        <component p:path=\"/3D/Objects/p1.model\" objectid=\"1\" p:UUID=\"00020000-0000-4000-8000-000000000001\" transform=\"1 0 0 0 1 0 0 0 1 0 0 0\"/>\n\
        <component p:path=\"/3D/Objects/p2.model\" objectid=\"2\" p:UUID=\"00020000-0000-4000-8000-000000000002\" transform=\"1 0 0 0 1 0 0 0 1 0 0 0\"/>\n\
        <component p:path=\"/3D/Objects/p3.model\" objectid=\"3\" p:UUID=\"00020000-0000-4000-8000-000000000003\" transform=\"1 0 0 0 1 0 0 0 1 0 0 0\"/>\n\
        </components></object></resources>\n\
        <build p:UUID=\"2c7c17d8-22b5-4d84-8835-1976022ea369\">\n\
        <item objectid=\"4\" p:UUID=\"00040000-0000-4000-8000-000000000004\" transform=\"1 0 0 0 1 0 0 0 1 110 110 0\" printable=\"1\"/>\n\
        </build></model>\n";
    zip.start_file("3D/3dmodel.model", opts).unwrap();
    zip.write_all(main_model.as_bytes()).unwrap();

    let model_settings = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
        <config><object id=\"4\">\n\
        <metadata key=\"name\" value=\"tri_part\"/>\n\
        <metadata key=\"extruder\" value=\"1\"/>\n\
        <part id=\"1\" subtype=\"normal_part\"><metadata key=\"name\" value=\"p1\"/><metadata key=\"matrix\" value=\"1 0 0 0 0 1 0 0 0 0 1 0 0 0 0 1\"/><metadata key=\"extruder\" value=\"1\"/></part>\n\
        <part id=\"2\" subtype=\"normal_part\"><metadata key=\"name\" value=\"p2\"/><metadata key=\"matrix\" value=\"1 0 0 0 0 1 0 0 0 0 1 0 0 0 0 1\"/><metadata key=\"extruder\" value=\"2\"/></part>\n\
        <part id=\"3\" subtype=\"normal_part\"><metadata key=\"name\" value=\"p3\"/><metadata key=\"matrix\" value=\"1 0 0 0 0 1 0 0 0 0 1 0 0 0 0 1\"/><metadata key=\"extruder\" value=\"3\"/></part>\n\
        </object><plate><metadata key=\"plater_id\" value=\"1\"/><metadata key=\"locked\" value=\"false\"/>\n\
        <model_instance><metadata key=\"object_id\" value=\"4\"/><metadata key=\"instance_id\" value=\"0\"/><metadata key=\"identify_id\" value=\"100\"/></model_instance>\n\
        </plate><assemble/></config>\n";
    zip.start_file("Metadata/model_settings.config", opts)
        .unwrap();
    zip.write_all(model_settings.as_bytes()).unwrap();

    let slice_info = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
        <config><header><header_item key=\"X-BBL-Client-Type\" value=\"slicer\"/>\
        <header_item key=\"OrcaSlicer-Version\" value=\"2.5.0\"/></header></config>\n";
    zip.start_file("Metadata/slice_info.config", opts).unwrap();
    zip.write_all(slice_info.as_bytes()).unwrap();
    zip.finish().unwrap();
}

fn flatten_preset(dirs: &[&Path], file_stem: &str) -> Map<String, Value> {
    let file_name = format!("{file_stem}.json");
    let path = dirs
        .iter()
        .map(|dir| dir.join(&file_name))
        .find(|candidate| candidate.exists())
        .unwrap_or_else(|| panic!("preset {file_name} not found"));
    let raw: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    let obj = raw.as_object().unwrap();
    let mut merged = match obj.get("inherits").and_then(Value::as_str) {
        Some(parent) => flatten_preset(dirs, parent),
        None => Map::new(),
    };
    for (k, v) in obj {
        if k != "inherits" {
            merged.insert(k.clone(), v.clone());
        }
    }
    merged.insert("from".to_owned(), json!("User"));
    merged
}

fn run_case(z_hops: [&str; 3], prefix: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root(prefix);
    let profiles = repo_root().join("OrcaSlicer/resources/profiles");
    let custom = profiles.join("Custom");
    let machine_path = custom.join("machine/MyToolChanger 0.4 nozzle.json");

    let proc_dir = custom.join("process");
    let mut process = flatten_preset(&[&proc_dir], "0.20mm Standard @MyToolChanger");
    process.insert("name".to_owned(), json!("Test ToolChanger Process"));
    process.insert("enable_prime_tower".to_owned(), json!("0"));
    process.insert("skirt_loops".to_owned(), json!("0"));
    let process_path = root.join("process.json");
    fs::write(&process_path, serde_json::to_vec(&process).unwrap()).unwrap();

    let fil_custom = custom.join("filament");
    let fil_lib = profiles.join("OrcaFilamentLibrary/filament");
    let fil_base = fil_lib.join("base");
    let base_filament = flatten_preset(
        &[&fil_custom, &fil_lib, &fil_base],
        "Generic PLA @MyToolChanger",
    );
    let mut filament_paths = Vec::with_capacity(3);
    for (idx, hop) in z_hops.iter().enumerate() {
        let mut fil = base_filament.clone();
        fil.insert("name".to_owned(), json!(format!("Test Filament {idx}")));
        fil.insert("filament_retraction_length".to_owned(), json!(["0"]));
        fil.insert(
            "filament_retract_length_toolchange".to_owned(),
            json!(["0"]),
        );
        fil.insert("filament_z_hop".to_owned(), json!([hop]));
        let path = root.join(format!("filament_{idx}.json"));
        fs::write(&path, serde_json::to_vec(&fil).unwrap()).unwrap();
        filament_paths.push(path.display().to_string());
    }

    // `GCode::set_extruder` schedules a toolchange lazy lift on the outgoing
    // extruder before switching tools (`GCode.cpp:11062`,
    // `GCodeWriter.cpp:906-930, 1001-1011`), so the lift after `T1`/`T2`/`T0`
    // must use the outgoing extruder's `z_hop` rather than the incoming one's.
    let project_path = root.join("three_ext.3mf");
    write_three_extruder_3mf(&project_path);

    let argv: Vec<OsString> = [
        "--debug".into(),
        "0".into(),
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        "--load-settings".into(),
        format!("{};{}", machine_path.display(), process_path.display()).into(),
        "--load-filaments".into(),
        filament_paths.join(";").into(),
        project_path.into_os_string(),
    ]
    .into();
    compare_slice(&runner, &root, &argv);
}

#[test]
fn toolchange_deferred_lift_uses_outgoing_extruder_z_hop() {
    run_case(["0.6", "0.2", "1.0"], "sweep-pending-lift-tc-diff-");
}

#[test]
fn toolchange_deferred_lift_preserves_hop_when_incoming_z_hop_is_zero() {
    run_case(["0.6", "0.0", "1.0"], "sweep-pending-lift-tc-zero-");
}
