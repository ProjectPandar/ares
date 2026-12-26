use std::{fs, path::Path};

use super::super::{SETTINGS, STL, invoke, read_members, write_inputs};
use super::compare;
use crate::OrcaRunner;

#[test]
fn saved_single_plate_has_filament_switcher_matches_native() {
    compare(
        "adaptive-cubic-bodies/x1c-stock.3mf",
        "0",
        &["--has-filament-switcher=1"],
        "Metadata/slice_info.config",
        |native, ares| {
            let native_text = std::str::from_utf8(native).unwrap();
            let ares_text = std::str::from_utf8(ares).unwrap();
            assert!(
                native_text.contains(r#"<metadata key="has_filament_switcher" value="true"/>"#),
                "Native slice_info.config must enable has_filament_switcher"
            );
            assert_eq!(ares_text, native_text);
        },
    );
}

#[test]
fn saved_multi_plate_has_filament_switcher_matches_native() {
    compare(
        "custom-gcode-overview/two-plates.3mf",
        "0",
        &["--has-filament-switcher=1"],
        "Metadata/slice_info.config",
        |native, ares| {
            let native_text = std::str::from_utf8(native).unwrap();
            let ares_text = std::str::from_utf8(ares).unwrap();
            assert_eq!(
                native_text
                    .matches(r#"<metadata key="has_filament_switcher" value="true"/>"#)
                    .count(),
                2,
                "Native multi-plate slice_info.config must enable has_filament_switcher on both plates"
            );
            assert_eq!(ares_text, native_text);
        },
    );
}

#[test]
fn direct_stl_has_filament_switcher_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("stl-switcher");
    let native_cwd = root.join("native").join("run");
    let ares_cwd = root.join("ares").join("run");
    fs::create_dir_all(&native_cwd).unwrap();
    fs::create_dir_all(&ares_cwd).unwrap();
    write_inputs(&native_cwd);
    for file in ["machine.json", "process.json", "filament.json", STL] {
        fs::copy(native_cwd.join(file), ares_cwd.join(file)).unwrap();
    }
    let mut argv = SETTINGS.to_vec();
    argv.extend([
        "--has-filament-switcher=1",
        "--slice",
        "0",
        "--export-3mf",
        "export.3mf",
        STL,
    ]);
    let run = |bin: &Path, cwd: &Path, engine: &str| {
        assert_eq!(
            invoke(bin, cwd, &argv),
            Some(0),
            "{engine} export failed in {}",
            cwd.display()
        );
        let members = read_members(&cwd.join("export.3mf"));
        let bytes = &members
            .iter()
            .find(|entry| entry.name == "Metadata/slice_info.config")
            .expect("Metadata/slice_info.config present")
            .bytes;
        String::from_utf8(bytes.clone()).unwrap()
    };
    let native = run(runner.bin(), &native_cwd, "native");
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &ares_cwd, "ares");
    assert!(
        native.contains(r#"<metadata key="has_filament_switcher" value="true"/>"#),
        "Native direct-STL slice_info.config must enable has_filament_switcher"
    );
    assert_eq!(ares, native);
}
