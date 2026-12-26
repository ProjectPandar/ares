use super::{compare_slice, temp_root};

use std::{ffi::OsString, fs, io::Write, path::Path};

use serde_json::json;
use zip::write::SimpleFileOptions;

use crate::{load_settings_cli::preset_files, runner::OrcaRunner};

fn box_model_xml(obj_id: usize, h: f32) -> String {
    let verts = [
        (0.0, 0.0, 0.0),
        (16.0, 0.0, 0.0),
        (16.0, 16.0, 0.0),
        (0.0, 16.0, 0.0),
        (0.0, 0.0, h),
        (16.0, 0.0, h),
        (16.0, 16.0, h),
        (0.0, 16.0, h),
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

fn write_two_object_plate_3mf(path: &Path) {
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
        <Relationship Target=\"/3D/Objects/obj1.model\" Id=\"rel-1\" Type=\"http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel\"/>\n\
        <Relationship Target=\"/3D/Objects/obj2.model\" Id=\"rel-2\" Type=\"http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel\"/>\n\
        </Relationships>\n";
    zip.start_file("3D/_rels/3dmodel.model.rels", opts).unwrap();
    zip.write_all(model_rels.as_bytes()).unwrap();

    for (id, name) in [(1, "3D/Objects/obj1.model"), (2, "3D/Objects/obj2.model")] {
        zip.start_file(name, opts).unwrap();
        zip.write_all(box_model_xml(id, 14.0).as_bytes()).unwrap();
    }

    let root_model = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
        <model unit=\"millimeter\" xml:lang=\"en-US\" \
        xmlns=\"http://schemas.microsoft.com/3dmanufacturing/core/2015/02\" \
        xmlns:BambuStudio=\"http://schemas.bambulab.com/package/2021\" \
        xmlns:p=\"http://schemas.microsoft.com/3dmanufacturing/production/2015/06\" \
        requiredextensions=\"p\">\n\
        <metadata name=\"BambuStudio:3mfVersion\">1</metadata>\n\
        <resources>\n\
        <object id=\"3\" p:UUID=\"00020000-0000-4000-8000-000000000003\" type=\"model\">\n\
          <components><component p:path=\"/3D/Objects/obj1.model\" objectid=\"1\" transform=\"1 0 0 0 1 0 0 0 1 0 0 0\"/></components>\n\
        </object>\n\
        <object id=\"4\" p:UUID=\"00020000-0000-4000-8000-000000000004\" type=\"model\">\n\
          <components><component p:path=\"/3D/Objects/obj2.model\" objectid=\"2\" transform=\"1 0 0 0 1 0 0 0 1 0 0 0\"/></components>\n\
        </object>\n\
        </resources>\n\
        <build p:UUID=\"00030000-0000-4000-8000-000000000001\">\n\
          <item objectid=\"3\" p:UUID=\"00040000-0000-4000-8000-000000000001\" transform=\"1 0 0 0 1 0 0 0 1 60 60 0\" printable=\"1\"/>\n\
          <item objectid=\"4\" p:UUID=\"00040000-0000-4000-8000-000000000002\" transform=\"1 0 0 0 1 0 0 0 1 180 180 0\" printable=\"1\"/>\n\
        </build>\n\
        </model>\n";
    zip.start_file("3D/3dmodel.model", opts).unwrap();
    zip.write_all(root_model.as_bytes()).unwrap();

    let model_settings = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
        <config>\n\
          <object id=\"3\"><metadata key=\"name\" value=\"box1\"/><part id=\"1\" subtype=\"normal_part\"><metadata key=\"name\" value=\"box1\"/></part></object>\n\
          <object id=\"4\"><metadata key=\"name\" value=\"box2\"/><part id=\"2\" subtype=\"normal_part\"><metadata key=\"name\" value=\"box2\"/></part></object>\n\
          <plate><metadata key=\"plater_id\" value=\"1\"/><metadata key=\"plater_name\" value=\"\"/>\n\
            <model_instance><metadata key=\"object_id\" value=\"3\"/><metadata key=\"instance_id\" value=\"0\"/><metadata key=\"identify_id\" value=\"101\"/></model_instance>\n\
            <model_instance><metadata key=\"object_id\" value=\"4\"/><metadata key=\"instance_id\" value=\"0\"/><metadata key=\"identify_id\" value=\"102\"/></model_instance>\n\
          </plate>\n\
        </config>\n";
    zip.start_file("Metadata/model_settings.config", opts)
        .unwrap();
    zip.write_all(model_settings.as_bytes()).unwrap();
    zip.finish().unwrap();
}

fn run_by_object_spiral_case(label: &str, printer: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root(&format!("by-object-spiral-lift-{label}-"));
    let presets = preset_files(&root, "BBL", printer);
    let mut process: serde_json::Value =
        serde_json::from_slice(&fs::read(&presets[1]).unwrap()).unwrap();
    process["print_sequence"] = json!("by object");
    process["spiral_mode"] = json!("1");
    process["wall_loops"] = json!("1");
    process["top_shell_layers"] = json!("0");
    process["sparse_infill_density"] = json!("0%");
    process["enable_prime_tower"] = json!("0");
    process["gcode_comments"] = json!("1");
    let process_path = root.join("process.json");
    fs::write(&process_path, serde_json::to_vec(&process).unwrap()).unwrap();
    let project = root.join("two_boxes.3mf");
    write_two_object_plate_3mf(&project);
    let settings = format!("{};{}", presets[0], process_path.display());
    let argv: Vec<OsString> = vec![
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        "--load-settings".into(),
        settings.into(),
        "--load-filaments".into(),
        presets[2].clone().into(),
        project.into_os_string(),
    ];
    compare_slice(&runner, &root, &argv);
}

#[test]
fn by_object_spiral_transition_lift_04_matches_native() {
    run_by_object_spiral_case("04", "Bambu Lab X1 Carbon 0.4 nozzle");
}

#[test]
fn by_object_spiral_transition_lift_08_comments_matches_native() {
    run_by_object_spiral_case("08", "Bambu Lab X1 Carbon 0.8 nozzle");
}
