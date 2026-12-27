use super::{
    OrcaRunner, OsString, Path, artifacts, fixture_arguments, fs, inventory, normalized_gcode,
    normalized_report, run,
};

const DATADIR: &str = "data/nested";
const SENTINEL: &[u8] = b"preserve\n";

#[derive(Clone, Copy)]
enum DataDir {
    Omitted,
    Empty,
    New,
    Existing,
    Blocked,
}

#[test]
fn datadir_before_slice_creates_only_the_requested_directories() {
    compare(DataDir::New, true);
}

#[test]
fn datadir_after_slice_creates_only_the_requested_directories() {
    compare(DataDir::New, false);
}

#[test]
fn datadir_preserves_existing_directory_contents() {
    compare(DataDir::Existing, false);
}

#[test]
fn blocked_datadir_before_slice_exits_without_a_report() {
    compare(DataDir::Blocked, true);
}

#[test]
fn blocked_datadir_after_slice_exits_without_a_report() {
    compare(DataDir::Blocked, false);
}

#[test]
fn omitted_datadir_does_not_create_the_directory() {
    compare(DataDir::Omitted, false);
}

#[test]
fn empty_datadir_slices_without_creating_a_directory() {
    compare(DataDir::Empty, false);
}

#[test]
fn datadir_with_plate_one_selection_matches_native() {
    compare_selection("1", &[], false);
}

#[test]
fn datadir_with_multiple_stls_and_assemble_matches_native() {
    compare_selection("1", &["--assemble"], true);
}

#[test]
fn datadir_with_obj_input_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("direct-stl-datadir-obj-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let obj = root.join("cube.obj");
    fs::write(
        &obj,
        "v 0 0 0\nv 10 0 0\nv 10 10 0\nv 0 10 0\n\
         v 0 0 10\nv 10 0 10\nv 10 10 10\nv 0 10 10\n\
         f 1 4 3 2\nf 5 6 7 8\nf 1 2 6 5\nf 2 3 7 6\nf 3 4 8 7\nf 4 1 5 8\n",
    )
    .unwrap();
    let mut argv = fixture_arguments(&root, "0")(&["--datadir", DATADIR]);
    *argv.last_mut().unwrap() = obj.into_os_string();
    compare_argv(&runner, &root, &argv);
}

fn compare_selection(selection: &str, extra: &[&str], duplicate_input: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("direct-stl-datadir-sel-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let mut extra_args = vec!["--datadir", DATADIR];
    extra_args.extend_from_slice(extra);
    let mut argv = fixture_arguments(&root, "0")(&extra_args);
    assert_eq!(argv[0], "--slice");
    argv[1] = OsString::from(selection);
    if duplicate_input {
        let input = argv.last().unwrap().clone();
        argv.push(input);
    }
    compare_argv(&runner, &root, &argv);
}

fn compare_argv(runner: &OrcaRunner, root: &Path, argv: &[OsString]) {
    let observe = |bin: &Path, engine: &str| {
        let cwd = root.join("cwd");
        fs::create_dir(&cwd).unwrap();
        let output = run(bin, root, engine, argv);
        let cwd = root.join(engine).join("cwd");
        let out = cwd.join("out");
        assert_eq!(
            output.status.code(),
            Some(0),
            "{cwd:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let data_tree = super::super::super::cli_no_check::inventory(&cwd)
            .into_iter()
            .filter(|name| name == "data" || name.starts_with("data/"))
            .collect::<Vec<_>>();
        assert_eq!(data_tree, ["data/", "data/nested/"], "{cwd:?}");
        assert_eq!(inventory(&out), ["plate_1.gcode", "result.json"], "{out:?}");
        (
            normalized_report(&out),
            normalized_gcode(&out.join("plate_1.gcode")),
        )
    };
    let (native_report, native_gcode) = observe(runner.bin(), "native");
    let (report, gcode) = observe(Path::new(env!("CARGO_BIN_EXE_ares")), "ares");
    assert_eq!(native_report["return_code"], 0, "{root:?}");
    assert_eq!(report, native_report, "whole normalized report at {root:?}");
    assert!(gcode == native_gcode, "whole normalized G-code at {root:?}");
}

fn compare(state: DataDir, before_slice: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("direct-stl-datadir-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let args = fixture_arguments(&root, "0");
    let argv = match (state, before_slice) {
        (DataDir::Omitted, _) => args(&[]),
        (DataDir::Empty, _) => args(&["--datadir", ""]),
        (_, true) => ["--datadir", DATADIR]
            .into_iter()
            .map(OsString::from)
            .chain(args(&[]))
            .collect(),
        (_, false) => args(&["--datadir", DATADIR]),
    };
    let observe = |bin: &Path, engine: &str| {
        let cwd = root.join("cwd");
        fs::create_dir(&cwd).unwrap();
        match state {
            DataDir::Existing => {
                let dir = cwd.join(DATADIR);
                fs::create_dir_all(&dir).unwrap();
                fs::write(dir.join("sentinel"), SENTINEL).unwrap();
            }
            DataDir::Blocked => fs::write(cwd.join("data"), SENTINEL).unwrap(),
            _ => {}
        }
        let output = run(bin, &root, engine, &argv);
        let cwd = root.join(engine).join("cwd");
        let out = cwd.join("out");
        let blocked = matches!(state, DataDir::Blocked);
        assert_eq!(
            output.status.code(),
            Some(if blocked { 254 } else { 0 }),
            "{cwd:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let data_tree = super::super::super::cli_no_check::inventory(&cwd)
            .into_iter()
            .filter(|name| name == "data" || name.starts_with("data/"))
            .collect::<Vec<_>>();
        let expected: &[&str] = match state {
            DataDir::New => &["data/", "data/nested/"],
            DataDir::Existing => &["data/", "data/nested/", "data/nested/sentinel"],
            DataDir::Blocked => &["data"],
            DataDir::Omitted | DataDir::Empty => &[],
        };
        assert_eq!(data_tree, expected, "{cwd:?}");
        if matches!(state, DataDir::Existing) {
            assert_eq!(
                fs::read(cwd.join(DATADIR).join("sentinel")).unwrap(),
                SENTINEL
            );
        }
        assert!(!cwd.join("result.json").exists(), "{cwd:?}");
        if blocked {
            assert_eq!(
                output.stderr,
                b"Could not create data directory: data/nested\nsetup params error\n",
                "{cwd:?}"
            );
            assert_eq!(fs::read(cwd.join("data")).unwrap(), SENTINEL);
            assert!(inventory(&out).is_empty(), "{out:?}");
            None
        } else {
            assert_eq!(inventory(&out), ["plate_1.gcode", "result.json"], "{out:?}");
            Some((
                normalized_report(&out),
                normalized_gcode(&out.join("plate_1.gcode")),
            ))
        }
    };
    let native = observe(runner.bin(), "native");
    let ares = observe(Path::new(env!("CARGO_BIN_EXE_ares")), "ares");
    if let Some((native_report, native_gcode)) = native {
        let (report, gcode) = ares.unwrap();
        assert_eq!(native_report["return_code"], 0, "{root:?}");
        assert_eq!(report, native_report, "whole normalized report at {root:?}");
        assert!(gcode == native_gcode, "whole normalized G-code at {root:?}");
    }
}
