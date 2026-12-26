//! `Polyline3::clip_end` (`Polyline.cpp:692-735`) arc endpoint projection
//! preserved across `GCode::belt_cut_at_band_edges` (`GCode.cpp:9226-9265`).

use serde_json::{Value, json};
use std::f64::consts::TAU;

#[test]
fn inclined_belt_arachne_arc_fitting_preserves_clipped_wipe_retraction() {
    let project = hollow_tube_belt_project(&[
        ("gcode_flavor", json!("klipper")),
        ("belt_slice_rotation_angle", json!("45")),
        ("wall_generator", json!("arachne")),
        ("enable_arc_fitting", json!("1")),
        ("slow_down_layers", json!("2")),
        ("seam_gap", json!("15%")),
        ("wipe", json!(["1"])),
        ("wipe_distance", json!(["2"])),
        ("retract_before_wipe", json!(["0%"])),
    ]);
    super::compare_project_with_native("belt-arachne-arc-clip-wipe", project, |gcode| {
        assert!(gcode.contains("; WIPE_START\n") || gcode.contains(";WIPE_START\n"));
        assert!(!gcode.contains("\nG2 ") && !gcode.contains("\nG3 "));
    });
}

#[test]
fn inclined_belt_arachne_arc_fitting_disabled_matches_control() {
    let project = hollow_tube_belt_project(&[
        ("gcode_flavor", json!("klipper")),
        ("belt_slice_rotation_angle", json!("45")),
        ("wall_generator", json!("arachne")),
        ("enable_arc_fitting", json!("0")),
        ("slow_down_layers", json!("2")),
        ("seam_gap", json!("15%")),
        ("wipe", json!(["1"])),
        ("wipe_distance", json!(["2"])),
        ("retract_before_wipe", json!(["0%"])),
    ]);
    super::compare_project_with_native("belt-arachne-arc-clip-wipe-off", project, |gcode| {
        assert!(gcode.contains("; WIPE_START\n") || gcode.contains(";WIPE_START\n"));
    });
}

fn hollow_tube_belt_project(edits: &[(&str, Value)]) -> Vec<u8> {
    let (vertices, triangles) = hollow_tube_mesh(12.0, 7.0, 15.0, 48);
    super::project_with(true, false, edits, false, |name, bytes| {
        if name != "3D/Objects/cube10.stl_1.model" {
            return bytes;
        }
        let model = String::from_utf8(bytes).unwrap();
        let (before_v, rest) = model.split_once("<vertices>").unwrap();
        let (_, after_v) = rest.split_once("</vertices>").unwrap();
        let (between, rest) = after_v.split_once("<triangles>").unwrap();
        let (_, after_t) = rest.split_once("</triangles>").unwrap();
        format!(
            "{before_v}<vertices>\n{vertices}</vertices>{between}<triangles>\n{triangles}</triangles>{after_t}"
        )
        .into_bytes()
    })
}

fn hollow_tube_mesh(outer_r: f64, inner_r: f64, height: f64, segments: usize) -> (String, String) {
    let mut vertices = String::new();
    let mut triangles = String::new();
    for &z in &[0.0, height] {
        for &r in &[outer_r, inner_r] {
            for i in 0..segments {
                let angle = TAU * (i as f64) / (segments as f64);
                let x = r * angle.cos();
                let y = r * angle.sin();
                vertices.push_str(&format!(
                    "     <vertex x=\"{x:.6}\" y=\"{y:.6}\" z=\"{z:.6}\"/>\n"
                ));
            }
        }
    }
    let b_out = 0;
    let b_in = segments;
    let t_out = 2 * segments;
    let t_in = 3 * segments;
    let mut push_tri = |a: usize, b: usize, c: usize| {
        triangles.push_str(&format!(
            "     <triangle v1=\"{a}\" v2=\"{b}\" v3=\"{c}\"/>\n"
        ));
    };
    for i in 0..segments {
        let j = (i + 1) % segments;
        push_tri(b_out + i, b_out + j, t_out + j);
        push_tri(b_out + i, t_out + j, t_out + i);
        push_tri(b_in + i, t_in + j, b_in + j);
        push_tri(b_in + i, t_in + i, t_in + j);
        push_tri(b_out + i, b_in + j, b_out + j);
        push_tri(b_out + i, b_in + i, b_in + j);
        push_tri(t_out + i, t_out + j, t_in + j);
        push_tri(t_out + i, t_in + j, t_in + i);
    }
    (vertices, triangles)
}
