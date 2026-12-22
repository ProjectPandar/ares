use super::direct_format_helpers::{compare_error, runner};

const UNKNOWN: &str =
    "Unknown file format: input file must have .stl, .obj, or .amf(.xml) extension.";
const LOAD_FAILED: &str = "Loading of a model file failed.";
const SVG: &str = "import SVG failed: could not parse imported SVG data.";
const INCOMPATIBLE: &str = "The file format is incompatible and cannot be parsed.";

const STEP: &[u8] = include_bytes!("../../../../../tests/parity/export-stl-direct/cube.step");
const STP: &[u8] = include_bytes!("../../../../../tests/parity/export-stl-direct/cube.stp");
const AMF_XML: &[u8] = include_bytes!("../../../../../tests/parity/export-stl-direct/cube.amf.xml");
const OLTP: &[u8] = include_bytes!("../../../../../tests/parity/export-stl-direct/cube.oltp");
const SVG_BYTES: &[u8] = include_bytes!("../../../../../tests/parity/export-stl-direct/dummy.svg");
const GLB: &[u8] = include_bytes!("../../../../../tests/parity/export-stl-direct/dummy.glb");
const GLTF: &[u8] = include_bytes!("../../../../../tests/parity/export-stl-direct/dummy.gltf");
const FBX: &[u8] = include_bytes!("../../../../../tests/parity/export-stl-direct/dummy.fbx");
const USD: &[u8] = include_bytes!("../../../../../tests/parity/export-stl-direct/dummy.usd");
const USDA: &[u8] = include_bytes!("../../../../../tests/parity/export-stl-direct/dummy.usda");
const USDC: &[u8] = include_bytes!("../../../../../tests/parity/export-stl-direct/dummy.usdc");
const USDZ: &[u8] = include_bytes!("../../../../../tests/parity/export-stl-direct/dummy.usdz");
const ABC: &[u8] = include_bytes!("../../../../../tests/parity/export-stl-direct/dummy.abc");
const PLY: &[u8] = include_bytes!("../../../../../tests/parity/export-stl-direct/dummy.ply");

#[test]
fn cli_export_stl_unloadable_formats_match_native_errors() {
    let Some(runner) = runner() else {
        return;
    };
    let cases: [(&str, &[u8], &str); 14] = [
        ("cube.step", STEP, UNKNOWN),
        ("cube.stp", STP, UNKNOWN),
        ("cube.amf.xml", AMF_XML, UNKNOWN),
        ("cube.oltp", OLTP, LOAD_FAILED),
        ("dummy.svg", SVG_BYTES, SVG),
        ("dummy.glb", GLB, INCOMPATIBLE),
        ("dummy.gltf", GLTF, INCOMPATIBLE),
        ("dummy.fbx", FBX, INCOMPATIBLE),
        ("dummy.usd", USD, UNKNOWN),
        ("dummy.usda", USDA, UNKNOWN),
        ("dummy.usdc", USDC, UNKNOWN),
        ("dummy.usdz", USDZ, UNKNOWN),
        ("dummy.abc", ABC, UNKNOWN),
        ("dummy.ply", PLY, UNKNOWN),
    ];
    for (index, (filename, bytes, message)) in cases.iter().enumerate() {
        compare_error(
            &runner,
            &format!("format-error-direct-{index}"),
            filename,
            bytes,
            false,
            message,
        );
    }
}

#[test]
fn slice_route_unloadable_formats_match_native_errors() {
    let Some(runner) = runner() else {
        return;
    };
    let cases: [(&str, &[u8], &str); 6] = [
        ("cube.step", STEP, UNKNOWN),
        ("cube.stp", STP, UNKNOWN),
        ("cube.amf.xml", AMF_XML, UNKNOWN),
        ("cube.oltp", OLTP, LOAD_FAILED),
        ("dummy.svg", SVG_BYTES, SVG),
        ("dummy.glb", GLB, INCOMPATIBLE),
    ];
    for (index, (filename, bytes, message)) in cases.iter().enumerate() {
        compare_error(
            &runner,
            &format!("format-error-slice-{index}"),
            filename,
            bytes,
            true,
            message,
        );
    }
}

#[test]
#[cfg(unix)]
fn cli_export_stl_drc_remains_deferred_typed_refusal() {
    use std::fs;
    use std::process::Command;

    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("dummy.drc"),
        include_bytes!("../../../../../tests/parity/export-stl-direct/dummy.drc"),
    )
    .unwrap();
    for slice in [false, true] {
        let mut command = Command::new(env!("CARGO_BIN_EXE_ares"));
        if slice {
            command.arg("slice");
        }
        let output = command
            .current_dir(dir.path())
            .args([
                "--outputdir",
                "out",
                "--export-stl",
                "--arrange",
                "0",
                "--orient",
                "0",
                "dummy.drc",
            ])
            .output()
            .unwrap();
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(254), "slice={slice}: {stderr}");
        assert!(stderr.contains("deferred"), "slice={slice}: {stderr}");
        assert!(!dir.path().join("out").exists(), "slice={slice}");
    }
}
