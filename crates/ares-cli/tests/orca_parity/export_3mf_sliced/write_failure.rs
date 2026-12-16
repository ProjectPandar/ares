use std::{ffi::OsString, fs, path::Path};

use crate::{
    case_support::cli_no_check::{gcode, inventory, run},
    runner::{OrcaRunner, repo_root},
};

const K1: &str = "adaptive-cubic-bodies/k1-adaptive.3mf";
const WARNING: &str = "acceleration-jerk-variants/endpoint-contact.3mf";
const UPWARD: &str = "filament-group-sequential/by-object.3mf";
const STL: &str = "cli-explicit-machine-limits/cube10.stl";
const PLAIN: &str = "export-stl-plain-raw/plain.3mf";

enum Input {
    Saved(&'static str),
    Tracked(&'static str),
    WithPresets(&'static str),
}

enum Destination {
    Directory,
    MissingParent,
    NestedDirectory,
    BlockedTemporary,
}

macro_rules! case {
    ($name:ident, $input:expr, $destination:ident, $plate:literal $(, $flag:literal)*) => {
        #[test]
        fn $name() {
            verify(stringify!($name), $input, Destination::$destination, Some($plate), &[$($flag),*]);
        }
    };
}

case!(saved_directory, Input::Saved(K1), Directory, "1");
case!(saved_missing_parent, Input::Saved(K1), MissingParent, "1");
case!(nested_directory, Input::Saved(K1), NestedDirectory, "1");
case!(blocked_temporary, Input::Saved(K1), BlockedTemporary, "1");
case!(strict, Input::Saved(K1), Directory, "1", "--strict");
case!(warning, Input::Saved(WARNING), Directory, "1");
case!(upward_machines, Input::Saved(UPWARD), MissingParent, "1");
case!(all_plates, Input::Saved(K1), Directory, "0");
case!(
    loose_gcode,
    Input::Saved(K1),
    Directory,
    "1",
    "--outputdir",
    "out"
);
case!(tracked_directory, Input::Tracked(K1), Directory, "1");
case!(
    tracked_missing_parent,
    Input::Tracked(K1),
    MissingParent,
    "1"
);
case!(stl_directory, Input::WithPresets(STL), Directory, "1");
case!(
    stl_missing_parent,
    Input::WithPresets(STL),
    MissingParent,
    "1"
);
case!(
    plain_loose_gcode,
    Input::WithPresets(PLAIN),
    Directory,
    "0",
    "--orient",
    "0",
    "--outputdir",
    "out"
);

mod unsliced {
    use super::*;

    #[test]
    fn blocked_temporary() {
        verify(
            "unsliced_tmp",
            Input::Saved(K1),
            Destination::BlockedTemporary,
            None,
            &[],
        );
    }

    #[test]
    fn directory() {
        verify(
            "unsliced_dir",
            Input::Saved(K1),
            Destination::Directory,
            None,
            &[],
        );
    }

    #[test]
    fn missing_parent() {
        verify(
            "unsliced_missing",
            Input::Saved(K1),
            Destination::MissingParent,
            None,
            &[],
        );
    }

    #[test]
    fn nested_directory() {
        verify(
            "unsliced_nested",
            Input::Saved(K1),
            Destination::NestedDirectory,
            None,
            &[],
        );
    }

    #[test]
    fn strict() {
        verify(
            "unsliced_strict",
            Input::Saved(K1),
            Destination::BlockedTemporary,
            None,
            &["--strict"],
        );
    }

    #[test]
    fn output_directory() {
        verify(
            "unsliced_out",
            Input::Saved(K1),
            Destination::BlockedTemporary,
            None,
            &["--outputdir", "out"],
        );
    }
}

fn verify(name: &str, input: Input, destination: Destination, plate: Option<&str>, flags: &[&str]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join(format!("archive-write-{name}"));
    let fixtures = repo_root().join("tests/parity");
    let mut args = Vec::<OsString>::new();
    let source = match input {
        Input::Saved(path) => {
            let save = run(
                runner.bin(),
                &root,
                "resave",
                &[
                    "--export-3mf".into(),
                    "saved.3mf".into(),
                    fixtures.join(path).into(),
                ],
            );
            assert!(save.status.success(), "{root:?} {save:?}");
            root.join("resave/cwd/saved.3mf")
        }
        Input::Tracked(path) => fixtures.join(path),
        Input::WithPresets(path) => {
            let dir = fixtures.join("cli-explicit-machine-limits");
            let mut settings = dir.join("machine.json").into_os_string();
            settings.push(";");
            settings.push(dir.join("process.json"));
            args.extend([
                "--load-settings".into(),
                settings,
                "--load-filaments".into(),
                dir.join("filament.json").into(),
            ]);
            fixtures.join(path)
        }
    };
    let outputdir = flags.contains(&"--outputdir");
    let (archive, blocked) = match destination {
        Destination::Directory if outputdir => ("out.3mf", Some("out/out.3mf")),
        Destination::Directory => ("out.3mf", Some("out.3mf")),
        Destination::MissingParent => ("missing/out.3mf", None),
        Destination::NestedDirectory => ("folder/out.3mf", Some("folder/out.3mf")),
        Destination::BlockedTemporary if outputdir => ("out.3mf", Some("out/out.3mf.tmp")),
        Destination::BlockedTemporary => ("out.3mf", Some("out.3mf.tmp")),
    };
    args.extend(flags.iter().map(OsString::from));
    if let Some(plate) = plate {
        args.extend(["--slice", plate].map(OsString::from));
    }
    args.extend(["--export-3mf", archive].map(OsString::from));
    args.push(source.into());

    let invoke = |bin: &Path, engine: &str| {
        if let Some(path) = blocked {
            let dir = root.join("cwd").join(path);
            fs::create_dir_all(&dir).unwrap();
            fs::write(dir.join("marker"), b"unchanged").unwrap();
        }
        let output = run(bin, &root, engine, &args);
        if let Some(path) = blocked {
            let marker = root.join(engine).join("cwd").join(path).join("marker");
            assert_eq!(fs::read(marker).unwrap(), b"unchanged");
        }
        output
    };
    let native = invoke(runner.bin(), "native");
    let ares = invoke(Path::new(env!("CARGO_BIN_EXE_ares")), "ares");
    assert_eq!(native.status.code(), Some(243), "{root:?} {native:?}");
    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    assert_eq!(ares.stdout, native.stdout, "{root:?}");
    assert_eq!(ares.stderr, native.stderr, "{root:?}");

    let native = root.join("native/cwd");
    let ares = root.join("ares/cwd");
    assert_eq!(inventory(&ares), inventory(&native), "{root:?}");
    super::saved_routes::compare_report(&native, &ares, outputdir);
    if outputdir && plate.is_some() {
        assert_eq!(gcode(&ares), gcode(&native), "{root:?}");
    }
    // Match the writer's diagnostics after any earlier device or graphics messages.
    let log = fs::read_to_string(native.join("00000.log")).unwrap();
    let start = match destination {
        Destination::MissingParent | Destination::BlockedTemporary => "_save_model_to_file:",
        _ => "Failed to rename file:",
    };
    let writer = &log[log.find(start).unwrap()..];
    assert_eq!(
        fs::read_to_string(ares.join("00000.log")).unwrap(),
        writer,
        "{root:?}"
    );
}
