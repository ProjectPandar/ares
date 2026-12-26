#![cfg(target_os = "linux")]

//! `OrcaSlicer.cpp:2084-2135,2205-2374,3202-3206,3372-3385,4241-4256`:
//! plain and Prusa `.3mf` unsliced `--export-3mf` resolves inherited system
//! and `--datadir` user presets identically to STL unsliced export.

use std::{
    ffi::OsString,
    fs,
    io::{Cursor, Read, Write},
    path::{Path, PathBuf},
};

use serde_json::{Value, json};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use crate::{
    OrcaRunner,
    case_support::{cli_compatible_expression_group::stage_installed_cli, cli_run as run},
    golden,
    runner::repo_root,
};

const PLAIN_FIXTURE: &str = "tests/parity/export-stl-plain-raw/plain.3mf";
const PROCESS_PARENT: &str = "0.20mm Standard @Creality Ender3 0.4";
const MACHINE_REL: &str = "Creality/machine/Creality Ender-3 0.4 nozzle.json";
const FILAMENT_REL: &str = "Creality/filament/Generic PLA @Creality.json";

fn stage_datadir(root: &Path, user_files: &[(&str, Value)]) -> PathBuf {
    let data = root.join("datadir");
    let system = data.join("system");
    fs::create_dir_all(&system).unwrap();
    let profiles = repo_root().join("OrcaSlicer/resources/profiles");
    for vendor in ["Creality", "OrcaFilamentLibrary"] {
        for name in [vendor.to_owned(), format!("{vendor}.json")] {
            std::os::unix::fs::symlink(profiles.join(&name), system.join(&name)).unwrap();
        }
    }
    for (rel, value) in user_files {
        let path = data.join("user/default").join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, serde_json::to_vec_pretty(value).unwrap()).unwrap();
    }
    data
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
  <item objectid="1" transform="1 0 0 0 1 0 0 0 1 110 110 0" printable="1"/>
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
    datadir: &Path,
    settings: &[PathBuf],
    filaments: &[PathBuf],
) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join(label);
    fs::create_dir_all(&root).unwrap();
    let ares_bin = stage_installed_cli(&root);

    let export_argv: Vec<OsString> = vec![
        "--datadir".into(),
        datadir.into(),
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
    let ares_exp = run(&ares_bin, &root, "ares-exp", &export_argv);
    assert_eq!(
        ares_exp.status.code(),
        native_exp.status.code(),
        "Ares export failed: {}",
        String::from_utf8_lossy(&ares_exp.stderr)
    );

    let native_3mf = root.join("native-exp/cwd/out/exported.3mf");
    let ares_3mf = root.join("ares-exp/cwd/out/exported.3mf");
    assert_eq!(
        read_project_settings(&ares_3mf),
        read_project_settings(&native_3mf),
        "exported Metadata/project_settings.config differs: {root:?}"
    );

    let reslice = |tag: &str, bin: &Path, archive: &Path| {
        let argv: Vec<OsString> = vec![
            "--datadir".into(),
            datadir.into(),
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
    let ares_gcode = reslice("ares-slice", &ares_bin, &ares_3mf);
    golden::compare_ordered_bytes_generator_only(&native_gcode, &ares_gcode)
        .unwrap_or_else(|err| panic!("{err}; {root:?}"));
}

#[test]
fn prusa_3mf_unsliced_export_with_datadir_inherited_presets_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let work = runner.work_dir().join("prusa-datadir-setup");
    fs::create_dir_all(&work).unwrap();
    let prusa = work.join("input.3mf");
    fs::write(&prusa, prusa_cube_3mf()).unwrap();
    let datadir = stage_datadir(
        &work,
        &[
            (
                "process/UserInheritedProc.json",
                json!({
                    "type": "process",
                    "from": "User",
                    "name": "UserInheritedProc",
                    "inherits": PROCESS_PARENT,
                    "version": "2.5.0.0",
                    "print_settings_id": "UserInheritedProc",
                    "wall_loops": "4"
                }),
            ),
            (
                "filament/UserInheritedFil.json",
                json!({
                    "type": "filament",
                    "from": "User",
                    "name": "UserInheritedFil",
                    "inherits": "Generic PLA @Creality",
                    "version": "2.5.0.0",
                    "filament_settings_id": ["UserInheritedFil"],
                    "filament_id": "GFL99",
                    "nozzle_temperature": ["215"]
                }),
            ),
        ],
    );
    let profiles = repo_root().join("OrcaSlicer/resources/profiles");
    compare_export_and_reslice(
        "prusa-datadir",
        &prusa,
        &datadir,
        &[
            profiles.join(MACHINE_REL),
            datadir.join("user/default/process/UserInheritedProc.json"),
        ],
        &[datadir.join("user/default/filament/UserInheritedFil.json")],
    );
}

#[test]
fn plain_3mf_unsliced_export_with_datadir_inherited_process_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let work = runner.work_dir().join("plain-datadir-setup");
    fs::create_dir_all(&work).unwrap();
    let datadir = stage_datadir(
        &work,
        &[(
            "process/PlainUserProc.json",
            json!({
                "type": "process",
                "from": "User",
                "name": "PlainUserProc",
                "inherits": PROCESS_PARENT,
                "version": "2.5.0.0",
                "print_settings_id": "PlainUserProc",
                "wall_loops": "3"
            }),
        )],
    );
    let profiles = repo_root().join("OrcaSlicer/resources/profiles");
    compare_export_and_reslice(
        "plain-datadir",
        &repo_root().join(PLAIN_FIXTURE),
        &datadir,
        &[
            profiles.join(MACHINE_REL),
            datadir.join("user/default/process/PlainUserProc.json"),
        ],
        &[profiles.join(FILAMENT_REL)],
    );
}
