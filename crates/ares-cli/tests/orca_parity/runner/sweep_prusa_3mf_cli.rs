#![cfg(target_os = "linux")]

//! CLI positional `.3mf` routing (`Model::read_from_file`, `Model.cpp:470-476`,
//! `OrcaSlicer.cpp:1758`; spec: `docs/architecture/cli-3mf-bbs-loader-routing.md`):
//! every CLI positional `.3mf` loads via `load_bbs_3mf`, not `PrusaFileParser`/`load_3mf`.

use std::{
    ffi::OsString,
    fs,
    io::{Cursor, Write},
    path::Path,
};

use super::{OrcaRunner, repo_root, sweep_cli_support::compare_cli};

fn write_prusa_3mf(path: &Path, model_xml: &str, model_config_xml: Option<&str>) {
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opts = zip::write::SimpleFileOptions::default();
    let entries: Vec<(&str, &str)> = vec![
        (
            "[Content_Types].xml",
            r#"<?xml version="1.0" encoding="UTF-8"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
 <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml" />
 <Default Extension="model" ContentType="application/vnd.ms-package.3dmanufacturing-3dmodel+xml" />
</Types>
"#,
        ),
        (
            "_rels/.rels",
            r#"<?xml version="1.0" encoding="UTF-8"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
 <Relationship Target="/3D/3dmodel.model" Id="rel-1" Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel" />
</Relationships>
"#,
        ),
        ("3D/3dmodel.model", model_xml),
    ];
    for (name, content) in entries {
        writer.start_file(name, opts).unwrap();
        writer.write_all(content.as_bytes()).unwrap();
    }
    if let Some(config) = model_config_xml {
        writer
            .start_file("Metadata/Slic3r_PE_model.config", opts)
            .unwrap();
        writer.write_all(config.as_bytes()).unwrap();
    }
    let bytes = writer.finish().unwrap().into_inner();
    fs::write(path, bytes).unwrap();
}

const TWO_CUBE_MODEL_XML: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<model unit="millimeter" xml:lang="en-US" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02" xmlns:slic3rpe="http://schemas.slic3r.org/3mf/2017/06">
 <metadata name="Application">PrusaSlicer-2.7.4</metadata>
 <metadata name="slic3rpe:Version3mf">1</metadata>
 <resources>
  <object id="1" type="model">
   <mesh>
    <vertices>
     <vertex x="0" y="0" z="0" /><vertex x="10" y="0" z="0" /><vertex x="10" y="10" z="0" /><vertex x="0" y="10" z="0" />
     <vertex x="0" y="0" z="10" /><vertex x="10" y="0" z="10" /><vertex x="10" y="10" z="10" /><vertex x="0" y="10" z="10" />
     <vertex x="0" y="0" z="0" /><vertex x="5" y="0" z="0" /><vertex x="5" y="10" z="0" /><vertex x="0" y="10" z="0" />
     <vertex x="0" y="0" z="10" /><vertex x="5" y="0" z="10" /><vertex x="5" y="10" z="10" /><vertex x="0" y="10" z="10" />
    </vertices>
    <triangles>
     <triangle v1="0" v2="2" v3="1" /><triangle v1="0" v2="3" v3="2" />
     <triangle v1="4" v2="5" v3="6" /><triangle v1="4" v2="6" v3="7" />
     <triangle v1="0" v2="1" v3="5" /><triangle v1="0" v2="5" v3="4" />
     <triangle v1="2" v2="3" v3="7" /><triangle v1="2" v2="7" v3="6" />
     <triangle v1="0" v2="4" v3="7" /><triangle v1="0" v2="7" v3="3" />
     <triangle v1="1" v2="2" v3="6" /><triangle v1="1" v2="6" v3="5" />
     <triangle v1="8" v2="10" v3="9" /><triangle v1="8" v2="11" v3="10" />
     <triangle v1="12" v2="13" v3="14" /><triangle v1="12" v2="14" v3="15" />
     <triangle v1="8" v2="9" v3="13" /><triangle v1="8" v2="13" v3="12" />
     <triangle v1="10" v2="11" v3="15" /><triangle v1="10" v2="15" v3="14" />
     <triangle v1="8" v2="12" v3="15" /><triangle v1="8" v2="15" v3="11" />
     <triangle v1="9" v2="10" v3="14" /><triangle v1="9" v2="14" v3="13" />
    </triangles>
   </mesh>
  </object>
 </resources>
 <build>
  <item objectid="1" transform="1 0 0 0 1 0 0 0 1 100 100 0" printable="1" />
 </build>
</model>
"#;

const ROT_MIRROR_MODEL_XML: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<model unit="millimeter" xml:lang="en-US" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02" xmlns:slic3rpe="http://schemas.slic3r.org/3mf/2017/06">
 <metadata name="Application">PrusaSlicer-2.7.4</metadata>
 <metadata name="slic3rpe:Version3mf">1</metadata>
 <resources>
  <object id="1" type="model">
   <mesh>
    <vertices>
     <vertex x="0" y="0" z="0" /><vertex x="10" y="0" z="0" /><vertex x="10" y="10" z="0" /><vertex x="0" y="10" z="0" />
     <vertex x="0" y="0" z="10" /><vertex x="10" y="0" z="10" /><vertex x="10" y="10" z="10" /><vertex x="0" y="10" z="10" />
    </vertices>
    <triangles>
     <triangle v1="0" v2="2" v3="1" /><triangle v1="0" v2="3" v3="2" />
     <triangle v1="4" v2="5" v3="6" /><triangle v1="4" v2="6" v3="7" />
     <triangle v1="0" v2="1" v3="5" /><triangle v1="0" v2="5" v3="4" />
     <triangle v1="2" v2="3" v3="7" /><triangle v1="2" v2="7" v3="6" />
     <triangle v1="0" v2="4" v3="7" /><triangle v1="0" v2="7" v3="3" />
     <triangle v1="1" v2="2" v3="6" /><triangle v1="1" v2="6" v3="5" />
    </triangles>
   </mesh>
  </object>
 </resources>
 <build>
  <item objectid="1" transform="0.70710678 0.70710678 0 -0.70710678 0.70710678 0 0 0 1 80 100 0" printable="1" />
  <item objectid="1" transform="-1 0 0 0 1 0 0 0 1 120 100 0" printable="1" />
 </build>
</model>
"#;

fn run_second_position_prusa_case(prefix: &str, model_xml: &str, model_config_xml: Option<&str>) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(prefix)
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let parity = repo_root().join("tests/parity");
    let profiles = parity.join("direct-stl-process-compatibility");
    let prusa_path = root.join("prusa_second.3mf");
    write_prusa_3mf(&prusa_path, model_xml, model_config_xml);

    let argv: Vec<OsString> = vec![
        "--outputdir".into(),
        "out".into(),
        "--slice".into(),
        "0".into(),
        "--arrange".into(),
        "1".into(),
        "--load-settings".into(),
        format!(
            "{};{}",
            profiles.join("machine.json").display(),
            profiles.join("process.json").display()
        )
        .into(),
        "--load-filaments".into(),
        profiles.join("filament.json").into_os_string(),
        parity.join("cube10.stl").into_os_string(),
        prusa_path.into_os_string(),
    ];
    compare_cli(Path::new(&root), &argv, &runner);
}

#[test]
fn second_position_prusa_3mf_with_model_config_uses_bbs_loader_like_native() {
    let model_config = r#"<config>
 <object id="1">
  <metadata type="object" key="name" value="CubeA"/>
  <volume firstid="0" lastid="11">
   <metadata type="volume" key="name" value="Main"/>
   <metadata type="volume" key="volume_type" value="ModelPart"/>
  </volume>
  <volume firstid="12" lastid="23">
   <metadata type="volume" key="name" value="Sub"/>
   <metadata type="volume" key="volume_type" value="NegativeVolume"/>
  </volume>
 </object>
</config>
"#;
    run_second_position_prusa_case(
        "sweep-prusa-3mf-second-cfg-",
        TWO_CUBE_MODEL_XML,
        Some(model_config),
    );
}

#[test]
fn second_position_prusa_3mf_multi_instance_rot_mirror_matches_native() {
    run_second_position_prusa_case("sweep-prusa-3mf-second-rot-", ROT_MIRROR_MODEL_XML, None);
}

#[test]
fn first_position_non_bbl_3mf_multi_filament_uses_registered_defaults() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("sweep-prusa-3mf-multi-filament-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let profiles = repo_root().join("tests/parity/direct-stl-process-compatibility");
    let second_filament = repo_root()
        .join("OrcaSlicer/resources/profiles/Prusa/filament/Generic ABS @Prusa CORE One.json");
    let prusa_path = root.join("prusa_first.3mf");
    write_prusa_3mf(&prusa_path, ROT_MIRROR_MODEL_XML, None);

    let argv: Vec<OsString> = vec![
        "--outputdir".into(),
        "out".into(),
        "--slice".into(),
        "0".into(),
        "--arrange".into(),
        "1".into(),
        "--load-settings".into(),
        format!(
            "{};{}",
            profiles.join("machine.json").display(),
            profiles.join("process.json").display()
        )
        .into(),
        "--load-filaments".into(),
        format!(
            "{};{}",
            profiles.join("filament.json").display(),
            second_filament.display()
        )
        .into(),
        prusa_path.into_os_string(),
    ];
    compare_cli(Path::new(&root), &argv, &runner);
}
