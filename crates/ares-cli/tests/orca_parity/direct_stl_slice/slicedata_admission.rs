use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

use super::normalized_gcode;
use crate::{
    artifacts, case_support::fifo_case, native_wall_clock::result_comparison_bytes,
    runner::OrcaRunner,
};

const CUBE: &[u8] = include_bytes!("../../../../../tests/parity/cube10.stl");

fn preset_paths() -> (String, String) {
    let profiles = crate::runner::repo_root().join("OrcaSlicer/resources/profiles/BBL");
    let machine = profiles.join("machine/Bambu Lab X1 Carbon 0.4 nozzle.json");
    let process = profiles.join("process/0.20mm Standard @BBL X1C.json");
    let filament = profiles.join("filament/Bambu PLA Basic @BBL X1C.json");
    (
        format!("{};{}", machine.display(), process.display()),
        filament.display().to_string(),
    )
}

fn root() -> PathBuf {
    tempfile::Builder::new()
        .prefix("slicedata-admission-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep()
}

fn make_cache(
    bin: &Path,
    root: &Path,
    name: &str,
    model: &Path,
    (settings, filament): &(String, String),
) -> PathBuf {
    let cache = root.join(name);
    fs::create_dir(&cache).unwrap();
    let args = vec![
        "--debug",
        "0",
        "--export-slicedata",
        cache.to_str().unwrap(),
        "--slice",
        "1",
        "--outputdir",
        "out",
        "--load-settings",
        settings,
        "--load-filaments",
        filament,
    ];
    let cwd = root.join(format!("{name}-setup"));
    fifo_case::run(bin, &cwd, model, &args, (false, 0));
    assert!(
        cache.join("1/obj_22.json").exists(),
        "cache was not written"
    );
    cache
}

struct Fixture<'a> {
    runner: &'a OrcaRunner,
    root: &'a Path,
    model: &'a Path,
    native_cache: &'a Path,
    ares_cache: &'a Path,
}

fn run_case(
    fixture: &Fixture<'_>,
    name: &str,
    expected_exit: i32,
    args: &dyn Fn(&Path) -> Vec<String>,
) {
    let ares_bin = Path::new(env!("CARGO_BIN_EXE_ares"));
    let native_cwd = fixture.root.join(format!("{name}-native"));
    let ares_cwd = fixture.root.join(format!("{name}-ares"));
    let native_args = args(fixture.native_cache);
    let ares_args = args(fixture.ares_cache);
    let native_argv = native_args.iter().map(String::as_str).collect::<Vec<_>>();
    let ares_argv = ares_args.iter().map(String::as_str).collect::<Vec<_>>();
    fifo_case::run(
        fixture.runner.bin(),
        &native_cwd,
        fixture.model,
        &native_argv,
        (false, expected_exit),
    );
    fifo_case::run(
        ares_bin,
        &ares_cwd,
        fixture.model,
        &ares_argv,
        (false, expected_exit),
    );
    compare_outputs(&native_cwd, &ares_cwd, name);
}

fn compare_outputs(native: &Path, ares: &Path, name: &str) {
    let expected = products(native);
    let actual = products(ares);
    assert_eq!(
        expected.keys().collect::<Vec<_>>(),
        actual.keys().collect::<Vec<_>>(),
        "{name}: output inventory differs"
    );
    for (path, bytes) in expected {
        let other = &actual[&path];
        if path.ends_with("result.json") {
            assert_eq!(
                result_comparison_bytes(&bytes),
                result_comparison_bytes(other),
                "{name}: {path} differs"
            );
        } else if path.ends_with(".gcode") {
            assert_eq!(
                normalized_gcode(&native.join(&path)),
                normalized_gcode(&ares.join(&path)),
                "{name}: {path} differs"
            );
        } else {
            assert_eq!(&bytes, other, "{name}: {path} differs");
        }
    }
}

fn products(cwd: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut files = BTreeMap::new();
    collect(cwd, cwd, &mut files);
    files
}

fn collect(root: &Path, directory: &Path, files: &mut BTreeMap<String, Vec<u8>>) {
    for entry in fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        let relative = path.strip_prefix(root).unwrap();
        let first = relative.components().next().unwrap().as_os_str();
        if matches!(
            first.to_str(),
            Some(
                "exit"
                    | "stdout"
                    | "stderr"
                    | "argv"
                    | "app"
                    | "progress.fifo"
                    | "progress.ndjson"
                    | "reader-exit"
            )
        ) {
            continue;
        }
        if path.is_dir() {
            collect(root, &path, files);
        } else {
            files.insert(
                relative.to_string_lossy().into_owned(),
                fs::read(&path).unwrap(),
            );
        }
    }
}

fn push_presets(args: &mut Vec<String>, (settings, filament): &(String, String)) {
    args.extend([
        "--load-settings".to_owned(),
        settings.clone(),
        "--load-filaments".to_owned(),
        filament.clone(),
    ]);
}

#[test]
fn direct_stl_load_slicedata_admission_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = root();
    let model = root.join("model.stl");
    fs::write(&model, CUBE).unwrap();
    let presets = preset_paths();
    let native_cache = make_cache(runner.bin(), &root, "native-cache", &model, &presets);
    let ares_bin = Path::new(env!("CARGO_BIN_EXE_ares"));
    let ares_cache = make_cache(ares_bin, &root, "ares-cache", &model, &presets);
    let empty = root.join("empty-cache");
    fs::create_dir(&empty).unwrap();
    let missing = root.join("missing-cache");
    let cache = |cache: &Path| cache.to_string_lossy().into_owned();
    let fixture = Fixture {
        runner: &runner,
        root: &root,
        model: &model,
        native_cache: &native_cache,
        ares_cache: &ares_cache,
    };
    let run = |name: &str, exit: i32, args: &dyn Fn(&Path) -> Vec<String>| {
        run_case(&fixture, name, exit, args);
    };
    run("c4_stl_cache", 0, &|cache_path| {
        let mut args = vec![
            "--debug".to_owned(),
            "0".to_owned(),
            "--load-slicedata".to_owned(),
            cache(cache_path),
            "--slice".to_owned(),
            "1".to_owned(),
            "--outputdir".to_owned(),
            "out".to_owned(),
        ];
        push_presets(&mut args, &presets);
        args
    });
    run("c4_empty", 0, &|_| {
        let mut args = vec![
            "--debug".to_owned(),
            "0".to_owned(),
            "--load-slicedata".to_owned(),
            cache(&empty),
            "--slice".to_owned(),
            "1".to_owned(),
            "--outputdir".to_owned(),
            "out".to_owned(),
        ];
        push_presets(&mut args, &presets);
        args
    });
    run("c4_missing", 0, &|_| {
        let mut args = vec![
            "--debug".to_owned(),
            "0".to_owned(),
            "--load-slicedata".to_owned(),
            cache(&missing),
            "--slice".to_owned(),
            "1".to_owned(),
            "--outputdir".to_owned(),
            "out".to_owned(),
        ];
        push_presets(&mut args, &presets);
        args
    });
    run("c4_stl_cache_slice0", 0, &|cache_path| {
        let mut args = vec![
            "--debug".to_owned(),
            "0".to_owned(),
            "--load-slicedata".to_owned(),
            cache(cache_path),
            "--slice".to_owned(),
            "0".to_owned(),
            "--outputdir".to_owned(),
            "out".to_owned(),
        ];
        push_presets(&mut args, &presets);
        args
    });
    run("c4_default_route", 205, &|cache_path| {
        vec![
            "--debug".to_owned(),
            "0".to_owned(),
            "--load-slicedata".to_owned(),
            cache(cache_path),
            "--slice".to_owned(),
            "1".to_owned(),
            "--outputdir".to_owned(),
            "out".to_owned(),
        ]
    });
    run("c4_load_export_conflict", 254, &|cache_path| {
        let mut args = vec![
            "--debug".to_owned(),
            "0".to_owned(),
            "--load-slicedata".to_owned(),
            cache(cache_path),
            "--export-slicedata".to_owned(),
            cache_path
                .with_file_name("cache2")
                .to_string_lossy()
                .into_owned(),
            "--slice".to_owned(),
            "1".to_owned(),
            "--outputdir".to_owned(),
            "out".to_owned(),
        ];
        push_presets(&mut args, &presets);
        args
    });
    run("c4_load_repetitions", 254, &|cache_path| {
        let mut args = vec![
            "--debug".to_owned(),
            "0".to_owned(),
            "--load-slicedata".to_owned(),
            cache(cache_path),
            "--slice".to_owned(),
            "1".to_owned(),
            "--repetitions".to_owned(),
            "2".to_owned(),
            "--outputdir".to_owned(),
            "out".to_owned(),
        ];
        push_presets(&mut args, &presets);
        args
    });
    run("c4_load_info", 0, &|cache_path| {
        vec![
            "--debug".to_owned(),
            "0".to_owned(),
            "--load-slicedata".to_owned(),
            cache(cache_path),
            "--info".to_owned(),
        ]
    });
    run("c4_load_no_action", 0, &|cache_path| {
        vec![
            "--debug".to_owned(),
            "0".to_owned(),
            "--load-slicedata".to_owned(),
            cache(cache_path),
        ]
    });
}
