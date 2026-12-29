//! `--ensure-on-bed` for BBL-family plain 3MF inputs with loaded presets.
use std::fs;
use std::path::Path;

use super::super::OrcaRunner;
use super::plain_multi_support::export;
use crate::{
    load_settings_cli::banner_normalized, native_wall_clock::result_comparison_bytes,
    runner::repo_root,
};

#[test]
fn bbl_loaded_presets_ensure_on_bed_without_arrange_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("bbl-ensure-no-arrange");
    let presets = repo_root().join("tests/parity/arachne");
    let settings = format!(
        "{};{}",
        presets.join("machine.json").display(),
        presets.join("process.json").display()
    );
    let filament = presets.join("filament.json").display().to_string();
    for fixture in ["bambu-future-format.3mf", "bambu-versioned-components.3mf"] {
        for ensure in [false, true] {
            let input = fs::read(
                repo_root()
                    .join("tests/parity/three-mf-geometry-import")
                    .join(fixture),
            )
            .unwrap();
            let base = root.join(format!("{fixture}-{ensure}"));
            let mut argv = vec![
                "--load-settings",
                settings.as_str(),
                "--load-filaments",
                filament.as_str(),
                "--slice",
                "0",
            ];
            if ensure {
                argv.push("--ensure-on-bed");
            }
            argv.extend(["--outputdir", "out", "input.3mf"]);
            let files: &[(&str, &[u8])] = &[("input.3mf", input.as_slice())];
            let (native, native_dir) = export(&base, "native", runner.bin(), &argv, files);
            let (ares, ares_dir) = export(
                &base,
                "ares",
                Path::new(env!("CARGO_BIN_EXE_ares")),
                &argv,
                files,
            );
            assert_eq!(
                ares.status.code(),
                native.status.code(),
                "exit differs for {fixture} ensure={ensure}: Native {:?}, Ares {:?}",
                String::from_utf8_lossy(&native.stderr),
                String::from_utf8_lossy(&ares.stderr)
            );
            assert_eq!(
                ares_dir.join("result.json").exists(),
                native_dir.join("result.json").exists(),
                "result.json presence differs for {fixture} ensure={ensure}"
            );
            if native_dir.join("result.json").exists() {
                assert_eq!(
                    result_comparison_bytes(&fs::read(ares_dir.join("result.json")).unwrap()),
                    result_comparison_bytes(&fs::read(native_dir.join("result.json")).unwrap()),
                    "result.json differs for {fixture} ensure={ensure}"
                );
            }
            let gcode = |dir: &Path| {
                let path = dir.join("out/plate_1.gcode");
                if path.exists() {
                    Some(banner_normalized(&fs::read(path).unwrap()))
                } else {
                    None
                }
            };
            assert_eq!(
                gcode(&ares_dir),
                gcode(&native_dir),
                "G-code differs for {fixture} ensure={ensure}"
            );
        }
    }
}
