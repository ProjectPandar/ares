use std::io::{Cursor, Write};

use zip::{ZipWriter, write::SimpleFileOptions};

use crate::runner::OrcaRunner;

use super::support::{assert_cli_equal, invoke, new_root, presets};

const INCH: &[u8] = include_bytes!("../fixtures/inch.amf");
const MILLIMETER: &[u8] = include_bytes!("../fixtures/one.amf");

fn zip_amf(xml: &[u8]) -> Vec<u8> {
    let mut cursor = Cursor::new(Vec::new());
    {
        let mut zip = ZipWriter::new(&mut cursor);
        zip.start_file("sub/MODEL.AMF", SimpleFileOptions::default())
            .unwrap();
        zip.write_all(xml).unwrap();
        zip.finish().unwrap();
    }
    cursor.into_inner()
}

fn invoke_ender3(
    runner: &OrcaRunner,
    case: &str,
    bytes: &[u8],
    route: &[&str],
) -> super::support::Invocation {
    let root = new_root(case);
    let presets = presets(&root, "presets", "Creality", "Creality Ender-3 0.4 nozzle");
    let mut arguments = vec![
        "--load-settings",
        presets.settings.as_str(),
        "--load-filaments",
        presets.filaments.as_str(),
        "--outputdir",
        "out",
    ];
    arguments.extend_from_slice(route);
    invoke(
        runner,
        &root,
        &[("inch.amf", bytes)],
        &arguments,
        &["inch.amf"],
    )
}

#[test]
fn amf_inch_slice_zero_export_3mf_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let zipped = zip_amf(INCH);
    for (format, bytes) in [("plain", INCH), ("zip", zipped.as_slice())] {
        let name = format!("slice0x-{format}");
        let invocation = invoke_ender3(
            &runner,
            &name,
            bytes,
            &["--slice", "0", "--export-3mf", "o.3mf"],
        );
        assert_eq!(
            invocation.native.status.code(),
            Some(154),
            "{name}: {}",
            String::from_utf8_lossy(&invocation.native.stderr)
        );
        assert_cli_equal(&name, &invocation);
    }
}

#[test]
fn amf_inch_repetitions_slice_one_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let zipped = zip_amf(INCH);
    for (format, bytes) in [("plain", INCH), ("zip", zipped.as_slice())] {
        let name = format!("repetitions-{format}");
        let invocation = invoke_ender3(
            &runner,
            &name,
            bytes,
            &["--repetitions", "2", "--slice", "1"],
        );
        assert!(
            invocation.native.status.success(),
            "{name}: {}",
            String::from_utf8_lossy(&invocation.native.stderr)
        );
        assert_cli_equal(&name, &invocation);
    }
}

#[test]
fn amf_inch_then_millimeter_keeps_seeded_defaults() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for (route, arguments) in [
        ("settings", &["--export-settings", "s.json"][..]),
        ("export-3mf", &["--export-3mf", "o.3mf"][..]),
        ("slice", &["--slice", "1"][..]),
        (
            "arrange",
            &["--arrange", "1", "--slice", "0", "--export-3mf", "o.3mf"][..],
        ),
    ] {
        let root = new_root(route);
        let presets = presets(&root, "presets", "Creality", "Creality Ender-3 0.4 nozzle");
        let mut argv = vec![
            "--load-settings",
            presets.settings.as_str(),
            "--load-filaments",
            presets.filaments.as_str(),
            "--outputdir",
            "out",
        ];
        argv.extend_from_slice(arguments);
        let invocation = invoke(
            &runner,
            &root,
            &[("inch.amf", INCH), ("one.amf", MILLIMETER)],
            &argv,
            &["inch.amf", "one.amf"],
        );
        assert!(
            invocation.native.status.success(),
            "{route}: {}",
            String::from_utf8_lossy(&invocation.native.stderr)
        );
        assert_cli_equal(route, &invocation);
    }
}
