use std::{
    ffi::OsString,
    fs,
    io::Write,
    path::{Path, PathBuf},
};

use serde_json::{Map, Value, json};
use zip::write::SimpleFileOptions;

use crate::{
    artifacts,
    case_support::cli_no_check::run,
    runner::{OrcaRunner, repo_root},
};

pub(super) struct PresetSpec<'a> {
    pub(super) vendor: &'a str,
    pub(super) machine: &'a str,
    pub(super) process: &'a str,
    pub(super) filament: &'a str,
    pub(super) filament_count: usize,
}

pub(super) struct ExclusionCase<'a> {
    pub(super) label: &'a str,
    pub(super) preset: PresetSpec<'a>,
    pub(super) center: (f32, f32),
    pub(super) raft_only_box: bool,
    pub(super) machine_overrides: &'a [(&'a str, Value)],
    pub(super) process_overrides: &'a [(&'a str, Value)],
}

pub(super) const X1C: PresetSpec<'static> = PresetSpec {
    vendor: "BBL",
    machine: "Bambu Lab X1 Carbon 0.4 nozzle",
    process: "0.20mm Standard @BBL X1C",
    filament: "Generic PLA",
    filament_count: 1,
};

pub(super) const H2D: PresetSpec<'static> = PresetSpec {
    vendor: "BBL",
    machine: "Bambu Lab H2D 0.4 nozzle",
    process: "0.20mm Standard @BBL H2D",
    filament: "Generic PLA @BBL H2D",
    filament_count: 2,
};

pub(super) const TOOLCHANGER: PresetSpec<'static> = PresetSpec {
    vendor: "Custom",
    machine: "MyToolChanger 0.4 nozzle",
    process: "0.20mm Standard @MyToolChanger",
    filament: "Generic PLA @MyToolChanger",
    filament_count: 5,
};

fn box_tris(x: (f32, f32), y: (f32, f32), z: (f32, f32)) -> [[(f32, f32, f32); 3]; 12] {
    let v = [
        (x.0, y.0, z.0),
        (x.1, y.0, z.0),
        (x.1, y.1, z.0),
        (x.0, y.1, z.0),
        (x.0, y.0, z.1),
        (x.1, y.0, z.1),
        (x.1, y.1, z.1),
        (x.0, y.1, z.1),
    ];
    let idx = [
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
    idx.map(|(a, b, c)| [v[a], v[b], v[c]])
}

fn write_single_object_3mf(path: &Path, center: (f32, f32), raft_only_box: bool) {
    let tris: Vec<[(f32, f32, f32); 3]> = if raft_only_box {
        box_tris((-10.0, 10.0), (-10.0, 10.0), (0.0, 6.0)).into()
    } else {
        let mut t = Vec::with_capacity(24);
        t.extend(box_tris((-4.0, 4.0), (-8.0, 8.0), (0.0, 16.0)));
        t.extend(box_tris((-24.0, 24.0), (-8.0, 8.0), (16.0, 20.0)));
        t
    };
    let mut xml = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <model unit=\"millimeter\" xml:lang=\"en-US\" \
         xmlns=\"http://schemas.microsoft.com/3dmanufacturing/core/2015/02\" \
         xmlns:BambuStudio=\"http://schemas.bambulab.com/package/2021\" \
         xmlns:p=\"http://schemas.microsoft.com/3dmanufacturing/production/2015/06\" \
         requiredextensions=\"p\">\n\
         <metadata name=\"BambuStudio:3mfVersion\">1</metadata>\n\
         <resources><object id=\"1\" p:UUID=\"00010000-0000-4000-8000-000000000001\" type=\"model\"><mesh><vertices>\n",
    );
    for tri in &tris {
        for (vx, vy, vz) in tri {
            xml.push_str(&format!("<vertex x=\"{vx}\" y=\"{vy}\" z=\"{vz}\"/>\n"));
        }
    }
    xml.push_str("</vertices><triangles>\n");
    for i in 0..tris.len() {
        let b = i * 3;
        xml.push_str(&format!(
            "<triangle v1=\"{}\" v2=\"{}\" v3=\"{}\"/>\n",
            b,
            b + 1,
            b + 2
        ));
    }
    xml.push_str("</triangles></mesh></object></resources><build/></model>\n");

    let file = fs::File::create(path).unwrap();
    let mut zip = zip::ZipWriter::new(file);
    let opts = SimpleFileOptions::DEFAULT;
    zip.start_file("[Content_Types].xml", opts).unwrap();
    zip.write_all(
        b"<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
          <Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">\n\
          <Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>\n\
          <Default Extension=\"model\" ContentType=\"application/vnd.ms-package.3dmanufacturing-3dmodel+xml\"/>\n\
          <Default Extension=\"config\" ContentType=\"text/xml\"/>\n\
          </Types>\n",
    )
    .unwrap();
    zip.start_file("_rels/.rels", opts).unwrap();
    zip.write_all(
        b"<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
          <Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\n\
          <Relationship Target=\"/3D/3dmodel.model\" Id=\"rel-1\" \
          Type=\"http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel\"/>\n\
          </Relationships>\n",
    )
    .unwrap();
    zip.start_file("3D/_rels/3dmodel.model.rels", opts).unwrap();
    zip.write_all(
        b"<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
          <Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\n\
          <Relationship Target=\"/3D/Objects/obj_1.model\" Id=\"rel-1\" \
          Type=\"http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel\"/>\n\
          </Relationships>\n",
    )
    .unwrap();
    zip.start_file("3D/Objects/obj_1.model", opts).unwrap();
    zip.write_all(xml.as_bytes()).unwrap();
    let (cx, cy) = center;
    let main_model = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <model unit=\"millimeter\" xml:lang=\"en-US\" \
         xmlns=\"http://schemas.microsoft.com/3dmanufacturing/core/2015/02\" \
         xmlns:BambuStudio=\"http://schemas.bambulab.com/package/2021\" \
         xmlns:p=\"http://schemas.microsoft.com/3dmanufacturing/production/2015/06\" \
         requiredextensions=\"p\">\n\
         <metadata name=\"BambuStudio:3mfVersion\">1</metadata>\n\
         <resources><object id=\"101\" p:UUID=\"00020000-0000-4000-8000-000000000101\" type=\"model\">\n\
         <components><component p:path=\"/3D/Objects/obj_1.model\" objectid=\"1\" \
         p:UUID=\"00030000-0000-4000-8000-000000000001\" transform=\"1 0 0 0 1 0 0 0 1 0 0 0\"/></components>\n\
         </object></resources>\n\
         <build><item objectid=\"101\" p:UUID=\"00040000-0000-4000-8000-000000000101\" \
         transform=\"1 0 0 0 1 0 0 0 1 {cx} {cy} 0\" printable=\"1\"/></build></model>\n"
    );
    zip.start_file("3D/3dmodel.model", opts).unwrap();
    zip.write_all(main_model.as_bytes()).unwrap();
    zip.start_file("Metadata/model_settings.config", opts)
        .unwrap();
    zip.write_all(
        b"<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
          <config><object id=\"101\"><metadata key=\"name\" value=\"part\"/>\
          <metadata key=\"extruder\" value=\"1\"/>\
          <part id=\"1\" subtype=\"normal_part\"><metadata key=\"name\" value=\"part\"/>\
          <metadata key=\"extruder\" value=\"1\"/></part></object></config>\n",
    )
    .unwrap();
    zip.finish().unwrap();
}

fn flatten_preset(dirs: &[PathBuf], name: &str) -> Map<String, Value> {
    let path = dirs
        .iter()
        .map(|d| d.join(format!("{name}.json")))
        .find(|p| p.is_file())
        .unwrap_or_else(|| panic!("missing preset {name} in {dirs:?}"));
    let mut map: Map<String, Value> =
        serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
    let mut merged = match map.remove("inherits").and_then(|v| match v {
        Value::String(s) if !s.is_empty() => Some(s),
        _ => None,
    }) {
        Some(parent) => flatten_preset(dirs, &parent),
        None => Map::new(),
    };
    merged.append(&mut map);
    merged
}

fn write_preset(path: &Path, mut map: Map<String, Value>, overrides: &[(&str, Value)]) {
    map.insert("from".into(), json!("User"));
    for (k, v) in overrides {
        map.insert((*k).to_owned(), v.clone());
    }
    fs::write(path, serde_json::to_vec_pretty(&map).unwrap()).unwrap();
}

fn normal_gcode(path: &Path) -> String {
    fs::read_to_string(path)
        .unwrap()
        .lines()
        .filter(|line| !line.starts_with("; generated by OrcaSlicer"))
        .collect::<Vec<_>>()
        .join("\n")
}

pub(super) fn check_case(spec: &ExclusionCase<'_>) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let base = artifacts::root_from_env().unwrap_or_else(|_| std::env::temp_dir());
    fs::create_dir_all(&base).unwrap();
    let root = tempfile::Builder::new()
        .prefix(&format!("organic-tree-excl-{}-", spec.label))
        .tempdir_in(&base)
        .unwrap()
        .keep();
    let profiles = repo_root().join("OrcaSlicer/resources/profiles");
    let vendor_dir = profiles.join(spec.preset.vendor);

    let machine_dirs = [vendor_dir.join("machine")];
    let process_dirs = [vendor_dir.join("process")];
    let filament_dirs = [
        vendor_dir.join("filament"),
        vendor_dir.join("filament/base"),
        profiles.join("OrcaFilamentLibrary/filament"),
        profiles.join("OrcaFilamentLibrary/filament/base"),
    ];

    let model_path = root.join("model.3mf");
    write_single_object_3mf(&model_path, spec.center, spec.raft_only_box);

    let machine_path = root.join("machine.json");
    write_preset(
        &machine_path,
        flatten_preset(&machine_dirs, spec.preset.machine),
        spec.machine_overrides,
    );

    let process_path = root.join("process.json");
    let mut p_ov: Vec<(&str, Value)> = vec![
        ("enable_support", json!("1")),
        ("support_type", json!("tree(auto)")),
        ("support_style", json!("organic")),
        ("farthest_point_timelapse", json!("0")),
    ];
    p_ov.extend_from_slice(spec.process_overrides);
    write_preset(
        &process_path,
        flatten_preset(&process_dirs, spec.preset.process),
        &p_ov,
    );

    let fil_base = flatten_preset(&filament_dirs, spec.preset.filament);
    let mut fil_paths = Vec::with_capacity(spec.preset.filament_count);
    for i in 0..spec.preset.filament_count {
        let p = root.join(format!("fil_{i}.json"));
        write_preset(&p, fil_base.clone(), &[]);
        fil_paths.push(p.display().to_string());
    }

    let argv: [OsString; 11] = [
        "--arrange".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        "--load-settings".into(),
        format!("{};{}", machine_path.display(), process_path.display()).into(),
        "--load-filaments".into(),
        fil_paths.join(";").into(),
        "--slice".into(),
        "0".into(),
        model_path.into_os_string(),
    ];

    let native = run(runner.bin(), &root, "native", &argv);
    assert_eq!(
        native.status.code(),
        Some(0),
        "Native failed on {} at {root:?}: {}",
        spec.label,
        String::from_utf8_lossy(&native.stderr)
    );
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    assert_eq!(
        ares.status.code(),
        Some(0),
        "Ares failed on {} at {root:?}: {}",
        spec.label,
        String::from_utf8_lossy(&ares.stderr)
    );
    let native_gcode = normal_gcode(&root.join("native/cwd/out/plate_1.gcode"));
    let ares_gcode = normal_gcode(&root.join("ares/cwd/out/plate_1.gcode"));
    assert_eq!(
        ares_gcode, native_gcode,
        "complete G-code differs for {} at {root:?}",
        spec.label
    );
}
