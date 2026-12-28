//! AdaptiveInfillField.cpp:330-338: tied-peak midpoint uses direct division
//! `middle /= double(tied.size())`, avoiding reciprocal ULP tie-break flips.

use std::{
    fs,
    io::{Cursor, Read, Write},
};

use super::{compare_slice, temp_root};
use crate::runner::{OrcaRunner, repo_root};

fn patch_model_settings(
    data: Vec<u8>,
    pattern: &str,
    density: &str,
    mode: &str,
    interior_density: Option<&str>,
) -> Vec<u8> {
    let xml = String::from_utf8(data).unwrap();
    let interior = interior_density.map_or_else(String::new, |value| {
        format!("\n    <metadata key=\"adaptive_infill_interior_density\" value=\"{value}\"/>")
    });
    let injected = format!(
        "<metadata key=\"extruder\" value=\"1\"/>\n    \
         <metadata key=\"sparse_infill_pattern\" value=\"{pattern}\"/>\n    \
         <metadata key=\"sparse_infill_density\" value=\"{density}\"/>\n    \
         <metadata key=\"adaptive_infill_mode\" value=\"{mode}\"/>{interior}"
    );
    xml.replacen("<metadata key=\"extruder\" value=\"1\"/>", &injected, 1)
        .into_bytes()
}

fn patch_project(
    base: &[u8],
    pattern: &str,
    density: &str,
    mode: &str,
    interior_density: Option<&str>,
) -> Vec<u8> {
    let mut reader = zip::ZipArchive::new(Cursor::new(base)).unwrap();
    let mut out = Cursor::new(Vec::new());
    {
        let mut writer = zip::ZipWriter::new(&mut out);
        for index in 0..reader.len() {
            let mut file = reader.by_index(index).unwrap();
            let name = file.name().to_owned();
            let mut data = Vec::new();
            file.read_to_end(&mut data).unwrap();
            if name == "Metadata/model_settings.config" {
                data = patch_model_settings(data, pattern, density, mode, interior_density);
            }
            let options = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated);
            writer.start_file(name, options).unwrap();
            writer.write_all(&data).unwrap();
        }
        writer.finish().unwrap();
    }
    out.into_inner()
}

fn check_case(
    label: &str,
    pattern: &str,
    density: &str,
    mode: &str,
    interior_density: Option<&str>,
) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root(&format!("adaptive-infill-lobe-tie-{label}-"));
    let base =
        fs::read(repo_root().join("tests/parity/adaptive-cubic-bodies/x1c-stock.3mf")).unwrap();
    let project = patch_project(&base, pattern, density, mode, interior_density);
    let input = root.join("input.3mf");
    fs::write(&input, project).unwrap();
    let argv = [
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        input.into_os_string(),
    ];
    compare_slice(&runner, &root, &argv);
}

#[test]
fn adaptive_infill_lobe_tie_lobes_tpmsd_matches_native() {
    check_case("lobes-tpmsd", "tpmsd", "40%", "lobes", None);
}

#[test]
fn adaptive_infill_lobe_tie_distance_warp_gyroid_matches_native() {
    check_case(
        "distance-warp-gyroid",
        "gyroid",
        "30%",
        "distance_warp",
        Some("10%"),
    );
}

#[test]
fn adaptive_infill_lobe_tie_smooth_blend_control_matches_native() {
    check_case("smooth-blend-control", "tpmsd", "40%", "smooth_blend", None);
}
