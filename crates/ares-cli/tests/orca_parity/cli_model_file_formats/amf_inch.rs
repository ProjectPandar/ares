use std::io::{Cursor, Write};

use zip::{ZipWriter, write::SimpleFileOptions};

use crate::runner::OrcaRunner;

use super::support::{assert_cli_equal, cube_amf, invoke, new_root, presets};

#[test]
fn amf_inch_export_and_slices_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let plain = cube_amf("inch", "");
    let zipped = zip_amf(&plain);
    for (format, bytes) in [("plain", plain.as_bytes()), ("zip", zipped.as_slice())] {
        let export_name = format!("export-{format}");
        let root = new_root(&export_name);
        let invocation = invoke(
            &runner,
            &root,
            &[("unit_inch.amf", bytes)],
            &["--export-3mf", "out/p.3mf"],
            &["unit_inch.amf"],
        );
        assert!(
            invocation.native.status.success(),
            "{export_name}: {}",
            String::from_utf8_lossy(&invocation.native.stderr)
        );
        assert_cli_equal(&export_name, &invocation);
        for (printer_name, vendor, printer) in [
            ("mk4", "Prusa", "Prusa MK4 0.4 nozzle"),
            ("p1s", "BBL", "Bambu Lab P1S 0.4 nozzle"),
        ] {
            let name = format!("slice-{format}-{printer_name}");
            let root = new_root(&name);
            let presets = presets(&root, "presets", vendor, printer);
            let arguments = [
                "--load-settings",
                &presets.settings,
                "--load-filaments",
                &presets.filaments,
                "--slice",
                "0",
                "--outputdir",
                "out",
            ];
            let invocation = invoke(
                &runner,
                &root,
                &[("unit_inch.amf", bytes)],
                &arguments,
                &["unit_inch.amf"],
            );
            assert!(
                invocation.native.status.success(),
                "{name}: {}",
                String::from_utf8_lossy(&invocation.native.stderr)
            );
            assert_cli_equal(&name, &invocation);
        }
    }
}

#[test]
fn amf_inch_after_first_input_matches_native_file_list_order() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let millimeter = cube_amf("millimeter", "");
    let micron = cube_amf("micron", "");
    let inch = cube_amf("inch", "");
    let inch_zip = zip_amf(&inch);
    for (name, first, second) in [
        ("mm-inch", millimeter.as_bytes(), inch.as_bytes()),
        ("micron-inch-zip", micron.as_bytes(), inch_zip.as_slice()),
    ] {
        for (route, extra) in [
            ("slice0", &["--slice", "0", "--outputdir", "out"][..]),
            (
                "assemble",
                &["--assemble", "--slice", "0", "--outputdir", "out"][..],
            ),
            (
                "repetitions",
                &["--repetitions", "2", "--slice", "1", "--outputdir", "out"][..],
            ),
            (
                "scale",
                &["--scale", "2", "--slice", "0", "--outputdir", "out"][..],
            ),
            (
                "rotate-x",
                &["--rotate-x", "30", "--slice", "0", "--outputdir", "out"][..],
            ),
            (
                "orient",
                &["--orient", "1", "--slice", "0", "--outputdir", "out"][..],
            ),
            (
                "ensure-on-bed",
                &["--ensure-on-bed", "--slice", "0", "--outputdir", "out"][..],
            ),
        ] {
            let case = format!("{name}-{route}");
            let root = new_root(&case);
            let presets = presets(&root, "presets", "Prusa", "Prusa MK4 0.4 nozzle");
            let mut arguments = vec![
                "--load-settings",
                &presets.settings,
                "--load-filaments",
                &presets.filaments,
            ];
            arguments.extend_from_slice(extra);
            let invocation = invoke(
                &runner,
                &root,
                &[("first.amf", first), ("second.amf", second)],
                &arguments,
                &["first.amf", "second.amf"],
            );
            assert_eq!(invocation.native.status.code(), Some(252), "{case}");
            assert_cli_equal(&case, &invocation);
        }
    }
}

#[test]
fn amf_inch_export_stl_keeps_file_placement() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let inch = include_bytes!("../fixtures/inch.amf");
    let inch2 = include_bytes!("../fixtures/inch2.amf");
    let zipped = zip_amf(std::str::from_utf8(inch).unwrap());
    for (format, bytes) in [
        ("plain", inch.as_slice()),
        ("two", inch2.as_slice()),
        ("zip", zipped.as_slice()),
    ] {
        for (route, arguments) in [
            ("export-stl", &["--export-stl"][..]),
            ("export-stls", &["--export-stls", "out/stls"][..]),
        ] {
            let case = format!("stl-{format}-{route}");
            let root = new_root(&case);
            let mut argv = vec!["--outputdir", "out"];
            argv.extend_from_slice(arguments);
            let invocation = invoke(&runner, &root, &[("inch.amf", bytes)], &argv, &["inch.amf"]);
            assert!(
                invocation.native.status.success(),
                "{case}: {}",
                String::from_utf8_lossy(&invocation.native.stderr)
            );
            assert_cli_equal(&case, &invocation);
        }
    }
}

#[test]
fn amf_inch_two_objects_orient_slice_one_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let inch2 = include_bytes!("../fixtures/inch2.amf");
    let zipped = zip_amf(std::str::from_utf8(inch2).unwrap());
    for (format, bytes) in [("plain", inch2.as_slice()), ("zip", zipped.as_slice())] {
        let name = format!("orient-{format}");
        let root = new_root(&name);
        let presets = presets(&root, "presets", "Creality", "Creality Ender-3 0.4 nozzle");
        let arguments = [
            "--load-settings",
            &presets.settings,
            "--load-filaments",
            &presets.filaments,
            "--orient",
            "1",
            "--slice",
            "1",
            "--outputdir",
            "out",
        ];
        let invocation = invoke(
            &runner,
            &root,
            &[("inch2.amf", bytes)],
            &arguments,
            &["inch2.amf"],
        );
        assert_eq!(invocation.native.status.code(), Some(206), "{name}");
        assert_cli_equal(&name, &invocation);
    }
}

fn zip_amf(xml: &str) -> Vec<u8> {
    let mut cursor = Cursor::new(Vec::new());
    {
        let mut zip = ZipWriter::new(&mut cursor);
        zip.start_file("sub/MODEL.AMF", SimpleFileOptions::default())
            .unwrap();
        zip.write_all(xml.as_bytes()).unwrap();
        zip.finish().unwrap();
    }
    cursor.into_inner()
}
