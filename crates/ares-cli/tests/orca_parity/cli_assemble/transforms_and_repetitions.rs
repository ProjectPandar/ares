use std::{
    fs,
    io::{Cursor, Read, Write},
    path::{Path, PathBuf},
};

use serde_json::{Map, Value, json};

use super::route_harness::{assert_equal_outputs, parity_fixture, run_ares, run_native};
use crate::runner::OrcaRunner;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn pair_dirs(name: &str) -> (tempfile::TempDir, PathBuf, PathBuf) {
    let dir = tempfile::Builder::new()
        .prefix(&format!("assemble-tr-{name}-"))
        .tempdir()
        .unwrap();
    let n = dir.path().join("native");
    let a = dir.path().join("ares");
    fs::create_dir_all(&n).unwrap();
    fs::create_dir_all(&a).unwrap();
    (dir, n, a)
}

fn rewrite_3mf(source: &Path, two_plates: bool, settings_extra: &Value) -> Vec<u8> {
    let bytes = fs::read(source).unwrap();
    let mut zin = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut out = Cursor::new(Vec::new());
    {
        let mut zout = zip::ZipWriter::new(&mut out);
        for index in 0..zin.len() {
            let mut entry = zin.by_index(index).unwrap();
            let name = entry.name().to_owned();
            let mut data = Vec::new();
            entry.read_to_end(&mut data).unwrap();
            let updated = match name.as_str() {
                "Metadata/project_settings.config" => {
                    let mut map: Map<String, Value> = serde_json::from_slice(&data).unwrap();
                    map.extend(settings_extra.as_object().unwrap().clone());
                    serde_json::to_vec(&map).unwrap()
                }
                "3D/3dmodel.model" if two_plates => {
                    let text = String::from_utf8(data).unwrap();
                    assert_eq!(text.matches("128 122 5").count(), 1);
                    text.replace("128 122 5", "435.2 122 5").into_bytes()
                }
                "Metadata/model_settings.config" if two_plates => {
                    let mut text = String::from_utf8(data).unwrap();
                    let start = text.rfind("    <model_instance>").unwrap();
                    let end = text.find("  </plate>").unwrap();
                    let moved = text[start..end].to_owned();
                    text.replace_range(
                        start..end,
                        &format!(
                            "  </plate>\n  <plate>\n    <metadata key=\"plater_id\" value=\"2\"/>\n    <metadata key=\"plater_name\" value=\"\"/>\n    <metadata key=\"locked\" value=\"false\"/>\n{moved}"
                        ),
                    );
                    text.into_bytes()
                }
                _ => data,
            };
            let options = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated);
            zout.start_file(name, options).unwrap();
            zout.write_all(&updated).unwrap();
        }
        zout.finish().unwrap();
    }
    out.into_inner()
}

fn ecc_presets(root: &Path) -> (String, String) {
    let fixture = parity_fixture("stl-loaded-filament-ids-tower");
    let mut process: Map<String, Value> =
        serde_json::from_slice(&fs::read(fixture.join("process.json")).unwrap()).unwrap();
    process.insert("enable_prime_tower".into(), json!("0"));
    process.insert("enable_support".into(), json!("0"));
    let proc_path = root.join("process.json");
    fs::write(&proc_path, serde_json::to_vec_pretty(&process).unwrap()).unwrap();
    let machine = repo_root().join(
        "OrcaSlicer/resources/profiles/Elegoo/machine/ECC/Elegoo Centauri Carbon 0.4 nozzle.json",
    );
    let settings = format!("{};{}", machine.display(), proc_path.display());
    let filaments = format!(
        "{};{}",
        fixture.join("filament_1.json").display(),
        fixture.join("filament_2.json").display()
    );
    (settings, filaments)
}

#[test]
fn orient_before_assemble_discards_pre_assemble_orientation() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let wedge = parity_fixture("non-symmetric-wedge.stl");
    let wedge_str = wedge.display().to_string();
    for (name, transforms) in [
        ("orient-after", ["--assemble", "--orient", "1"]),
        ("orient-before", ["--orient", "1", "--assemble"]),
    ] {
        let (tmp, n, a) = pair_dirs(name);
        let (settings, filaments) = ecc_presets(tmp.path());
        let args = [
            "--slice",
            "0",
            transforms[0],
            transforms[1],
            transforms[2],
            "--load-settings",
            &settings,
            "--load-filaments",
            &filaments,
            &wedge_str,
        ];
        let mut native = run_native(&runner, &n, &args);
        let ares = run_ares(&a, None, &args);
        assert_eq!(native.code, Some(0), "{name}: native code");
        // Native's Orient.cpp prints a debug cost table to stdout; Ares does not.
        native.stdout.clear();
        assert_equal_outputs(name, &native, &ares);
    }
}

#[test]
fn assembled_second_plate_without_presets_matches_native_label_id() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let (_tmp, n, a) = pair_dirs("second-plate-nopre");
    let bytes = rewrite_3mf(
        &parity_fixture("bbl-layer-object-labels/two-object.3mf"),
        true,
        &json!({"enable_prime_tower": "0"}),
    );
    for root in [&n, &a] {
        fs::write(root.join("project.3mf"), &bytes).unwrap();
    }
    let args = [
        "--slice",
        "2",
        "--assemble",
        "--arrange",
        "1",
        "project.3mf",
    ];
    let native = run_native(&runner, &n, &args);
    let ares = run_ares(&a, None, &args);
    assert_eq!(native.code, Some(0), "second-plate-nopre: native code");
    assert_equal_outputs("second-plate-nopre", &native, &ares);
}

#[test]
fn assembled_multi_object_plate_repetitions_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let bytes = rewrite_3mf(
        &parity_fixture("bbl-layer-object-labels/non-bbl.3mf"),
        false,
        &json!({"enable_prime_tower": "0"}),
    );
    for (name, extra) in [
        ("repeat-plain", None),
        ("repeat-tower", Some("--enable-prime-tower=1")),
    ] {
        let (tmp, n, a) = pair_dirs(name);
        let (settings, filaments) = ecc_presets(tmp.path());
        for root in [&n, &a] {
            fs::write(root.join("project.3mf"), &bytes).unwrap();
        }
        let mut args = vec!["--slice", "1", "--assemble", "--repetitions", "3"];
        if let Some(flag) = extra {
            args.push(flag);
        }
        args.extend([
            "--load-settings",
            &settings,
            "--load-filaments",
            &filaments,
            "project.3mf",
        ]);
        let native = run_native(&runner, &n, &args);
        let ares = run_ares(&a, None, &args);
        assert_eq!(native.code, Some(0), "{name}: native code");
        assert_equal_outputs(name, &native, &ares);
    }
}

#[test]
fn assemble_list_and_fixed_assembly_resolve_system_machine_parents() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let cube = parity_fixture("two-loaded-filament-arrange/cube10.stl");
    let cube_str = cube.display().to_string();

    let (tmp_list, n_list, a_list) = pair_dirs("sys-machine-list");
    let (settings, filaments) = ecc_presets(tmp_list.path());
    let list_json = json!({
        "plates": [{
            "plate_name": "",
            "need_arrange": false,
            "objects": [{
                "path": cube_str,
                "count": 1,
                "filaments": [1],
                "pos_x": [100],
                "pos_y": [100],
            }]
        }]
    })
    .to_string();
    for root in [&n_list, &a_list] {
        fs::write(root.join("list.json"), &list_json).unwrap();
    }
    let list_args = [
        "--slice",
        "0",
        "--load-assemble-list",
        "list.json",
        "--load-settings",
        &settings,
        "--load-filaments",
        &filaments,
    ];
    let native_list = run_native(&runner, &n_list, &list_args);
    let ares_list = run_ares(&a_list, None, &list_args);
    assert_eq!(native_list.code, Some(0), "sys-machine-list: native code");
    assert_equal_outputs("sys-machine-list", &native_list, &ares_list);

    let (tmp_fixed, n_fixed, a_fixed) = pair_dirs("sys-machine-fixed");
    let (settings_f, filaments_f) = ecc_presets(tmp_fixed.path());
    let fixed_args = [
        "--slice",
        "0",
        "--assemble",
        "--arrange",
        "0",
        "--load-settings",
        &settings_f,
        "--load-filaments",
        &filaments_f,
        &cube_str,
    ];
    let native_fixed = run_native(&runner, &n_fixed, &fixed_args);
    let ares_fixed = run_ares(&a_fixed, None, &fixed_args);
    assert_eq!(
        native_fixed.code,
        Some(206),
        "sys-machine-fixed: native code"
    );
    assert_equal_outputs("sys-machine-fixed", &native_fixed, &ares_fixed);
}
