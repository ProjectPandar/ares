//! Native parity for non-variant filament vector `set_at` growth and front-copy
//! resize (`OrcaSlicer.cpp:3738-3773`, `Config.hpp:451-472`;
//! spec: `docs/architecture/ard-non-variant-filament-set-at.md`).
#![cfg(target_os = "linux")]

use std::{
    fs,
    io::{Cursor, Read, Write},
    path::{Path, PathBuf},
};

use serde_json::{Map, Value, json};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use super::project_preset_support::{
    artifact_root, compare_output, compare_settings_json, native_environment, presets, repo, run,
};

const PLAIN_MODEL_XML: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<model unit="millimeter" xml:lang="en-US" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02" xmlns:slic3rpe="http://schemas.slic3r.org/3mf/2017/06">
 <metadata name="Application">PrusaSlicer-2.7.4</metadata>
 <metadata name="slic3rpe:Version3mf">1</metadata>
 <resources><object id="1" type="model"><mesh>
  <vertices>
   <vertex x="0" y="0" z="0"/><vertex x="10" y="0" z="0"/><vertex x="10" y="10" z="0"/><vertex x="0" y="10" z="0"/>
   <vertex x="0" y="0" z="10"/><vertex x="10" y="0" z="10"/><vertex x="10" y="10" z="10"/><vertex x="0" y="10" z="10"/>
  </vertices>
  <triangles>
   <triangle v1="0" v2="2" v3="1"/><triangle v1="0" v2="3" v3="2"/>
   <triangle v1="4" v2="5" v3="6"/><triangle v1="4" v2="6" v3="7"/>
   <triangle v1="0" v2="1" v3="5"/><triangle v1="0" v2="5" v3="4"/>
   <triangle v1="2" v2="3" v3="7"/><triangle v1="2" v2="7" v3="6"/>
   <triangle v1="0" v2="4" v3="7"/><triangle v1="0" v2="7" v3="3"/>
   <triangle v1="1" v2="2" v3="6"/><triangle v1="1" v2="6" v3="5"/>
  </triangles>
 </mesh></object></resources>
 <build><item objectid="1" transform="1 0 0 0 1 0 0 0 1 100 100 0" printable="1"/></build>
</model>"#;

fn write_plain_3mf(root: &Path) -> PathBuf {
    let path = root.join("plain.3mf");
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    let opts = SimpleFileOptions::default();
    for (name, body) in [
        (
            "[Content_Types].xml",
            r#"<?xml version="1.0" encoding="UTF-8"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="model" ContentType="application/vnd.ms-package.3dmanufacturing-3dmodel+xml"/></Types>"#,
        ),
        (
            "_rels/.rels",
            r#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Target="/3D/3dmodel.model" Id="rel-1" Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"/></Relationships>"#,
        ),
        ("3D/3dmodel.model", PLAIN_MODEL_XML),
    ] {
        writer.start_file(name, opts).unwrap();
        writer.write_all(body.as_bytes()).unwrap();
    }
    fs::write(&path, writer.finish().unwrap().into_inner()).unwrap();
    path
}

fn base_filament_fields() -> Map<String, Value> {
    let raw = fs::read(presets().join("filament_1.json")).unwrap();
    let Value::Object(map) = serde_json::from_slice(&raw).unwrap() else {
        panic!("filament fixture must be a JSON object");
    };
    map
}

fn write_filament(dir: &Path, name: &str, remove: &[&str], set: &[(&str, Value)]) -> String {
    let mut map = base_filament_fields();
    map.insert("name".to_owned(), Value::String(name.to_owned()));
    for key in remove {
        map.remove(*key);
    }
    for (key, value) in set {
        map.insert((*key).to_owned(), value.clone());
    }
    let path = dir.join(name);
    fs::write(
        &path,
        serde_json::to_vec_pretty(&Value::Object(map)).unwrap(),
    )
    .unwrap();
    path.to_str().unwrap().to_owned()
}

fn machine_process_arg() -> String {
    format!(
        "{};{}",
        presets().join("machine.json").display(),
        presets().join("process.json").display(),
    )
}

fn compare_slice_and_settings(root: &Path, extra_args: Vec<String>, input: &Path) {
    let mut args = vec![
        "--arrange".to_owned(),
        "1".to_owned(),
        "--slice".to_owned(),
        "0".to_owned(),
        "--outputdir".to_owned(),
        "out".to_owned(),
        "--export-settings".to_owned(),
        "out/settings.json".to_owned(),
    ];
    args.extend(extra_args);
    let native = run(root, "native", &args, input);
    let ares = run(root, "ares", &args, input);
    assert_eq!(native.0, Some(0), "native exit: {root:?}");
    compare_output(root, &native, &ares, &["out/plate_1.gcode"]);
    compare_settings_json(
        root,
        &native.3.join("out/settings.json"),
        &ares.3.join("out/settings.json"),
    );
}

#[test]
fn non_variant_leading_omission_pads_registered_default() {
    let Some(_) = native_environment::binary("ARES_ORCA_BIN") else {
        return;
    };
    let root = artifact_root("non-variant-set-at-leading-");
    let model = write_plain_3mf(&root);
    let remove = ["activate_chamber_temp_control", "filament_density"];
    let f0 = write_filament(&root, "f0.json", &remove, &[]);
    let f1 = write_filament(
        &root,
        "f1.json",
        &remove,
        &[
            ("activate_chamber_temp_control", json!(["1"])),
            ("filament_density", json!(["1.35"])),
        ],
    );
    compare_slice_and_settings(
        &root,
        vec![
            "--load-settings".to_owned(),
            machine_process_arg(),
            "--load-filaments".to_owned(),
            format!("{f0};{f1}"),
        ],
        &model,
    );
}

#[test]
fn non_variant_trailing_omission_preserves_single_element_length() {
    let Some(_) = native_environment::binary("ARES_ORCA_BIN") else {
        return;
    };
    let root = artifact_root("non-variant-set-at-trailing-");
    let model = write_plain_3mf(&root);
    let remove = ["activate_chamber_temp_control", "filament_density"];
    let f0 = write_filament(
        &root,
        "f0.json",
        &remove,
        &[
            ("activate_chamber_temp_control", json!(["1"])),
            ("filament_density", json!(["1.35"])),
        ],
    );
    let f1 = write_filament(&root, "f1.json", &remove, &[]);
    compare_slice_and_settings(
        &root,
        vec![
            "--load-settings".to_owned(),
            machine_process_arg(),
            "--load-filaments".to_owned(),
            format!("{f0};{f1}"),
        ],
        &model,
    );
}

#[test]
fn non_variant_interior_omission_front_copies_slot_zero() {
    let Some(_) = native_environment::binary("ARES_ORCA_BIN") else {
        return;
    };
    let root = artifact_root("non-variant-set-at-interior-");
    let model = write_plain_3mf(&root);
    let remove = ["filament_soluble", "filament_cost"];
    let f0 = write_filament(
        &root,
        "f0.json",
        &remove,
        &[
            ("filament_soluble", json!(["1"])),
            ("filament_cost", json!(["42"])),
        ],
    );
    let f1 = write_filament(&root, "f1.json", &remove, &[]);
    let f2 = write_filament(
        &root,
        "f2.json",
        &remove,
        &[
            ("filament_soluble", json!(["0"])),
            ("filament_cost", json!(["15"])),
        ],
    );
    compare_slice_and_settings(
        &root,
        vec![
            "--load-settings".to_owned(),
            machine_process_arg(),
            "--load-filaments".to_owned(),
            format!("{f0};{f1};{f2}"),
        ],
        &model,
    );
}

fn rewrite_project_settings(
    root: &Path,
    name: &str,
    source: &Path,
    mut edit: impl FnMut(&mut Map<String, Value>),
) -> PathBuf {
    let out = root.join(name);
    let mut archive = ZipArchive::new(Cursor::new(fs::read(source).unwrap())).unwrap();
    let mut writer = ZipWriter::new(fs::File::create(&out).unwrap());
    for index in 0..archive.len() {
        let mut member = archive.by_index(index).unwrap();
        let member_name = member.name().to_owned();
        let mut data = Vec::new();
        member.read_to_end(&mut data).unwrap();
        if member_name == "Metadata/project_settings.config" {
            let mut settings: Value = serde_json::from_slice(&data).unwrap();
            edit(settings.as_object_mut().unwrap());
            data = serde_json::to_vec_pretty(&settings).unwrap();
        }
        writer
            .start_file(member_name, SimpleFileOptions::default())
            .unwrap();
        writer.write_all(&data).unwrap();
    }
    writer.finish().unwrap();
    out
}

#[test]
fn non_variant_embedded_and_sparse_slots_follow_set_at_front_copy() {
    let Some(_) = native_environment::binary("ARES_ORCA_BIN") else {
        return;
    };
    let root = artifact_root("non-variant-set-at-embedded-sparse-");
    let source = repo().join("tests/parity/bbl-type1-tower/two-categories.3mf");
    let project = rewrite_project_settings(&root, "three-slot-sparse.3mf", &source, |settings| {
        let keep_len = [
            "filament_cost",
            "filament_soluble",
            "printable_area",
            "extruder_offset",
            "bed_exclude_area",
        ];
        for (key, value) in settings.iter_mut() {
            if !keep_len.contains(&key.as_str())
                && let Value::Array(items) = value
                && items.len() == 2
            {
                items.push(items[1].clone());
            }
        }
        if settings.contains_key("flush_volumes_matrix") {
            settings.insert("flush_volumes_matrix".to_owned(), json!(vec!["0"; 9]));
        }
        if let Some(Value::Array(diff)) = settings.get_mut("different_settings_to_system")
            && diff.len() == 4
        {
            diff.insert(3, json!(""));
        }
        if let Some(Value::Array(inherits)) = settings.get_mut("inherits_group")
            && inherits.len() == 4
        {
            inherits.insert(3, inherits[2].clone());
        }
        settings.insert("filament_cost".to_owned(), json!(["10"]));
        settings.insert("filament_soluble".to_owned(), json!(["1", "0"]));
    });
    let remove = ["filament_cost", "filament_soluble"];
    let f0 = write_filament(
        &root,
        "f0.json",
        &remove,
        &[
            ("compatible_printers", json!([])),
            ("filament_cost", json!(["42"])),
            ("filament_soluble", json!(["0"])),
        ],
    );
    let f2 = write_filament(
        &root,
        "f2.json",
        &remove,
        &[
            ("compatible_printers", json!([])),
            ("filament_cost", json!(["15"])),
        ],
    );

    let args = vec![
        "--load-filaments".to_owned(),
        format!("{f0};;{f2}"),
        "--export-settings".to_owned(),
        "out/settings.json".to_owned(),
        "--outputdir".to_owned(),
        "out".to_owned(),
    ];
    let native = run(&root, "native", &args, &project);
    let ares = run(&root, "ares", &args, &project);
    assert_eq!(native.0, Some(0), "native exit: {root:?}");
    compare_output(&root, &native, &ares, &[]);
    compare_settings_json(
        &root,
        &native.3.join("out/settings.json"),
        &ares.3.join("out/settings.json"),
    );
}

#[test]
fn non_variant_empty_source_vector_is_rejected() {
    let Some(_) = native_environment::binary("ARES_ORCA_BIN") else {
        return;
    };
    let root = artifact_root("non-variant-set-at-empty-");
    let model = write_plain_3mf(&root);
    let f0 = write_filament(
        &root,
        "f0.json",
        &[],
        &[("default_filament_colour", json!(""))],
    );
    let args = vec![
        "--arrange".to_owned(),
        "1".to_owned(),
        "--slice".to_owned(),
        "0".to_owned(),
        "--outputdir".to_owned(),
        "out".to_owned(),
        "--load-settings".to_owned(),
        machine_process_arg(),
        "--load-filaments".to_owned(),
        f0,
    ];
    let native = run(&root, "native", &args, &model);
    let ares = run(&root, "ares", &args, &model);
    assert_ne!(native.0, Some(0), "native must reject empty vector");
    assert_ne!(ares.0, Some(0), "ares must reject empty vector");
    let ares_err = String::from_utf8_lossy(&ares.2);
    assert!(
        ares_err.contains("ConfigOptionVector::set_at(): Assigning from an empty vector"),
        "unexpected ares error: {ares_err}"
    );
}
