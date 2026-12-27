#![cfg(target_os = "linux")]

//! `OrcaSlicer.cpp:3555-3792`, `Config.hpp:451-472,542-581`:
//! plain and Prusa `.3mf` unsliced `--export-3mf` must merge loaded filament
//! slots per index (`set_at` for non-variant vectors, `set_with_restore_2`
//! for variant vectors) rather than raw-extending across filaments.

use std::{
    ffi::OsString,
    fs,
    io::{Cursor, Read, Write},
    path::{Path, PathBuf},
};

use serde_json::{Map, Value, json};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use crate::{
    OrcaRunner, case_support::cli_run as run, golden, presets::VendorProfiles, runner::repo_root,
};

const PLAIN_FIXTURE: &str = "tests/parity/export-stl-plain-raw/plain.3mf";
const PRINTER: &str = "Bambu Lab X1 Carbon 0.4 nozzle";
const PROCESS: &str = "0.20mm Standard @BBL X1C";
const PLA: &str = "Bambu PLA Basic @BBL X1C";
const PETG: &str = "Bambu PETG Basic @BBL X1C";

fn write_flattened(dir: &Path, file: &str, kind: &str, mut fields: Map<String, Value>) -> PathBuf {
    fields.extend([
        ("type".into(), json!(kind)),
        ("from".into(), json!("system")),
        ("instantiation".into(), json!("true")),
    ]);
    let path = dir.join(file);
    fs::write(&path, serde_json::to_vec(&Value::Object(fields)).unwrap()).unwrap();
    path
}

fn prusa_cube_3mf() -> Vec<u8> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let opts = SimpleFileOptions::default();
    zip.start_file("[Content_Types].xml", opts).unwrap();
    zip.write_all(
        br#"<?xml version="1.0" encoding="UTF-8"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
 <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
 <Default Extension="model" ContentType="application/vnd.ms-package.3dmanufacturing-3dmodel+xml"/>
 <Default Extension="config" ContentType="text/xml"/>
</Types>"#,
    )
    .unwrap();
    zip.start_file("_rels/.rels", opts).unwrap();
    zip.write_all(
        br#"<?xml version="1.0" encoding="UTF-8"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
 <Relationship Target="/3D/3dmodel.model" Id="rel-1" Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"/>
</Relationships>"#,
    )
    .unwrap();
    zip.start_file("3D/3dmodel.model", opts).unwrap();
    zip.write_all(
        br#"<?xml version="1.0" encoding="UTF-8"?>
<model unit="millimeter" xml:lang="en-US" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02" xmlns:slic3rpe="http://schemas.slic3r.org/3mf/2017/06">
 <metadata name="Application">PrusaSlicer-2.8.0</metadata>
 <metadata name="slic3rpe:Version3mf">1</metadata>
 <resources>
  <object id="1" type="model">
   <mesh>
    <vertices>
     <vertex x="-10" y="-10" z="0"/><vertex x="10" y="-10" z="0"/>
     <vertex x="10" y="10" z="0"/><vertex x="-10" y="10" z="0"/>
     <vertex x="-10" y="-10" z="10"/><vertex x="10" y="-10" z="10"/>
     <vertex x="10" y="10" z="10"/><vertex x="-10" y="10" z="10"/>
    </vertices>
    <triangles>
     <triangle v1="0" v2="2" v3="1"/><triangle v1="0" v2="3" v3="2"/>
     <triangle v1="4" v2="5" v3="6"/><triangle v1="4" v2="6" v3="7"/>
     <triangle v1="0" v2="1" v3="5"/><triangle v1="0" v2="5" v3="4"/>
     <triangle v1="2" v2="3" v3="7"/><triangle v1="2" v2="7" v3="6"/>
     <triangle v1="0" v2="4" v3="7"/><triangle v1="0" v2="7" v3="3"/>
     <triangle v1="1" v2="2" v3="6"/><triangle v1="1" v2="6" v3="5"/>
    </triangles>
   </mesh>
  </object>
 </resources>
 <build>
  <item objectid="1" transform="1 0 0 0 1 0 0 0 1 128 128 0" printable="1"/>
 </build>
</model>"#,
    )
    .unwrap();
    zip.start_file("Metadata/Slic3r_PE_model.config", opts)
        .unwrap();
    zip.write_all(
        br#"<?xml version="1.0" encoding="UTF-8"?>
<config>
 <object id="1" instances_count="1">
  <metadata type="object" key="name" value="prusa_cube"/>
  <volume firstid="0" lastid="11">
   <metadata type="volume" key="name" value="base"/>
   <metadata type="volume" key="volume_type" value="model_part"/>
   <metadata type="volume" key="matrix" value="1 0 0 0 0 1 0 0 0 0 1 0 0 0 0 1"/>
  </volume>
 </object>
</config>"#,
    )
    .unwrap();
    zip.finish().unwrap().into_inner()
}

fn read_project_settings(archive: &Path) -> Value {
    let bytes = fs::read(archive).unwrap();
    let mut zip = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut file = zip.by_name("Metadata/project_settings.config").unwrap();
    let mut raw = Vec::new();
    file.read_to_end(&mut raw).unwrap();
    serde_json::from_slice(&raw).unwrap()
}

fn join_paths(paths: &[PathBuf]) -> OsString {
    let mut out = OsString::new();
    for (i, path) in paths.iter().enumerate() {
        if i > 0 {
            out.push(";");
        }
        out.push(path);
    }
    out
}

fn compare_export_and_reslice(
    label: &str,
    input_path: &Path,
    settings: &[PathBuf],
    filaments: &[PathBuf],
) -> Value {
    let runner = OrcaRunner::from_env().unwrap().unwrap();
    let root = runner.work_dir().join(label);
    fs::create_dir_all(&root).unwrap();
    let ares_bin = Path::new(env!("CARGO_BIN_EXE_ares"));

    let export_argv: Vec<OsString> = vec![
        "--load-settings".into(),
        join_paths(settings),
        "--load-filaments".into(),
        join_paths(filaments),
        "--outputdir".into(),
        "out".into(),
        "--export-3mf".into(),
        "exported.3mf".into(),
        input_path.into(),
    ];

    let native_exp = run(runner.bin(), &root, "native-exp", &export_argv);
    assert!(
        native_exp.status.success(),
        "Native export failed: {}",
        String::from_utf8_lossy(&native_exp.stderr)
    );
    let ares_exp = run(ares_bin, &root, "ares-exp", &export_argv);
    assert_eq!(
        ares_exp.status.code(),
        native_exp.status.code(),
        "Ares export failed: {}",
        String::from_utf8_lossy(&ares_exp.stderr)
    );

    let native_3mf = root.join("native-exp/cwd/out/exported.3mf");
    let ares_3mf = root.join("ares-exp/cwd/out/exported.3mf");
    let native_settings = read_project_settings(&native_3mf);
    let ares_settings = read_project_settings(&ares_3mf);
    assert_eq!(
        ares_settings, native_settings,
        "exported Metadata/project_settings.config differs: {root:?}"
    );

    let reslice = |tag: &str, bin: &Path, archive: &Path| {
        let argv: Vec<OsString> = vec![
            "--slice".into(),
            "0".into(),
            "--outputdir".into(),
            "out".into(),
            archive.into(),
        ];
        let out = run(bin, &root, tag, &argv);
        assert!(
            out.status.success(),
            "{tag} re-slice failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        fs::read(root.join(tag).join("cwd/out/plate_1.gcode")).unwrap()
    };
    let native_gcode = reslice("native-slice", runner.bin(), &native_3mf);
    let ares_gcode = reslice("ares-slice", ares_bin, &ares_3mf);
    golden::compare_ordered_bytes_generator_only(&native_gcode, &ares_gcode)
        .unwrap_or_else(|err| panic!("{err}; {root:?}"));
    ares_settings
}

fn load_x1c_presets(work: &Path) -> (PathBuf, PathBuf, PathBuf, PathBuf) {
    let profiles =
        VendorProfiles::load(&repo_root().join("OrcaSlicer/resources/profiles"), "BBL").unwrap();
    let machine = write_flattened(
        work,
        "machine.json",
        "machine",
        profiles.machine(PRINTER).unwrap(),
    );
    let process = write_flattened(
        work,
        "process.json",
        "process",
        profiles.process(PROCESS).unwrap(),
    );
    let mut pla_fields = profiles.filament(PLA).unwrap();
    pla_fields.insert("slow_down_min_speed".into(), json!(["20", "20"]));
    let pla = write_flattened(work, "pla.json", "filament", pla_fields);
    let petg = write_flattened(
        work,
        "petg.json",
        "filament",
        profiles.filament(PETG).unwrap(),
    );
    (machine, process, pla, petg)
}

#[test]
fn prusa_3mf_single_filament_variant_vector_export_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let work = runner.work_dir().join("prusa-1fil-variant-setup");
    fs::create_dir_all(&work).unwrap();
    let prusa = work.join("input.3mf");
    fs::write(&prusa, prusa_cube_3mf()).unwrap();
    let (machine, process, pla, _) = load_x1c_presets(&work);
    let settings =
        compare_export_and_reslice("prusa-1fil-variant", &prusa, &[machine, process], &[pla]);
    assert_eq!(settings["slow_down_min_speed"], json!(["20"]));
}

#[test]
fn prusa_3mf_two_filament_export_preserves_both_slots_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let work = runner.work_dir().join("prusa-2fil-setup");
    fs::create_dir_all(&work).unwrap();
    let prusa = work.join("input.3mf");
    fs::write(&prusa, prusa_cube_3mf()).unwrap();
    let (machine, process, pla, petg) = load_x1c_presets(&work);
    let settings =
        compare_export_and_reslice("prusa-2fil", &prusa, &[machine, process], &[pla, petg]);
    assert_eq!(settings["filament_type"], json!(["PLA", "PETG"]));
    assert_eq!(settings["slow_down_min_speed"], json!(["20", "10"]));
}

#[test]
fn plain_3mf_two_filament_export_preserves_both_slots_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let work = runner.work_dir().join("plain-2fil-setup");
    fs::create_dir_all(&work).unwrap();
    let (machine, process, pla, petg) = load_x1c_presets(&work);
    let settings = compare_export_and_reslice(
        "plain-2fil",
        &repo_root().join(PLAIN_FIXTURE),
        &[machine, process],
        &[pla, petg],
    );
    assert_eq!(settings["filament_type"], json!(["PLA", "PETG"]));
}
