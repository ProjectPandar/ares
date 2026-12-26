use std::{
    collections::BTreeSet,
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
};

use crate::{
    artifacts, case_support::cli_run, golden::compare_ordered_bytes_generator_only,
    native_wall_clock::result_comparison_bytes, runner::OrcaRunner,
};

const MK4_STOCK: &[u8] =
    include_bytes!("../../../../../../tests/parity/adaptive-cubic-bodies/mk4-stock.3mf");
const TWO_CUBES: &[u8] = include_bytes!(
    "../../../../../../tests/parity/aligned-seam-rotated-object/rotated-two-cubes.3mf"
);
const LARGE_BED: &str = "0x0,3000x0,3000x3000,0x3000";

#[test]
fn large_bed_arrange_places_objects_like_native() {
    for (label, bed) in [
        ("2147x2147", "0x0,2147x0,2147x2147,0x2147"),
        ("2147x1500", "0x0,2147x0,2147x1500,0x1500"),
    ] {
        compare_cli(&format!("large-bed-arrange-{label}"), TWO_CUBES, |input| {
            [
                "--debug",
                "0",
                "--arrange",
                "1",
                "--slice",
                "0",
                "--printable-area",
                bed,
                "--outputdir",
                "out",
            ]
            .into_iter()
            .map(OsString::from)
            .chain([input.as_os_str().to_owned()])
            .collect()
        });
    }
}

#[test]
fn large_bed_export_settings_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let saved = resave_native(&runner, MK4_STOCK);
    compare_cli_with(&runner, "large-bed-export-settings", &saved, |input| {
        [
            "--debug",
            "0",
            "--export-settings",
            "settings.json",
            "--printable-area",
            LARGE_BED,
        ]
        .into_iter()
        .map(OsString::from)
        .chain([input.as_os_str().to_owned()])
        .collect()
    });
}

fn resave_native(runner: &OrcaRunner, input: &[u8]) -> Vec<u8> {
    let root = tempfile::Builder::new()
        .prefix("large-bed-resave")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let input_path = root.join("input.3mf");
    fs::write(&input_path, input).unwrap();
    let argv = vec![
        OsString::from("--export-3mf"),
        OsString::from("saved.3mf"),
        input_path.as_os_str().to_owned(),
    ];
    let output = cli_run(runner.bin(), &root, "resave", &argv);
    assert!(
        output.status.success(),
        "Native resave failed at {root:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    fs::read(root.join("resave/cwd/saved.3mf")).unwrap()
}

fn compare_cli(label: &str, input: &[u8], args: impl Fn(&Path) -> Vec<OsString>) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    compare_cli_with(&runner, label, input, args);
}

fn compare_cli_with(
    runner: &OrcaRunner,
    label: &str,
    input: &[u8],
    args: impl Fn(&Path) -> Vec<OsString>,
) {
    let root = tempfile::Builder::new()
        .prefix(label)
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let input_path = root.join("input.3mf");
    fs::write(&input_path, input).unwrap();
    let argv = args(&input_path);
    let native = cli_run(runner.bin(), &root, "native", &argv);
    let replay = cli_run(runner.bin(), &root, "native-replay", &argv);
    let ares = cli_run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    for (engine, output) in [
        ("native", &native),
        ("native-replay", &replay),
        ("ares", &ares),
    ] {
        assert!(
            output.status.success(),
            "{engine} failed at {root:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    let native_dir = root.join("native/cwd");
    let replay_dir = root.join("native-replay/cwd");
    let ares_dir = root.join("ares/cwd");
    assert_eq!(
        files(&native_dir),
        files(&ares_dir),
        "inventory at {root:?}"
    );
    for relative in files(&native_dir) {
        let native_bytes = fs::read(native_dir.join(&relative)).unwrap();
        let replay_bytes = fs::read(replay_dir.join(&relative)).unwrap();
        let ares_bytes = fs::read(ares_dir.join(&relative)).unwrap();
        match relative.extension().and_then(|ext| ext.to_str()) {
            Some("gcode") => {
                let normalize = |bytes: &[u8]| {
                    crate::golden::normalize_one_generator_line(
                        bytes,
                        crate::golden::GeneratorKind::Orca,
                    )
                    .unwrap()
                };
                assert_eq!(
                    normalize(&native_bytes),
                    normalize(&replay_bytes),
                    "{relative:?} replay"
                );
                compare_ordered_bytes_generator_only(&native_bytes, &ares_bytes)
                    .unwrap_or_else(|error| panic!("{relative:?} at {root:?}: {error}"));
            }
            Some("json") if relative.file_name().unwrap() == "result.json" => {
                assert_eq!(
                    result_comparison_bytes(&native_bytes),
                    result_comparison_bytes(&ares_bytes),
                    "{relative:?} at {root:?}"
                );
            }
            _ => assert_eq!(native_bytes, ares_bytes, "{relative:?} at {root:?}"),
        }
    }
}

fn files(root: &Path) -> BTreeSet<PathBuf> {
    fn visit(root: &Path, directory: &Path, paths: &mut BTreeSet<PathBuf>) {
        for entry in fs::read_dir(directory).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                visit(root, &path, paths);
            } else {
                paths.insert(path.strip_prefix(root).unwrap().to_owned());
            }
        }
    }
    let mut paths = BTreeSet::new();
    visit(root, root, &mut paths);
    paths
}
