use super::{
    OrcaRunner, anchoring_zaa::sparse_infill_options::extrusion_xy, application,
    native_api_cli::NativeCase, profile_entry::plater_archive::rewrite_archive,
};
use ares_core::{ConfigOverrides, GenerationMetadata, SlicerContext, SlicingNotificationType};
use regex::{Captures, Regex};
use serde_json::{Value, json};
use std::{fmt::Write, fs, path::Path};

const CANTILEVER: &[u8] =
    include_bytes!("../../../../../tests/parity/organic-support-first-layer/k1-no-raft.3mf");

#[test]
fn organic_support_on_a_level_plate_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("Plate tilt requires a Native oracle");
        return;
    };
    let level = native(&runner, "0");
    assert!(!extrusion_xy(&level.native, "Support").is_empty());
    level.compare(metadata());
}

#[test]
fn plate_y_tilt_moves_organic_support_paths() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("Plate tilt requires a Native oracle");
        return;
    };
    let level = native(&runner, "0");
    let tilted = native(&runner, "25");
    let level_support = extrusion_xy(&level.native, "Support");
    let tilted_support = extrusion_xy(&tilted.native, "Support");
    assert!(!level_support.is_empty() && !tilted_support.is_empty());
    assert!(
        level_support != tilted_support,
        "plate Y tilt must move Native organic support extrusions"
    );
    tilted.compare(metadata());
}

#[test]
fn rotated_organic_cantilever_reports_its_klipper_exclusion_center() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("Plate tilt requires a Native oracle");
        return;
    };
    let level = rotated_cantilever(&runner, "0");
    assert!(level.native.lines().any(|line| {
        line.starts_with("EXCLUDE_OBJECT_DEFINE ") && line.contains(" CENTER=101.75,123 ")
    }));
    level.compare(metadata());
}

#[test]
fn plate_x_tilt_moves_organic_support_paths() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("Plate tilt requires a Native oracle");
        return;
    };
    let level = rotated_cantilever(&runner, "0");
    let tilted = rotated_cantilever(&runner, "25");
    let level_support = extrusion_xy(&level.native, "Support");
    let tilted_support = extrusion_xy(&tilted.native, "Support");
    assert!(!level_support.is_empty() && !tilted_support.is_empty());
    assert_ne!(level_support, tilted_support);
    tilted.compare(metadata());
}

#[tokio::test]
async fn plate_y_tilt_changes_the_cantilever_warning_with_support_disabled() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("Plate tilt requires a Native oracle");
        return;
    };
    for (angle, warns) in [("0", true), ("25", false)] {
        let input = stepped_ledge(angle);
        let native = NativeCase::slice(&runner, &input, &format!("ledge-plate-y-tilt-{angle}-"));
        let reference = report(&native.root.join("native/result.json"));
        let warnings = reference["warnings"].as_array().unwrap();
        let plate_warning = reference["sliced_plates"][0]["warning_message"]
            .as_str()
            .unwrap();
        assert_eq!(warnings.len(), usize::from(warns), "Native at {angle}°");
        if warns {
            assert!(plate_warning.contains("a floating cantilever"));
            assert_eq!(warnings[0]["text"], plate_warning);
        } else {
            assert!(plate_warning.is_empty());
        }

        let ares_dir = native.root.join("ares");
        fs::create_dir(&ares_dir).unwrap();
        let cli = application::cli_command()
            .args(["slice", "-o"])
            .arg(ares_dir.join("plate_1.gcode"))
            .arg(native.root.join("input.3mf"))
            .output()
            .unwrap();
        fs::write(ares_dir.join("stderr"), &cli.stderr).unwrap();
        assert!(cli.status.success(), "CLI at {:?}", native.root);
        let actual = report(&ares_dir.join("result.json"));

        let api = application::slice_project_plate_processed_validated(
            &input,
            metadata(),
            Some(1),
            &ConfigOverrides::default(),
            SlicerContext::new(0),
        )
        .await
        .unwrap();
        let api_warnings = api
            .warnings
            .iter()
            .filter(|warning| warning.message_type == SlicingNotificationType::NeedSupportOn)
            .map(|warning| warning.message.as_str())
            .collect::<Vec<_>>();
        fs::write(
            ares_dir.join("api-warnings.json"),
            serde_json::to_vec(&api_warnings).unwrap(),
        )
        .unwrap();
        let native_messages = warnings
            .iter()
            .map(|warning| warning["text"].as_str().unwrap())
            .collect::<Vec<_>>();
        assert_eq!(actual["warnings"], reference["warnings"], "CLI at {angle}°");
        assert_eq!(actual["sliced_plates"][0]["warning_message"], plate_warning);
        assert_eq!(api_warnings, native_messages, "API at {angle}°");
    }
}

fn report(path: &Path) -> Value {
    let report: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    assert_eq!(report["return_code"], 0, "{path:?}");
    report
}

fn stepped_ledge(angle: &str) -> Vec<u8> {
    rewrite_archive(CANTILEVER, |member, text| {
        if member == "Metadata/project_settings.config" {
            let mut settings: Value = serde_json::from_str(text).unwrap();
            settings["build_plate_tilt_y"] = json!(angle);
            settings["enable_support"] = json!("0");
            settings["enforce_support_layers"] = json!("0");
            Some(settings.to_string())
        } else if member.starts_with("3D/Objects/") && member.ends_with(".model") {
            let mut model = text.to_owned();
            let start = text.find("<vertices>").unwrap();
            let end = text.find("</triangles>").unwrap() + "</triangles>".len();
            model.replace_range(start..end, &ledge_mesh());
            Some(model)
        } else {
            None
        }
    })
}

fn ledge_mesh() -> String {
    let profile = [
        (7.0, -3.8),
        (15.0, -3.8),
        (15.0, 0.0),
        (21.6, 0.0),
        (21.6, 3.4),
        (7.0, 3.4),
    ];
    let count = profile.len();
    let mut xml = String::from("<vertices>");
    for y in [5, 12] {
        for (x, z) in profile {
            write!(xml, r#"<vertex x="{x}" y="{y}" z="{z}"/>"#).unwrap();
        }
    }
    xml.push_str("</vertices><triangles>");
    let mut triangle = |a, b, c| {
        write!(xml, r#"<triangle v1="{a}" v2="{b}" v3="{c}"/>"#).unwrap();
    };
    for [a, b, c] in [[0, 1, 2], [0, 2, 5], [2, 3, 4], [2, 4, 5]] {
        triangle(a, b, c);
        triangle(a + count, c + count, b + count);
    }
    for a in 0..count {
        let b = (a + 1) % count;
        triangle(a, a + count, b + count);
        triangle(a, b + count, b);
    }
    xml.push_str("</triangles>");
    xml
}

fn native(runner: &OrcaRunner, y_tilt: &str) -> NativeCase {
    let input = rewrite_archive(CANTILEVER, |member, text| {
        (member == "Metadata/project_settings.config").then(|| {
            let mut settings: Value = serde_json::from_str(text).unwrap();
            settings["build_plate_tilt_y"] = json!(y_tilt);
            settings.to_string()
        })
    });
    NativeCase::slice(runner, &input, &format!("organic-plate-y-tilt-{y_tilt}-"))
}

fn rotated_cantilever(runner: &OrcaRunner, angle: &str) -> NativeCase {
    let vertex = Regex::new(r#"<vertex x="([^"]+)" y="([^"]+)""#).unwrap();
    let input = rewrite_archive(CANTILEVER, |member, text| {
        if member == "Metadata/project_settings.config" {
            let mut settings: Value = serde_json::from_str(text).unwrap();
            settings["build_plate_tilt_x"] = json!(angle);
            Some(settings.to_string())
        } else if member.starts_with("3D/Objects/") && member.ends_with(".model") {
            // Rotate around Z and round the rotated mesh to six significant digits.
            let rotated = vertex.replace_all(text, |point: &Captures<'_>| {
                let x = -point[2].parse::<f64>().unwrap();
                let y = point[1].parse::<f64>().unwrap();
                let decimals = if y >= 10.0 { 4 } else { 5 };
                format!(r#"<vertex x="{x}" y="{y:.decimals$}""#)
            });
            Some(rotated.into_owned())
        } else {
            None
        }
    });
    NativeCase::slice(runner, &input, &format!("organic-plate-x-tilt-{angle}-"))
}

fn metadata() -> GenerationMetadata {
    GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0)
}
