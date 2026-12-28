//! Store-only `plugins` and `slicing_pipeline_plugin` CLI values.

use std::{fs, process::Command};

use crate::{
    OrcaRunner, golden,
    runner::{
        application,
        stages::{self, Stage},
    },
};

const PROJECT: &[u8] = include_bytes!(
    "../../../../tests/parity/machine-acceleration-cache-rounding/stock-control.3mf"
);

#[test]
fn plugins_and_pipeline_plugin_values_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for flag in ["--plugins", "--slicing-pipeline-plugin"] {
        let cases = [
            vec![format!("{flag}=alpha")],
            vec![format!("{flag}=alpha;beta")],
            vec![format!("{flag}=alpha"), format!("{flag}=beta")],
            vec![flag.to_owned(), String::new()],
        ];
        for (index, extra) in cases.iter().enumerate() {
            let root = tempfile::Builder::new()
                .prefix("cli-plugin-values-")
                .tempdir_in(crate::artifacts::root_from_env().unwrap())
                .unwrap()
                .keep();
            fs::write(root.join("input.3mf"), PROJECT).unwrap();
            fs::create_dir(root.join("native-out")).unwrap();
            fs::create_dir(root.join("ares-out")).unwrap();

            let mut native_slice = vec!["--slice".to_owned(), "1".to_owned()];
            native_slice.extend(extra.iter().cloned());
            native_slice.extend([
                "--outputdir".to_owned(),
                "native-out".to_owned(),
                "input.3mf".to_owned(),
            ]);
            stages::run(runner.bin(), native_slice.clone(), Stage::Slice, &root)
                .unwrap_or_else(|error| panic!("Native slice {flag}/{index}: {error}; {root:?}"));
            let mut ares_slice = native_slice.clone();
            let pos = ares_slice.iter().position(|x| x == "native-out").unwrap();
            ares_slice[pos] = "ares-out".to_owned();
            let output = Command::new(env!("CARGO_BIN_EXE_ares"))
                .current_dir(&root)
                .args(&ares_slice)
                .output()
                .unwrap();
            assert_eq!(output.status.code(), Some(0), "{flag}/{index}: {root:?}");
            assert!(
                golden::compare_ordered_bytes_generator_only(
                    &fs::read(root.join("native-out/plate_1.gcode")).unwrap(),
                    &fs::read(root.join("ares-out/plate_1.gcode")).unwrap(),
                )
                .is_ok(),
                "{flag}/{index}: G-code differs at {root:?}"
            );

            let mut native_export = vec!["--export-settings".to_owned(), "native.json".to_owned()];
            native_export.extend(extra.iter().cloned());
            native_export.push("input.3mf".to_owned());
            stages::run(runner.bin(), native_export.clone(), Stage::Export, &root)
                .unwrap_or_else(|error| panic!("Native export {flag}/{index}: {error}; {root:?}"));
            let mut ares_export = native_export.clone();
            ares_export[1] = "ares.json".to_owned();
            let output = Command::new(env!("CARGO_BIN_EXE_ares"))
                .current_dir(&root)
                .args(&ares_export)
                .output()
                .unwrap();
            assert_eq!(output.status.code(), Some(0), "{flag}/{index}: {root:?}");
            let native: serde_json::Value =
                serde_json::from_slice(&fs::read(root.join("native.json")).unwrap()).unwrap();
            let ares: serde_json::Value =
                serde_json::from_slice(&fs::read(root.join("ares.json")).unwrap()).unwrap();
            assert_eq!(native, ares, "{flag}/{index}: settings differ at {root:?}");
        }
    }
    let _ = application::cli_command;
}
