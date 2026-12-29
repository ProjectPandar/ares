use super::super::super::{
    OrcaRunner, application,
    command::{self, Limits},
    repo_root,
    stages::Stage,
};
use super::super::project_catalog_supply::produce;
use crate::golden::compare_ordered_bytes_generator_only;
use serde_json::{Value, json};
use std::{
    collections::BTreeSet,
    fs,
    io::{Cursor, Read, Write},
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};

fn catalog_paths(runner: &OrcaRunner) -> (PathBuf, PathBuf) {
    if let Some(supply) = application::project_supply().unwrap() {
        return (supply.catalog_path.clone(), supply.native_dir.clone());
    }
    let supply = produce(runner);
    (supply.join("catalog.json"), supply.join("native"))
}

fn repack_3mf(
    source: &[u8],
    dest: &Path,
    edit_cfg: impl FnOnce(&mut Value),
    edit_model: Option<fn(&str) -> String>,
) {
    let mut archive = zip::ZipArchive::new(Cursor::new(source)).unwrap();
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let mut edit_cfg = Some(edit_cfg);
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        let mut data = Vec::new();
        entry.read_to_end(&mut data).unwrap();
        if entry.name() == "Metadata/project_settings.config" {
            let mut settings: Value = serde_json::from_slice(&data).unwrap();
            edit_cfg.take().unwrap()(&mut settings);
            data = serde_json::to_vec(&settings).unwrap();
        } else if entry.name() == "3D/3dmodel.model"
            && let Some(edit) = edit_model
        {
            data = edit(&String::from_utf8(data).unwrap()).into_bytes();
        }
        let options =
            zip::write::SimpleFileOptions::default().compression_method(entry.compression());
        writer.start_file(entry.name(), options).unwrap();
        writer.write_all(&data).unwrap();
    }
    fs::write(dest, writer.finish().unwrap().into_inner()).unwrap();
}

fn run_native_dir(
    runner: &OrcaRunner,
    (datadir, project): (&Path, &Path),
    (label, selection): (&str, &str),
    extra: &[&str],
) -> PathBuf {
    let out = runner.work.join(format!("native-{label}"));
    fs::create_dir(&out).unwrap();
    let mut args = vec![
        "--datadir".to_owned(),
        datadir.to_string_lossy().into_owned(),
        "--slice".to_owned(),
        selection.to_owned(),
        "--outputdir".to_owned(),
        out.to_string_lossy().into_owned(),
    ];
    args.extend(extra.iter().map(|arg| (*arg).to_owned()));
    args.push(project.to_string_lossy().into_owned());
    command::run_exact(
        runner.bin(),
        args,
        &[("LC_ALL", "C")],
        Limits {
            stage: Stage::Slice,
            work: &runner.work,
            timeout: Duration::from_secs(120),
        },
    )
    .unwrap_or_else(|error| panic!("Native {label}: {error}; {:?}", runner.work));
    out
}

fn run_ares(work: &Path, label: &str, args: &[String]) {
    let output = Command::new(env!("CARGO_BIN_EXE_ares"))
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .env("LC_ALL", "C")
        .args(args)
        .output()
        .unwrap();
    fs::write(work.join(format!("{label}.stdout")), &output.stdout).unwrap();
    fs::write(work.join(format!("{label}.stderr")), &output.stderr).unwrap();
    assert!(
        output.status.success(),
        "Ares {label} failed ({:?}): {}; {work:?}",
        output.status.code(),
        String::from_utf8_lossy(&output.stderr)
    );
}

fn plate_files(dir: &Path) -> BTreeSet<String> {
    fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| name.starts_with("plate_") && name.ends_with(".gcode"))
        .collect()
}

fn compare_plate_dirs(work: &Path, label: &str, native_dir: &Path, ares_dir: &Path) {
    let native_plates = plate_files(native_dir);
    let ares_plates = plate_files(ares_dir);
    assert_eq!(
        ares_plates, native_plates,
        "{label} plate inventory; {work:?}"
    );
    assert!(!native_plates.is_empty(), "{label} empty plates; {work:?}");
    for plate in native_plates {
        let native = fs::read(native_dir.join(&plate)).unwrap();
        let actual = fs::read(ares_dir.join(&plate)).unwrap();
        compare_ordered_bytes_generator_only(&native, &actual)
            .unwrap_or_else(|error| panic!("{label} {plate}: {work:?}: {error}"));
    }
}

fn compare_non_bbl_catalog_modes(
    runner: &OrcaRunner,
    (catalog, datadir): (&Path, &Path),
    label: &str,
    (native_extra, ares_extra): (&[&str], &[&str]),
    without_catalog: &[&str],
) {
    let project = repo_root().join("tests/parity/cli-arrange-copies/fa-n2sup.3mf");
    let native_dir = run_native_dir(runner, (datadir, &project), (label, "0"), native_extra);
    let native_bytes = fs::read(native_dir.join("plate_1.gcode")).unwrap();

    let out_file = runner.work.join(format!("ares-{label}-cat.gcode"));
    let mut args = vec![
        "slice".to_owned(),
        "--project-preset-catalog".to_owned(),
        catalog.to_string_lossy().into_owned(),
        "-o".to_owned(),
        out_file.to_string_lossy().into_owned(),
    ];
    args.extend(ares_extra.iter().map(|arg| (*arg).to_owned()));
    args.push(project.to_string_lossy().into_owned());
    run_ares(&runner.work, &format!("ares-{label}-cat"), &args);
    compare_ordered_bytes_generator_only(&native_bytes, &fs::read(&out_file).unwrap())
        .unwrap_or_else(|error| panic!("{label} (-o + catalog): {:?}: {error}", runner.work));

    let out_dir = runner.work.join(format!("ares-{label}-s0-cat"));
    fs::create_dir(&out_dir).unwrap();
    let mut s0_args = vec![
        "slice".to_owned(),
        "--slice".to_owned(),
        "0".to_owned(),
        "--project-preset-catalog".to_owned(),
        catalog.to_string_lossy().into_owned(),
        "--outputdir".to_owned(),
        out_dir.to_string_lossy().into_owned(),
    ];
    s0_args.extend(ares_extra.iter().map(|arg| (*arg).to_owned()));
    s0_args.push(project.to_string_lossy().into_owned());
    run_ares(&runner.work, &format!("ares-{label}-s0-cat"), &s0_args);
    compare_plate_dirs(
        &runner.work,
        &format!("{label}-s0-cat"),
        &native_dir,
        &out_dir,
    );

    let nocat_file = runner.work.join(format!("ares-{label}-nocat.gcode"));
    let mut nocat_args = vec![
        "slice".to_owned(),
        "-o".to_owned(),
        nocat_file.to_string_lossy().into_owned(),
    ];
    nocat_args.extend(
        ares_extra
            .iter()
            .chain(without_catalog)
            .map(|arg| (*arg).to_owned()),
    );
    nocat_args.push(project.to_string_lossy().into_owned());
    run_ares(&runner.work, &format!("ares-{label}-nocat"), &nocat_args);
    compare_ordered_bytes_generator_only(&native_bytes, &fs::read(&nocat_file).unwrap())
        .unwrap_or_else(|error| panic!("{label} (-o nocat): {:?}: {error}", runner.work));
}

#[test]
fn non_bbl_3mf_catalog_matches_native_placement_and_config() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let (catalog, datadir) = catalog_paths(&runner);
    compare_non_bbl_catalog_modes(&runner, (&catalog, &datadir), "plain", (&[], &[]), &[]);
}

#[test]
fn non_bbl_3mf_catalog_with_overrides_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let (catalog, datadir) = catalog_paths(&runner);
    compare_non_bbl_catalog_modes(
        &runner,
        (&catalog, &datadir),
        "override",
        (
            &["--layer-height=0.3"],
            &["--overrides", r#"{"layer_height":"0.3"}"#],
        ),
        &[],
    );
}

#[test]
fn non_bbl_3mf_catalog_uptodate_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let (catalog, datadir) = catalog_paths(&runner);
    compare_non_bbl_catalog_modes(
        &runner,
        (&catalog, &datadir),
        "uptodate",
        (&["--uptodate"], &["--uptodate"]),
        &[],
    );
}

#[test]
fn non_bbl_3mf_catalog_partial_load_settings_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let (catalog, datadir) = catalog_paths(&runner);
    let creality = datadir.join("system/Creality");
    let machine = creality.join("machine/Creality Ender-3 0.4 nozzle.json");
    let process = creality.join("process/0.20mm Standard @Creality Ender3 0.4.json");
    for (label, preset) in [("machine-only", &machine), ("process-only", &process)] {
        let preset_str = preset.to_string_lossy().into_owned();
        compare_non_bbl_catalog_modes(
            &runner,
            (&catalog, &datadir),
            label,
            (
                &["--load-settings", &preset_str],
                &["--load-settings", &preset_str],
            ),
            &["--datadir", datadir.to_str().unwrap()],
        );
    }
}

fn two_plates_changed_bed(work: &Path) -> PathBuf {
    let source =
        fs::read(repo_root().join("tests/parity/custom-gcode-overview/two-plates.3mf")).unwrap();
    let dest = work.join("two-plates-200x200.3mf");
    repack_3mf(
        &source,
        &dest,
        |settings| {
            settings["printable_area"] = json!(["0x0", "200x0", "200x200", "0x200"]);
            settings["wipe_tower_x"] = json!(["15", "65"]);
            settings["wipe_tower_y"] = json!(["220", "80"]);
        },
        Some(|xml| {
            let saved = r#"transform="1 0 0 0 1 0 0 0 1 374 110 5""#;
            let off_center = r#"transform="1 0 0 0 1 0 0 0 1 334 75 5""#;
            assert_eq!(xml.matches(saved).count(), 1);
            xml.replacen(saved, off_center, 1)
        }),
    );
    dest
}

fn compare_uptodate_slice_catalog(
    runner: &OrcaRunner,
    (catalog, datadir): (&Path, &Path),
    project: &Path,
    (label, selection): (&str, &str),
    extra: &[&str],
) {
    let mut native_extra = vec!["--uptodate"];
    native_extra.extend_from_slice(extra);
    let native_dir = run_native_dir(
        runner,
        (datadir, project),
        (label, selection),
        &native_extra,
    );
    let out_dir = runner.work.join(format!("ares-{label}-cat"));
    fs::create_dir(&out_dir).unwrap();
    let mut args = vec![
        "slice".to_owned(),
        "--uptodate".to_owned(),
        "--slice".to_owned(),
        selection.to_owned(),
        "--project-preset-catalog".to_owned(),
        catalog.to_string_lossy().into_owned(),
        "--outputdir".to_owned(),
        out_dir.to_string_lossy().into_owned(),
    ];
    args.extend(extra.iter().map(|arg| (*arg).to_owned()));
    args.push(project.to_string_lossy().into_owned());
    run_ares(&runner.work, &format!("ares-{label}-cat"), &args);
    compare_plate_dirs(&runner.work, label, &native_dir, &out_dir);
}

#[test]
fn bbl_3mf_changed_bed_two_plates_catalog_uptodate_slice_0_1_2() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let (catalog, datadir) = catalog_paths(&runner);
    let project = two_plates_changed_bed(&runner.work);
    for selection in ["0", "1", "2"] {
        compare_uptodate_slice_catalog(
            &runner,
            (&catalog, &datadir),
            &project,
            (&format!("two-plates-s{selection}"), selection),
            &[],
        );
    }
}

#[test]
fn bbl_3mf_changed_bed_two_plates_catalog_uptodate_arrange_0_and_1() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let (catalog, datadir) = catalog_paths(&runner);
    let project = two_plates_changed_bed(&runner.work);
    for selection in ["0", "1", "2"] {
        for arrange in ["0", "1"] {
            compare_uptodate_slice_catalog(
                &runner,
                (&catalog, &datadir),
                &project,
                (&format!("two-plates-s{selection}-a{arrange}"), selection),
                &["--arrange", arrange],
            );
        }
    }
}

#[test]
fn bbl_3mf_changed_bed_exclude_area_catalog_uptodate_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let (catalog, datadir) = catalog_paths(&runner);
    let source =
        fs::read(repo_root().join("tests/parity/adaptive-octree-spacing/baseline.3mf")).unwrap();
    let project = runner.work.join("x1c-excl-changed.3mf");
    repack_3mf(
        &source,
        &project,
        |settings| {
            settings["bed_exclude_area"] = json!(["0x0"]);
        },
        None,
    );
    for (label, extra) in [
        ("x1c-excl-default", &[][..]),
        ("x1c-excl-a0", &["--arrange", "0"]),
        ("x1c-excl-a1", &["--arrange", "1"]),
    ] {
        compare_uptodate_slice_catalog(
            &runner,
            (&catalog, &datadir),
            &project,
            (label, "0"),
            extra,
        );
    }
}
