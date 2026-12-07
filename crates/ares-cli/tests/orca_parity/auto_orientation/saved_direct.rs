use std::{fs, path::Path};

use super::{OrcaRunner, asymmetric_project};
use crate::{
    artifacts,
    case_support::invoke_cli,
    golden::{
        GeneratorKind, compare_ordered_bytes_generator_only, first_difference,
        normalize_one_generator_line,
    },
    native_environment,
};

#[test]
fn force_orient_changes_the_selected_saved_plate() {
    compare("forced", Some("1"), 30, 6.0);
}

#[test]
fn disable_orient_preserves_the_selected_saved_plate() {
    compare("disabled", Some("0"), 81, 16.2);
}

#[test]
fn omitted_orient_preserves_the_selected_saved_plate() {
    compare("omitted", None, 81, 16.2);
}

fn compare(tag: &str, orient: Option<&'static str>, layers: usize, max_z: f64) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        native_environment::skipped("saved plate orientation Native unavailable");
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("saved-plate-orient-{tag}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let saved = root.join("asymmetric.3mf");
    fs::write(&saved, asymmetric_project(None)).unwrap();
    let saved = saved.to_str().unwrap();
    let args = |orient: Option<&'static str>| {
        orient
            .into_iter()
            .flat_map(|value| ["--orient", value])
            .chain(["--slice", "1", "--outputdir", "out", saved])
            .collect::<Vec<_>>()
    };
    let argv = args(orient);
    let native = slice(runner.bin(), &root, "native", &argv);
    let text = std::str::from_utf8(&native).unwrap();
    let layer_header = format!("; total layer number: {layers}");
    assert!(
        text.lines().any(|line| line == layer_header),
        "Native layers at {root:?}"
    );
    let actual_z = text
        .lines()
        .filter_map(|line| line.strip_prefix(";Z:"))
        .map(|z| z.parse::<f64>().unwrap())
        .reduce(f64::max);
    assert_eq!(actual_z, Some(max_z), "Native max layer Z at {root:?}");
    if orient == Some("0") {
        let omitted = slice(runner.bin(), &root, "native-omitted", &args(None));
        let normalize = |gcode: &[u8]| {
            normalize_one_generator_line(gcode, GeneratorKind::Orca)
                .unwrap_or_else(|error| panic!("Native at {root:?}: {error}"))
        };
        if let Some(difference) = first_difference(&normalize(&omitted), &normalize(&native)) {
            panic!("Native orient 0 vs omitted at {root:?}: {difference}");
        }
    }
    let ares = slice(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    compare_ordered_bytes_generator_only(&native, &ares)
        .unwrap_or_else(|difference| panic!("Native vs Ares at {root:?}: {difference}"));
}

fn slice(bin: &Path, root: &Path, engine: &str, argv: &[&str]) -> Vec<u8> {
    let run = root.join(engine);
    let cwd = run.join("cwd");
    let out = cwd.join("out");
    fs::create_dir_all(&out).unwrap();
    assert_eq!(
        invoke_cli(bin, &cwd, argv),
        Some(0),
        "{engine} at {root:?}: {}",
        fs::read_to_string(run.join("stderr.log")).unwrap(),
    );
    let report: serde_json::Value =
        serde_json::from_slice(&fs::read(out.join("result.json")).unwrap()).unwrap();
    assert_eq!(report["return_code"], 0, "{engine} report at {out:?}");
    assert_eq!(report["plate_index"], 1, "{engine} plate at {out:?}");
    fs::read(out.join("plate_1.gcode")).unwrap()
}
