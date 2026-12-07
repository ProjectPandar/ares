use std::{
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
};

use serde_json::Value;

use super::{OrcaRunner, artifacts, presets::SNAPMAKER, run};
use crate::{case_support::export_3mf::archive_members, golden};

#[path = "all_routes/archive.rs"]
mod archive;

#[derive(Clone, Copy)]
enum Route {
    StlSlice,
    SavedSlice,
    StlExport,
    StlSlicedExport,
    SavedExport,
    SavedSlicedExport,
}

macro_rules! cases {
    ($module:ident, $route:ident, $forced_case:ident) => {
        mod $module {
            use super::{Route, compare};

            #[test]
            fn omission_uses_route_placement() {
                compare(Route::$route, stringify!($module), None);
            }

            #[test]
            fn zero_disables_arrangement() {
                compare(Route::$route, stringify!($module), Some("0"));
            }

            #[test]
            fn $forced_case() {
                compare(Route::$route, stringify!($module), Some("1"));
            }

            #[test]
            fn positive_value_uses_automatic_placement() {
                compare(Route::$route, stringify!($module), Some("2"));
            }

            #[test]
            fn negative_value_uses_automatic_placement() {
                compare(Route::$route, stringify!($module), Some("-1"));
            }

            #[test]
            fn decimal_prefix_uses_automatic_placement() {
                compare(Route::$route, stringify!($module), Some("2.75"));
            }
        }
    };
}

cases!(single_stl_slice, StlSlice, one_forces_arrangement);
cases!(
    saved_project_slice,
    SavedSlice,
    native_one_moves_saved_placement
);
cases!(single_stl_export, StlExport, one_forces_arrangement);
cases!(
    single_stl_sliced_export,
    StlSlicedExport,
    one_forces_arrangement
);
cases!(
    saved_project_export,
    SavedExport,
    native_one_moves_saved_placement
);
cases!(
    saved_project_sliced_export,
    SavedSlicedExport,
    native_one_moves_saved_placement
);

impl Route {
    fn saved(self) -> bool {
        matches!(
            self,
            Self::SavedSlice | Self::SavedExport | Self::SavedSlicedExport
        )
    }

    fn sliced(self) -> bool {
        !matches!(self, Self::StlExport | Self::SavedExport)
    }

    fn export(self) -> bool {
        !matches!(self, Self::StlSlice | Self::SavedSlice)
    }

    fn argv(self, input: &Path, settings: Vec<OsString>, mode: Option<&str>) -> Vec<OsString> {
        let mut argv: Vec<_> = mode
            .into_iter()
            .flat_map(|value| ["--arrange", value])
            .map(OsString::from)
            .chain(settings)
            .collect();
        if self.sliced() {
            argv.extend(["--slice", "1"].map(OsString::from));
        }
        let destination = if self.export() {
            ["--export-3mf", "archive.3mf"]
        } else {
            ["--outputdir", "out"]
        };
        argv.extend(destination.map(OsString::from));
        argv.push(input.into());
        argv
    }

    fn expected_pose(self, mode: Option<&str>) -> &'static str {
        let arranged = match mode {
            Some("0") => false,
            Some("1") => true,
            _ => !self.saved(),
        };
        match (self, arranged) {
            (Self::StlSlice | Self::SavedSlice, true) => "135.5,136",
            (Self::StlSlice | Self::SavedSlice, false) => "66,66",
            (Self::StlExport | Self::StlSlicedExport, true) => "34 34 0",
            (Self::StlExport | Self::StlSlicedExport, false) => "0 0 0",
            (Self::SavedExport, true) => "100 100 1",
            (Self::SavedSlicedExport, true) => "135.5 136 1",
            (Self::SavedExport | Self::SavedSlicedExport, false) => "66 66 1",
        }
    }
}

fn compare(route: Route, tag: &str, mode: Option<&str>) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("top-level arrangement mode Native unavailable");
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("cli-arrange-{tag}-{}-", mode.unwrap_or("omitted")))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let (input, settings) = stage(route, &root, runner.bin());
    let argv = route.argv(&input, settings, mode);
    fs::write(root.join("argv.json"), serde_json::to_vec(&argv).unwrap()).unwrap();

    let native = invoke(route, runner.bin(), &root, "native", &argv);
    assert_eq!(
        native.pose(),
        route.expected_pose(mode),
        "Native at {root:?}"
    );
    let native_gcode = route.sliced().then(|| native.gcode());
    // Saved-project forcing is a Native pose control, not part of automatic mode parity.
    if route.saved() && mode == Some("1") {
        return;
    }
    let bin = Path::new(env!("CARGO_BIN_EXE_ares"));
    let ares = invoke(route, bin, &root, "ares", &argv);
    assert_eq!(ares.pose(), native.pose(), "Ares at {root:?}");

    if let Some(expected) = native_gcode {
        golden::compare_ordered_bytes_generator_only(expected, ares.gcode())
            .unwrap_or_else(|difference| panic!("{root:?}: {difference}"));
    } else if matches!(route, Route::StlExport) {
        assert!(
            native.members() == ares.members(),
            "archive differs at {root:?}"
        );
    } else if mode.is_some() {
        let baseline = invoke(
            route,
            bin,
            &root,
            "ares-omitted",
            &route.argv(&input, vec![], None),
        );
        assert!(
            baseline.members() == ares.members(),
            "archive differs from omission at {root:?}"
        );
    }
}

fn stage(route: Route, root: &Path, native: &Path) -> (PathBuf, Vec<OsString>) {
    let prism = root.join("notched.stl");
    fs::write(
        &prism,
        include_bytes!("../../../../../tests/parity/direct-stl-allow-rotations/notched-90.stl"),
    )
    .unwrap();
    if route.saved() {
        let settings = if matches!(route, Route::SavedExport) {
            vec![]
        } else {
            SNAPMAKER.stock_args().to_vec()
        };
        let source = invoke(
            Route::StlExport,
            native,
            root,
            "native-source",
            &Route::StlExport.argv(&prism, settings, None),
        );
        let saved = root.join("saved.3mf");
        archive::restore_input_pose(source.members(), &saved);
        return (saved, vec![]);
    }
    let settings = match route {
        Route::StlSlice => SNAPMAKER.stock_args().to_vec(),
        Route::StlSlicedExport => {
            let machine = root.join("machine.json");
            fs::write(
                &machine,
                br#"{"name":"Synthetic machine","type":"machine","from":"system","instantiation":"true","before_layer_change_gcode":"G92 E0"}"#,
            )
            .unwrap();
            vec!["--load-settings".into(), machine.into()]
        }
        _ => vec![],
    };
    (prism, settings)
}

enum Artifact {
    Gcode(Vec<u8>),
    Archive(Vec<archive::Member>),
}

impl Artifact {
    fn gcode(&self) -> &[u8] {
        match self {
            Self::Gcode(gcode) => gcode,
            Self::Archive(members) => archive::checked_gcode(members),
        }
    }

    fn members(&self) -> &[archive::Member] {
        let Self::Archive(members) = self else {
            panic!("expected an exported project archive");
        };
        members
    }

    fn pose(&self) -> &str {
        match self {
            Self::Gcode(gcode) => std::str::from_utf8(gcode)
                .unwrap()
                .lines()
                .find(|line| line.starts_with("EXCLUDE_OBJECT_DEFINE NAME=notched.stl_"))
                .and_then(|line| line.split_once(" CENTER="))
                .and_then(|(_, bounds)| bounds.split_ascii_whitespace().next())
                .expect("notched prism center in G-code"),
            Self::Archive(members) => archive::translation(members),
        }
    }
}

fn invoke(route: Route, bin: &Path, root: &Path, engine: &str, argv: &[OsString]) -> Artifact {
    let output = run(bin, root, engine, argv);
    let cwd = root.join(engine).join("cwd");
    let dir = if route.export() { cwd } else { cwd.join("out") };
    assert_eq!(
        output.status.code(),
        Some(0),
        "{engine} at {dir:?}: {}",
        String::from_utf8_lossy(&output.stderr),
    );
    let report: Value =
        serde_json::from_slice(&fs::read(dir.join("result.json")).unwrap()).unwrap();
    assert_eq!(report["return_code"], 0, "{engine} result at {dir:?}");
    assert_eq!(
        report["plate_index"],
        i32::from(route.sliced()),
        "{engine} plate at {dir:?}"
    );
    if route.export() {
        Artifact::Archive(archive_members(&dir.join("archive.3mf")))
    } else {
        Artifact::Gcode(fs::read(dir.join("plate_1.gcode")).unwrap())
    }
}
