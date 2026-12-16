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

fn arguments(
    runner: &OrcaRunner,
    root: &Path,
    input: Input,
) -> (Vec<OsString>, std::path::PathBuf) {
    let fixtures = repo_root().join("tests/parity");
    let mut args = Vec::<OsString>::new();
    let source = match input {
        Input::Saved(path) => {
            let save = run(
                runner.bin(),
                root,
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
    (args, source)
}

fn compare_invocations(
    runner: &OrcaRunner,
    root: &Path,
    args: &[OsString],
    blocked: Option<&str>,
    status: i32,
) {
    let invoke = |bin: &Path, engine: &str| {
        if let Some(path) = blocked {
            let dir = root.join("cwd").join(path);
            fs::create_dir_all(&dir).unwrap();
            fs::write(dir.join("marker"), b"unchanged").unwrap();
        }
        let output = run(bin, root, engine, args);
        if let Some(path) = blocked {
            let marker = root.join(engine).join("cwd").join(path).join("marker");
            assert_eq!(fs::read(marker).unwrap(), b"unchanged");
        }
        output
    };
    let native = invoke(runner.bin(), "native");
    let ares = invoke(Path::new(env!("CARGO_BIN_EXE_ares")), "ares");
    assert_eq!(native.status.code(), Some(status), "{root:?} {native:?}");
    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    assert_eq!(ares.stdout, native.stdout, "{root:?}");
    assert_eq!(ares.stderr, native.stderr, "{root:?}");

    let native = root.join("native/cwd");
    let ares = root.join("ares/cwd");
    assert_eq!(inventory(&ares), inventory(&native), "{root:?}");
}

mod loose {
    use super::*;

    macro_rules! failure {
        ($name:ident, $input:expr, $destination:ident, $archive:literal) => {
            #[test]
            fn $name() {
                compare($input, Destination::$destination, $archive);
            }
        };
    }

    failure!(selected_directory, Input::Saved(K1), Directory, false);
    failure!(
        selected_temporary,
        Input::Saved(K1),
        BlockedTemporary,
        false
    );
    failure!(selected_missing, Input::Saved(K1), MissingParent, false);
    failure!(combined_directory, Input::Saved(K1), Directory, true);
    failure!(combined_temporary, Input::Saved(K1), BlockedTemporary, true);
    failure!(combined_missing, Input::Saved(K1), MissingParent, true);
    failure!(
        stl_temporary,
        Input::WithPresets(STL),
        BlockedTemporary,
        true
    );
    failure!(
        plain_temporary,
        Input::WithPresets(PLAIN),
        BlockedTemporary,
        true
    );

    #[test]
    fn custom_filename_in_directory() {
        compare_filename(
            K1,
            "part_{layer_height}_{plate_name}_{plate_number}_{model_name}_{num_filaments}_{num_extruders}_{filament_name}.gcode",
        );
    }

    #[test]
    fn printable_objects_and_default_extension() {
        compare_filename(
            "print-object-centering/nonprintable-first.3mf",
            r#"part_{num_objects}_{num_instances}_{scale[0]}_{if first_object_name=="cube10.stl" && version=="2.5.0"}named{else}other{endif}"#,
        );
    }

    fn compare_filename(input: &str, format: &str) {
        use crate::case_support::direct_stl_slice::normalized_gcode;
        let Some(runner) = OrcaRunner::from_env().unwrap() else {
            return;
        };
        let root = runner.work_dir();
        let save = run(
            runner.bin(),
            root,
            "resave",
            &[
                "--filename-format".into(),
                format.into(),
                "--export-3mf".into(),
                "saved.3mf".into(),
                repo_root().join("tests/parity").join(input).into(),
            ],
        );
        assert!(save.status.success(), "{root:?} {save:?}");
        let mut args = ["--slice", "1", "--outputdir", "out"]
            .map(OsString::from)
            .to_vec();
        args.push(root.join("resave/cwd/saved.3mf").into());
        compare_invocations(&runner, root, &args, Some("out/plate_1.gcode"), 0);
        let native = root.join("native/cwd");
        let ares = root.join("ares/cwd");
        super::super::saved_routes::compare_report(&native, &ares, true);
        let files = inventory(&native);
        let gcode = files
            .iter()
            .find(|p| p.starts_with("out/plate_1.gcode/part_") && p.ends_with(".gcode"))
            .unwrap();
        assert!(
            normalized_gcode(&native.join(gcode)) == normalized_gcode(&ares.join(gcode)),
            "G-code at {root:?}"
        );
    }

    fn compare(input: Input, destination: Destination, archive: bool) {
        let Some(runner) = OrcaRunner::from_env().unwrap() else {
            return;
        };
        let root = runner.work_dir();
        let selector = if matches!(input, Input::Saved(_)) {
            "1"
        } else {
            "0"
        };
        let plain = matches!(input, Input::WithPresets(PLAIN));
        let (mut args, source) = arguments(&runner, root, input);
        if plain {
            args.extend(["--orient", "0"].map(OsString::from));
        }
        let (out, blocked) = match destination {
            Destination::Directory => ("out", Some("out/plate_1.gcode")),
            Destination::BlockedTemporary => ("out", Some("out/plate_1.gcode.tmp")),
            Destination::MissingParent => ("missing/out", None),
            Destination::NestedDirectory => unreachable!(),
        };
        args.extend(["--slice", selector, "--outputdir", out].map(OsString::from));
        if archive {
            args.extend(["--export-3mf", "out.3mf"].map(OsString::from));
        }
        args.push(source.into());
        compare_invocations(&runner, root, &args, blocked, 156);
        let native = root.join("native/cwd");
        let ares = root.join("ares/cwd");
        assert_eq!(
            fs::read(native.join("00000.log")).unwrap(),
            fs::read(ares.join("00000.log")).unwrap(),
            "{root:?}"
        );
        assert!(!native.join("out/out.3mf").exists());
        assert!(!native.join("out/plate_1.gcode").is_file());
        if blocked.is_some() {
            super::super::saved_routes::compare_report(&native, &ares, true);
        } else {
            assert!(!native.join("missing").exists());
            assert!(!native.join("result.json").exists());
        }
    }
}

fn verify(name: &str, input: Input, destination: Destination, plate: Option<&str>, flags: &[&str]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join(format!("archive-write-{name}"));
    let (mut args, source) = arguments(&runner, &root, input);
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

    compare_invocations(&runner, &root, &args, blocked, 243);
    let native = root.join("native/cwd");
    let ares = root.join("ares/cwd");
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
