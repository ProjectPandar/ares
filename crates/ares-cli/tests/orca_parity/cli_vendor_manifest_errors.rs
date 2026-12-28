#![cfg(target_os = "linux")]
//! `PresetBundle.cpp:618-647,689-722`, `OrcaSlicer.cpp:2088-2208`: vendor manifest errors.

use std::{
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
};

use serde_json::json;

use crate::{
    OrcaRunner, artifacts,
    case_support::{
        cli_compatible_expression_group::stage_installed_cli,
        cli_no_check::{inventory, run},
    },
    native_wall_clock::result_comparison_bytes,
    runner::repo_root,
};

#[path = "cli_vendor_manifest_errors/subfiles.rs"]
mod subfiles;

const SAVED: &str = "tests/parity/orca_cli_ender3.3mf";

pub(super) fn root(label: &str) -> PathBuf {
    tempfile::Builder::new()
        .prefix(&format!("vendor-manifest-{label}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep()
}

pub(super) fn user_child(data: &Path) -> PathBuf {
    let child = data.join("user/chosen/process/My child.json");
    fs::create_dir_all(child.parent().unwrap()).unwrap();
    fs::write(
        &child,
        json!({
            "from": "User",
            "name": "My child",
            "inherits": "0.20mm Standard @Creality Ender3 0.4",
            "version": "2.5.0.0",
            "print_settings_id": "My child",
            "type": "process",
            "wall_loops": "5",
            "inner_wall_speed": ["33"]
        })
        .to_string(),
    )
    .unwrap();
    child
}

pub(super) fn compare(label: &str, data: &Path, settings: &Path, normalize: bool) -> String {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return String::new();
    };
    let work = data.parent().unwrap().to_path_buf();
    let argv: Vec<OsString> = [
        "--datadir".into(),
        data.to_path_buf().into_os_string(),
        "--load-settings".into(),
        settings.to_path_buf().into_os_string(),
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        repo_root().join(SAVED).into_os_string(),
    ]
    .to_vec();
    let native = run(runner.bin(), &work, "native", &argv);
    assert_eq!(
        native.status.code(),
        Some(251),
        "{label}: {}",
        String::from_utf8_lossy(&native.stderr)
    );
    let ares = run(&stage_installed_cli(&work), &work, "ares", &argv);
    assert_eq!(ares.status.code(), native.status.code(), "{label}");
    let normalize_stderr = |bytes: &[u8]| {
        let text = String::from_utf8_lossy(bytes);
        if !normalize {
            return text.into_owned();
        }
        let mut out = String::new();
        let mut rest = text.as_ref();
        while let Some(start) = rest.find("[json.exception.") {
            out.push_str(&rest[..start]);
            let after = &rest[start..];
            let end = after.find('\n').map_or(after.len(), |index| index + 1);
            out.push_str("[json.exception]\n");
            rest = &after[end..];
        }
        out.push_str(rest);
        out
    };
    let native_err = normalize_stderr(&native.stderr);
    let ares_err = normalize_stderr(&ares.stderr);
    assert_eq!(ares_err, native_err, "{label}");
    let observe = |engine: &str| {
        let cwd = work.join(engine).join("cwd");
        let report = fs::read(cwd.join("out/result.json"))
            .or_else(|_| fs::read(cwd.join("result.json")))
            .unwrap_or_default();
        let mut files = inventory(&cwd);
        files.retain(|name| name != "00000.log");
        (files, result_comparison_bytes(&report))
    };
    assert_eq!(observe("ares"), observe("native"), "{label}");
    native_err
}

#[test]
fn broken_vendor_manifests_name_the_file_and_reason() {
    for (label, vendor) in [
        ("creality", "Creality"),
        ("library", "OrcaFilamentLibrary"),
        ("zed", "Zed"),
    ] {
        let work = root(label);
        let data = work.join("data");
        let system = data.join("system");
        fs::create_dir_all(&system).unwrap();
        let profiles = repo_root().join("OrcaSlicer/resources/profiles");
        fs::write(system.join(format!("{vendor}.json")), "{ broken").unwrap();
        if vendor != "Zed" {
            std::os::unix::fs::symlink(profiles.join(vendor), system.join(vendor)).unwrap();
        }
        let child = user_child(&data);
        let err = compare(label, &data, &child, true);
        assert!(
            err.contains(&format!(
                "Failed loading configuration file {}",
                system.join(format!("{vendor}.json")).display()
            )),
            "{label}: {err}"
        );
        assert!(
            err.contains(&format!(
                "Suggest cleaning the directory {} first",
                system.display()
            )),
            "{label}: {err}"
        );
        assert!(err.contains("[json.exception"), "{label}: {err}");
    }
}

#[test]
fn missing_vendor_sub_path_names_the_missing_file() {
    let work = root("missing");
    let data = work.join("data");
    let system = data.join("system");
    fs::create_dir_all(system.join("Creality")).unwrap();
    fs::write(
        system.join("Creality.json"),
        json!({
            "name": "Creality",
            "version": "2.5.0.0",
            "machine_list": [{"sub_path": "machine/missing.json", "name": "M"}]
        })
        .to_string(),
    )
    .unwrap();
    let child = user_child(&data);
    let err = compare("missing", &data, &child, false);
    let missing = system.join("Creality/machine/missing.json");
    assert!(
        err.contains(&format!(
            "Failed loading configuration file {}",
            missing.display()
        )),
        "{err}"
    );
    assert!(
        err.contains(&format!(
            "Suggest cleaning the directory {} first",
            system.display()
        )),
        "{err}"
    );
}

#[test]
fn bad_vendor_version_names_the_vendor() {
    let work = root("version");
    let data = work.join("data");
    let system = data.join("system");
    fs::create_dir_all(system.join("Creality")).unwrap();
    fs::write(
        system.join("Creality.json"),
        json!({"name": "Creality", "version": "zz"}).to_string(),
    )
    .unwrap();
    let child = user_child(&data);
    let err = compare("version", &data, &child, false);
    assert!(
        err.contains("Vendor Creality's config version: zz invalid"),
        "{err}"
    );
    assert!(
        err.contains(&format!(
            "Suggest cleaning the directory {} first",
            system.display()
        )),
        "{err}"
    );
}

#[test]
fn system_vendor_file_must_be_instantiated_by_its_manifest() {
    for (label, manifest) in [
        (
            "empty-list",
            json!({"name": "Creality", "version": "2.5.0.0", "process_list": []}),
        ),
        (
            "no-version",
            json!({"name": "Creality", "process_list": []}),
        ),
    ] {
        let work = root(label);
        let data = work.join("data");
        let system = data.join("system");
        fs::create_dir_all(system.join("Creality/process")).unwrap();
        fs::write(system.join("Creality.json"), manifest.to_string()).unwrap();
        let orphan = system.join("Creality/process/orphan.json");
        fs::write(
            &orphan,
            json!({
                "from": "system",
                "name": "orphan",
                "inherits": "0.20mm Standard @Creality Ender3 0.4",
                "version": "2.5.0.0",
                "print_settings_id": "orphan",
                "type": "process",
                "wall_loops": "5"
            })
            .to_string(),
        )
        .unwrap();
        let err = compare(label, &data, &orphan, false);
        assert!(
            err.contains(&format!(
                "operator(): can not resolve preset {}: Source file is not an instantiated preset in its vendor manifest",
                orphan.display()
            )),
            "{label}: {err}"
        );
    }
}

#[test]
fn broken_library_names_the_library_file() {
    let work = root("library-system");
    let data = work.join("data");
    let system = data.join("system");
    fs::create_dir_all(&system).unwrap();
    let profiles = repo_root().join("OrcaSlicer/resources/profiles");
    std::os::unix::fs::symlink(profiles.join("Creality"), system.join("Creality")).unwrap();
    std::os::unix::fs::symlink(profiles.join("Creality.json"), system.join("Creality.json"))
        .unwrap();
    fs::write(system.join("OrcaFilamentLibrary.json"), "{ broken").unwrap();
    let settings = system.join("Creality/process/0.20mm Standard @Creality Ender3 0.4.json");
    let err = compare("library-system", &data, &settings, true);
    assert!(
        err.contains(&format!(
            "Failed loading configuration file {}",
            system.join("OrcaFilamentLibrary.json").display()
        )),
        "{err}"
    );
    assert!(
        err.contains(&format!(
            "Suggest cleaning the directory {} first",
            system.display()
        )),
        "{err}"
    );
}
