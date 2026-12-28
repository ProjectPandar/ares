//! Saved-project CLI preset sliced export arrangement
//! (`OrcaSlicer.cpp:5687,6016-6034`).

use std::{
    ffi::OsString,
    fs,
    io::Read,
    path::{Path, PathBuf},
};

use super::temp_root;
use crate::{
    case_support::cli_no_check::{inventory, run},
    golden::compare_ordered_bytes_generator_only,
    native_wall_clock::result_comparison_bytes,
    runner::{OrcaRunner, repo_root},
};

fn profiles() -> PathBuf {
    repo_root().join("OrcaSlicer/resources/profiles")
}

fn archive_members(path: &Path) -> Vec<(String, Vec<u8>)> {
    let mut zip = zip::ZipArchive::new(fs::File::open(path).unwrap()).unwrap();
    (0..zip.len())
        .map(|index| {
            let mut member = zip.by_index(index).unwrap();
            let mut bytes = Vec::new();
            member.read_to_end(&mut bytes).unwrap();
            (member.name().to_owned(), bytes)
        })
        .collect()
}

fn member<'a>(members: &'a [(String, Vec<u8>)], name: &str) -> &'a [u8] {
    members
        .iter()
        .find(|(entry, _)| entry == name)
        .map(|(_, bytes)| bytes.as_slice())
        .unwrap_or_else(|| panic!("archive member {name} missing"))
}

#[test]
fn saved_bbl_slice_zero_export_with_presets_uses_saved_arranger_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("saved-bbl-slice-zero-export-arrange-");
    fs::copy(
        repo_root().join("tests/parity/type1-petg-switcher/pla-on.3mf"),
        root.join("project.3mf"),
    )
    .unwrap();
    let machine = profiles().join("BBL/machine/Bambu Lab A1 0.6 nozzle.json");
    let process = profiles().join("BBL/process/0.30mm Strength @BBL A1 0.6 nozzle.json");
    let filament = profiles().join("BBL/filament/Bambu PLA Basic @BBL A1.json");
    let settings = format!("{};{}", machine.display(), process.display());
    let argv: Vec<OsString> = [
        "--load-settings".to_owned(),
        settings,
        "--load-filaments".to_owned(),
        filament.display().to_string(),
        "--slice".to_owned(),
        "0".to_owned(),
        "--arrange".to_owned(),
        "1".to_owned(),
        "--export-3mf".to_owned(),
        "export.3mf".to_owned(),
        "--outputdir".to_owned(),
        "out".to_owned(),
    ]
    .into_iter()
    .map(OsString::from)
    .chain([root.join("project.3mf").into_os_string()])
    .collect();
    fs::write(root.join("argv.json"), serde_json::to_vec(&argv).unwrap()).unwrap();
    let native = run(runner.bin(), &root, "native", &argv);
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    let out = |engine: &str| root.join(engine).join("cwd/out");
    let (native_out, ares_out) = (out("native"), out("ares"));
    assert_eq!(native.status.code(), Some(0), "Native at {root:?}");
    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    assert_eq!(ares.stdout, native.stdout, "stdout at {root:?}");
    assert_eq!(ares.stderr, native.stderr, "stderr at {root:?}");
    assert_eq!(
        inventory(&ares_out),
        inventory(&native_out),
        "inventory at {root:?}"
    );
    assert_eq!(
        result_comparison_bytes(&fs::read(ares_out.join("result.json")).unwrap()),
        result_comparison_bytes(&fs::read(native_out.join("result.json")).unwrap()),
        "result.json at {root:?}"
    );
    let native_members = archive_members(&native_out.join("export.3mf"));
    let ares_members = archive_members(&ares_out.join("export.3mf"));
    let mut native_names: Vec<_> = native_members
        .iter()
        .map(|(name, _)| name.clone())
        .collect();
    let mut ares_names: Vec<_> = ares_members.iter().map(|(name, _)| name.clone()).collect();
    native_names.sort_unstable();
    ares_names.sort_unstable();
    assert_eq!(ares_names, native_names, "member names at {root:?}");
    for name in [
        "3D/3dmodel.model",
        "Metadata/plate_1.json",
        "Metadata/project_settings.config",
    ] {
        assert_eq!(
            member(&ares_members, name),
            member(&native_members, name),
            "{name} at {root:?}"
        );
    }
    compare_ordered_bytes_generator_only(
        member(&native_members, "Metadata/plate_1.gcode"),
        member(&ares_members, "Metadata/plate_1.gcode"),
    )
    .unwrap_or_else(|difference| panic!("plate G-code at {root:?}: {difference}"));
}
