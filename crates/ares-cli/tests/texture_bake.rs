//! TextureBake slice 1 (`TextureBakeIndex.cpp`, `TextureBakeMesh.cpp`,
//! `TextureBakeDisplace.cpp`, v2.5.5 `3c88cf76`) against the original functions
//! built by `tools/chain-probe/texture-bake.nix`. Every output byte must match.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use ares_core::texture_bake::{
    DecimateRequest, DisplaceBounds, DisplaceSettings, FlipSettings, IndexedTriangleSet,
    PipelineMode, PipelineRequest, PipelineSettings, RegularizeOptions, RelocateSettings,
    RepairOptions, SubdivideRequest, TriSoup, WELD_GRID_DECIMATION, WELD_GRID_EXPORT,
    WELD_GRID_GEOMETRY, apply_displacement, clamp_below_bottom, count_area_slivers,
    count_edge_defects, decimate, flip_edges_to_height, regularize_mesh, relocate_to_contours,
    resolve_t_junctions, run_pipeline, snap_bottom_to_flat, subdivide, to_indexed_triangle_set,
    to_soup, weld_vertices,
};

const PROBE: &str = "ARES_TEXTURE_BAKE_BIN";

fn probe() -> Option<PathBuf> {
    std::env::var_os(PROBE).map(PathBuf::from)
}

fn bits(value: f32) -> String {
    format!("{:08x}", value.to_bits())
}

fn push_u32(out: &mut Vec<u8>, value: u32) {
    out.extend_from_slice(&value.to_le_bytes());
}

fn push_i32(out: &mut Vec<u8>, value: i32) {
    out.extend_from_slice(&value.to_le_bytes());
}

fn push_f32(out: &mut Vec<u8>, value: f32) {
    out.extend_from_slice(&value.to_le_bytes());
}

fn positions_bytes(positions: &[[f32; 3]]) -> Vec<u8> {
    let mut out = Vec::new();
    push_u32(&mut out, positions.len() as u32);
    for p in positions {
        for v in p {
            push_f32(&mut out, *v);
        }
    }
    out
}

fn indexed_bytes(mesh: &IndexedTriangleSet, excluded: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    push_u32(&mut out, mesh.vertices.len() as u32);
    for v in &mesh.vertices {
        for value in v {
            push_f32(&mut out, *value);
        }
    }
    push_u32(&mut out, mesh.indices.len() as u32);
    for t in &mesh.indices {
        for value in t {
            push_u32(&mut out, *value);
        }
    }
    out.extend_from_slice(excluded);
    out
}

fn soup_bytes(soup: &TriSoup) -> Vec<u8> {
    let mut out = Vec::new();
    push_u32(&mut out, soup.pos.len() as u32);
    for v in &soup.pos {
        for value in v {
            push_f32(&mut out, *value);
        }
    }
    for v in &soup.nrm {
        for value in v {
            push_f32(&mut out, *value);
        }
    }
    push_u32(&mut out, soup.exclude_weight.len() as u32);
    for value in &soup.exclude_weight {
        push_f32(&mut out, *value);
    }
    out
}

fn soup_with_colors(soup: &TriSoup, colors: Option<&[i32]>) -> Vec<u8> {
    let mut out = soup_bytes(soup);
    if let Some(colors) = colors {
        push_u32(&mut out, colors.len() as u32);
        for value in colors {
            push_i32(&mut out, *value);
        }
    }
    out
}

fn run_probe(probe: &Path, args: &[String], input: &[u8]) -> Vec<u8> {
    let dir = tempfile::Builder::new()
        .prefix("texture-bake-")
        .tempdir()
        .unwrap();
    let in_path = dir.path().join("in.raw");
    let out_path = dir.path().join("out.raw");
    fs::write(&in_path, input).unwrap();
    let output = Command::new(probe)
        .arg(args[0].as_str())
        .arg(&in_path)
        .arg(&out_path)
        .args(&args[1..])
        .output()
        .unwrap();
    assert!(output.status.success(), "probe {args:?} failed: {output:?}");
    fs::read(out_path).unwrap()
}

fn fixture() -> (IndexedTriangleSet, Vec<[f32; 3]>) {
    let vertices = vec![
        [0.0, 0.0, 0.0],
        [10.0, 0.0, 0.0],
        [0.0, 10.0, 0.0],
        [0.0, 0.0, 10.0],
        [10.0, 0.0, 0.0],
        [0.0, 0.0, 10.0],
        [5.0, 5.0, 5.0],
        [5.0, 5.0, 5.00001],
        [0.0, 10.0, 0.0],
        [10.0, 0.0, 0.0],
    ];
    let indices = vec![[0, 1, 2], [0, 1, 3], [1, 2, 3], [0, 4, 3], [5, 6, 7]];
    let positions = vertices.clone();
    (IndexedTriangleSet { vertices, indices }, positions)
}

#[test]
fn weld_vertices_matches_probe() {
    let Some(probe) = probe() else {
        return;
    };
    let (mesh, positions) = fixture();
    let mut more = positions;
    more.push([10.0, 0.0, 0.0]);
    more.push([5.0, 5.0, 5.0]);
    more.push([-0.0, 0.0, 0.0]);
    let input = positions_bytes(&more);
    for quant in [WELD_GRID_EXPORT, WELD_GRID_GEOMETRY, WELD_GRID_DECIMATION] {
        let expected = run_probe(
            &probe,
            &["weld".into(), format!("{:016x}", quant.to_bits())],
            &input,
        );
        let actual = weld_vertices(&more, quant);
        let mut bytes = Vec::new();
        push_u32(&mut bytes, actual.unique_count as u32);
        for id in &actual.vertex_id {
            push_i32(&mut bytes, *id);
        }
        assert_eq!(bytes, expected, "weld quant {quant}");
    }
    let _ = mesh;
}

#[test]
fn mesh_conversion_matches_probe() {
    let Some(probe) = probe() else {
        return;
    };
    let (mesh, _) = fixture();
    for excluded in [Vec::new(), vec![0, 1, 0, 1, 1]] {
        let input = indexed_bytes(&mesh, &excluded);
        let expected = run_probe(
            &probe,
            &["soup".into(), u8::from(!excluded.is_empty()).to_string()],
            &input,
        );
        let soup = to_soup(&mesh, &excluded);
        assert_eq!(
            soup_bytes(&soup),
            expected,
            "to_soup excluded={}",
            excluded.len()
        );
        let colors = vec![3, -1, 7, 0, 42];
        let input = soup_with_colors(&soup, Some(&colors));
        let expected = run_probe(&probe, &["indexed".into()], &input);
        let mut actual_colors = colors.clone();
        let indexed = to_indexed_triangle_set(&soup, Some(&mut actual_colors));
        let mut bytes = Vec::new();
        push_u32(&mut bytes, indexed.vertices.len() as u32);
        for v in &indexed.vertices {
            for value in v {
                push_f32(&mut bytes, *value);
            }
        }
        push_u32(&mut bytes, indexed.indices.len() as u32);
        for t in &indexed.indices {
            for value in t {
                push_i32(&mut bytes, *value as i32);
            }
        }
        push_u32(&mut bytes, actual_colors.len() as u32);
        for value in &actual_colors {
            push_i32(&mut bytes, *value);
        }
        assert_eq!(bytes, expected, "to_indexed_triangle_set");
    }
    let input = soup_bytes(&to_soup(&mesh, &[]));
    let expected = run_probe(&probe, &["indexed".into()], &input);
    let indexed = to_indexed_triangle_set(&to_soup(&mesh, &[]), None);
    let mut bytes = Vec::new();
    push_u32(&mut bytes, indexed.vertices.len() as u32);
    for v in &indexed.vertices {
        for value in v {
            push_f32(&mut bytes, *value);
        }
    }
    push_u32(&mut bytes, indexed.indices.len() as u32);
    for t in &indexed.indices {
        for value in t {
            push_i32(&mut bytes, *value as i32);
        }
    }
    push_u32(&mut bytes, 0);
    assert_eq!(bytes, expected, "to_indexed_triangle_set no colours");
}

fn probe_sample(position: [f32; 3], smooth: [f32; 3], blend: [f32; 3]) -> f32 {
    let a = position[0].to_bits();
    let b = smooth[1].to_bits();
    let c = blend[2].to_bits();
    let h = a ^ (b << 1) ^ (c >> 1);
    (h & 0x3f) as f32 / 63.0f32
}

#[test]
fn displacement_matches_probe() {
    let Some(probe) = probe() else {
        return;
    };
    let (mesh, _) = fixture();
    let soup = to_soup(&mesh, &[0, 1, 0, 1, 1]);
    let input = soup_bytes(&soup);
    let cases = [
        (DisplaceSettings::default(), DisplaceBounds::default(), 0),
        (
            DisplaceSettings {
                amplitude: 0.4,
                symmetric: true,
                bottom_angle_limit: 30.0,
                top_angle_limit: 30.0,
                no_downward_z: true,
                boundary_falloff: 0.0,
                blend_normal_smoothing: 0,
            },
            DisplaceBounds {
                min: [0.0, 0.0, 0.0],
                max: [10.0, 10.0, 10.0],
            },
            0,
        ),
        (
            DisplaceSettings {
                amplitude: 1.25,
                symmetric: true,
                bottom_angle_limit: 45.0,
                top_angle_limit: 20.0,
                no_downward_z: true,
                boundary_falloff: 4.0,
                blend_normal_smoothing: 3,
            },
            DisplaceBounds {
                min: [0.0, 0.0, -1.0],
                max: [10.0, 10.0, 10.0],
            },
            0,
        ),
        (
            DisplaceSettings {
                amplitude: 0.4,
                symmetric: false,
                bottom_angle_limit: 0.0,
                top_angle_limit: 0.0,
                no_downward_z: false,
                boundary_falloff: 0.0,
                blend_normal_smoothing: 2,
            },
            DisplaceBounds::default(),
            1,
        ),
    ];
    for (settings, bounds, sample_mode) in cases {
        let args = vec![
            "displace".into(),
            bits(settings.amplitude),
            u8::from(settings.symmetric).to_string(),
            bits(settings.bottom_angle_limit),
            bits(settings.top_angle_limit),
            u8::from(settings.no_downward_z).to_string(),
            bits(settings.boundary_falloff),
            settings.blend_normal_smoothing.to_string(),
            bits(bounds.min[2]),
            sample_mode.to_string(),
            "0".into(),
        ];
        let expected = run_probe(&probe, &args, &input);
        let actual = apply_displacement(
            &soup,
            |p, sn, bn| {
                if sample_mode == 1 {
                    0.5
                } else {
                    probe_sample(p, sn, bn)
                }
            },
            &settings,
            &bounds,
        );
        assert_eq!(soup_bytes(&actual), expected, "displace {settings:?}");
    }
}

/// The browser Save Project route (`export_project_3mf` → `project/export/scene.rs`)
/// keeps the texture-displacement paint attributes, volume metadata, JSON and PNG.
#[test]
fn project_scene_export_keeps_texture_displacement() {
    let input = fs::read(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/parity/saved-texture-displacement/tex-ref.3mf"),
    )
    .unwrap();
    let project = ares_core::load_project(&input).unwrap();
    let output = ares_core::export_project_3mf(&project).unwrap();
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(output)).unwrap();
    let names: Vec<String> = archive.file_names().map(str::to_owned).collect();
    let json = names
        .iter()
        .find(|name| name.starts_with("Metadata/texture_displacement/") && name.ends_with(".json"))
        .expect("texture displacement JSON");
    let png = names
        .iter()
        .find(|name| name.starts_with("Metadata/texture_displacement/") && name.ends_with(".png"))
        .expect("texture displacement PNG");
    let id = json
        .strip_prefix("Metadata/texture_displacement/")
        .and_then(|name| name.strip_suffix(".json"))
        .unwrap();
    assert_eq!(png, &format!("Metadata/texture_displacement/{id}_0.png"));
    let mut json_text = String::new();
    std::io::Read::read_to_string(&mut archive.by_name(json).unwrap(), &mut json_text).unwrap();
    assert!(json_text.contains(&format!("\"path_in_3mf\":\"{png}\"")));
    let mut png_bytes = Vec::new();
    std::io::Read::read_to_end(&mut archive.by_name(png).unwrap(), &mut png_bytes).unwrap();
    let mut original = zip::ZipArchive::new(std::io::Cursor::new(input)).unwrap();
    let original_png = original
        .file_names()
        .find(|name| name.starts_with("Metadata/texture_displacement/") && name.ends_with(".png"))
        .unwrap()
        .to_owned();
    let mut expected_png = Vec::new();
    std::io::Read::read_to_end(
        &mut original.by_name(&original_png).unwrap(),
        &mut expected_png,
    )
    .unwrap();
    assert_eq!(png_bytes, expected_png);
    let mut settings = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("Metadata/model_settings.config").unwrap(),
        &mut settings,
    )
    .unwrap();
    assert!(settings.contains(&format!("key=\"texture_displacement\" value=\"{json}\"")));
    let mut painted = false;
    for name in &names {
        if name.starts_with("3D/Objects/") && name.ends_with(".model") {
            let mut text = String::new();
            std::io::Read::read_to_string(&mut archive.by_name(name).unwrap(), &mut text).unwrap();
            painted |= text.contains("paint_texture_0=\"4\"");
        }
    }
    assert!(painted, "paint_texture_0 survives the scene export");
}

fn bits64(value: f64) -> String {
    format!("{:016x}", value.to_bits())
}

#[test]
fn subdivide_matches_probe() {
    let Some(probe) = probe() else {
        return;
    };
    let (mesh, _) = fixture();
    let base = to_soup(&mesh, &[]);
    let excluded_soup = to_soup(&mesh, &[0, 1, 0, 1, 1]);
    let excluded_faces = vec![0u8, 1, 0, 1, 1];
    let cases = [
        (6.0, false, false, 16_000_000, 0, 0),
        (6.0, true, false, 16_000_000, 0, 0),
        (4.5, false, true, 16_000_000, 0, 0),
        (4.5, false, false, 6, 0, 0),
        (4.5, false, false, 4, 0, 0),
        (4.5, false, false, 16_000_000, 1, 1),
        (4.5, false, false, 16_000_000, 2, 3),
        (4.5, false, true, 16_000_000, 1, 2),
        (4.5, true, true, 16_000_000, 2, 0),
        (2.0, false, false, 16_000_000, 1, 1),
        (6.0, false, true, 16_000_000, 1, 1),
    ];
    for (max_edge, fast, use_excluded, safety_cap, within_mode, progress_mode) in cases {
        let soup = if use_excluded { &excluded_soup } else { &base };
        let mut input = soup_bytes(soup);
        if use_excluded {
            input.extend_from_slice(&excluded_faces);
        }
        let args = vec![
            "subdivide".into(),
            bits64(max_edge),
            u8::from(fast).to_string(),
            u8::from(use_excluded).to_string(),
            safety_cap.to_string(),
            within_mode.to_string(),
            progress_mode.to_string(),
        ];
        let expected = run_probe(&probe, &args, &input);
        let mut progress_calls = 0;
        let mut progress = |_fraction: f64, _triangles: usize, _longest: f64| -> bool {
            progress_calls += 1;
            match progress_mode {
                0 => true,
                1 => true,
                2 => false,
                _ => progress_calls < 2,
            }
        };
        let within = |p: &[f64; 3], r: f64| -> bool {
            match within_mode {
                1 => p[0] < 4.0 + r * 0.1,
                2 => p[2] > 2.0 - r * 0.05,
                _ => true,
            }
        };
        let result = subdivide(
            soup,
            SubdivideRequest {
                max_edge_length: max_edge,
                face_excluded: if use_excluded {
                    excluded_faces.as_slice()
                } else {
                    &[]
                },
                fast,
                safety_cap,
                on_progress: Some(&mut progress),
                within: if within_mode != 0 {
                    Some(&within)
                } else {
                    None
                },
            },
        );
        let mut bytes = soup_bytes(&result.geometry);
        push_u32(&mut bytes, result.face_parent_id.len() as u32);
        for id in &result.face_parent_id {
            push_i32(&mut bytes, *id);
        }
        push_u32(&mut bytes, u32::from(result.safety_cap_hit));
        assert_eq!(
            bytes, expected,
            "subdivide {max_edge} fast={fast} excluded={use_excluded} cap={safety_cap} within={within_mode} progress={progress_mode}"
        );
    }
}

#[test]
fn regularize_matches_probe() {
    let Some(probe) = probe() else {
        return;
    };
    let (mesh, _) = fixture();
    let soup = to_soup(&mesh, &[]);
    let weighted = to_soup(&mesh, &[0, 1, 0, 1, 1]);
    let parents = vec![0, 1, 2, 3, 4];
    let cases: Vec<(f64, RegularizeOptions, bool, bool)> = vec![
        (8.0, RegularizeOptions::default(), false, false),
        (8.0, RegularizeOptions::default(), true, false),
        (8.0, RegularizeOptions::default(), true, true),
        (
            20.0,
            RegularizeOptions {
                maxrounds: 3,
                preserve_excluded: true,
                ..RegularizeOptions::default()
            },
            true,
            false,
        ),
        (
            5.0,
            RegularizeOptions {
                aspect_threshold: 2.0,
                slack: 2.0,
                aggressive_slack: 5.0,
                extreme_sliver_aspect: 4.0,
                maxrounds: 2,
                preserve_excluded: true,
                ..RegularizeOptions::default()
            },
            true,
            true,
        ),
        (
            3.0,
            RegularizeOptions {
                slack: 1.0,
                aggressive_slack: 2.0,
                maxrounds: 1,
                preserve_excluded: true,
                ..RegularizeOptions::default()
            },
            true,
            true,
        ),
    ];
    for (max_edge, options, with_parent, weighted_soup) in cases {
        let input_soup = if weighted_soup { &weighted } else { &soup };
        let parent: &[i32] = if with_parent { &parents } else { &[] };
        let mut input = soup_bytes(input_soup);
        push_u32(&mut input, parent.len() as u32);
        for id in parent {
            push_i32(&mut input, *id);
        }
        let args = vec![
            "regularize".into(),
            bits64(max_edge),
            bits64(options.aspect_threshold),
            bits64(options.slack),
            bits64(options.aggressive_slack),
            bits64(options.extreme_sliver_aspect),
            bits64(options.max_normal_delta_cos),
            bits64(options.aggressive_normal_delta_cos),
            bits64(options.sharp_edge_cos),
            options.maxrounds.to_string(),
            u8::from(options.preserve_excluded).to_string(),
        ];
        let expected = run_probe(&probe, &args, &input);
        let result = regularize_mesh(input_soup, parent, max_edge, &options);
        let mut bytes = soup_bytes(&result.geometry);
        push_u32(&mut bytes, result.face_parent_id.len() as u32);
        for id in &result.face_parent_id {
            push_i32(&mut bytes, *id);
        }
        push_u32(&mut bytes, result.collapse_count as u32);
        let stats = &result.reject_stats;
        for value in [
            stats.frozen,
            stats.wing_count,
            stats.link_condition,
            stats.edge_cap,
            stats.normal_change,
            stats.degenerate,
            stats.folded_apex,
        ] {
            push_u32(&mut bytes, value as u32);
        }
        assert_eq!(bytes, expected, "regularize {max_edge} {options:?}");
    }
}

fn push_u64(out: &mut Vec<u8>, value: u64) {
    out.extend_from_slice(&value.to_le_bytes());
}

fn grid_soup(n: usize) -> TriSoup {
    let mut vertices = Vec::new();
    for j in 0..=n {
        for i in 0..=n {
            let x = i as f32 * 10.0 / n as f32;
            let y = j as f32 * 10.0 / n as f32;
            let z = ((i * 3 + j * 5) % 4) as f32 * 0.25;
            vertices.push([x, y, z]);
        }
    }
    let mut indices = Vec::new();
    for j in 0..n {
        for i in 0..n {
            let a = (j * (n + 1) + i) as u32;
            let b = a + 1;
            let c = a + (n + 1) as u32;
            let d = c + 1;
            indices.push([a, b, c]);
            indices.push([b, d, c]);
        }
    }
    to_soup(&IndexedTriangleSet { vertices, indices }, &[])
}

#[test]
fn relocate_matches_probe() {
    let Some(probe) = probe() else {
        return;
    };
    let soup = grid_soup(3);
    let nt = soup.pos.len() / 3;
    let locked = (0..nt).map(|t| u8::from(t % 5 == 0)).collect::<Vec<_>>();
    let cases = [
        (RelocateSettings::default(), false, 0),
        (RelocateSettings::default(), true, 0),
        (
            RelocateSettings {
                iterations: 5,
                max_move_fraction: 0.5,
                min_gradient_fraction: 0.01,
                contour_level: 0.35,
                gradient_step_fraction: 0.1,
            },
            true,
            0,
        ),
        (RelocateSettings::default(), false, 1),
        (
            RelocateSettings {
                iterations: 1,
                ..RelocateSettings::default()
            },
            true,
            1,
        ),
    ];
    for (settings, use_locked, sample_mode) in cases {
        let mut input = soup_bytes(&soup);
        if use_locked {
            input.extend_from_slice(&locked);
        }
        let args = vec![
            "relocate".into(),
            settings.iterations.to_string(),
            bits64(settings.max_move_fraction),
            bits64(settings.min_gradient_fraction),
            bits64(settings.contour_level),
            bits64(settings.gradient_step_fraction),
            u8::from(use_locked).to_string(),
            sample_mode.to_string(),
        ];
        let expected = run_probe(&probe, &args, &input);
        let result = relocate_to_contours(
            &soup,
            |p, sn, bn| {
                if sample_mode == 1 {
                    0.5
                } else {
                    probe_sample(p, sn, bn)
                }
            },
            &settings,
            if use_locked { &locked } else { &[] },
        );
        let mut bytes = soup_bytes(&result.geometry);
        push_u32(&mut bytes, result.moved as u32);
        push_u32(&mut bytes, result.rejected as u32);
        assert_eq!(bytes, expected, "relocate {settings:?}");
    }
}

#[test]
fn flip_matches_probe() {
    let Some(probe) = probe() else {
        return;
    };
    let soup = grid_soup(3);
    let nt = soup.pos.len() / 3;
    let parent = vec![0i32; nt];
    let locked = (0..nt).map(|t| u8::from(t % 4 == 0)).collect::<Vec<_>>();
    let cases = [
        (FlipSettings::default(), false, false, 0),
        (FlipSettings::default(), true, false, 0),
        (FlipSettings::default(), true, true, 0),
        (
            FlipSettings {
                passes: 5,
                min_gain_fraction: 0.005,
                min_planar_cos: 0.9,
            },
            true,
            true,
            0,
        ),
        (
            FlipSettings {
                passes: 1,
                ..FlipSettings::default()
            },
            false,
            false,
            1,
        ),
    ];
    for (settings, use_parent, use_locked, sample_mode) in cases {
        let mut input = soup_bytes(&soup);
        push_u32(&mut input, if use_parent { parent.len() as u32 } else { 0 });
        if use_parent {
            for id in &parent {
                push_i32(&mut input, *id);
            }
        }
        if use_locked {
            input.extend_from_slice(&locked);
        }
        let args = vec![
            "flip".into(),
            settings.passes.to_string(),
            bits64(settings.min_gain_fraction),
            bits64(settings.min_planar_cos),
            u8::from(use_locked).to_string(),
            sample_mode.to_string(),
        ];
        let expected = run_probe(&probe, &args, &input);
        let result = flip_edges_to_height(
            &soup,
            if use_parent { &parent } else { &[] },
            |p, sn, bn| {
                if sample_mode == 1 {
                    0.5
                } else {
                    probe_sample(p, sn, bn)
                }
            },
            &settings,
            if use_locked { &locked } else { &[] },
        );
        let mut bytes = soup_bytes(&result.geometry);
        push_u32(&mut bytes, result.face_parent_id.len() as u32);
        for id in &result.face_parent_id {
            push_i32(&mut bytes, *id);
        }
        push_u32(&mut bytes, result.flipped as u32);
        assert_eq!(bytes, expected, "flip {settings:?}");
    }
}

fn repair_input(soup: &TriSoup, colors: &[i32], color_present: bool) -> Vec<u8> {
    let mut input = soup_bytes(soup);
    if color_present {
        push_u32(&mut input, colors.len() as u32);
        for &c in colors {
            push_i32(&mut input, c);
        }
    }
    input
}

fn append_repair_colors(bytes: &mut Vec<u8>, colors: &[i32], color_present: bool) {
    push_u32(
        bytes,
        if color_present {
            colors.len() as u32
        } else {
            0
        },
    );
    if color_present {
        for &c in colors {
            push_i32(bytes, c);
        }
    }
}

fn painted_value(mode: u32, centroid: [f32; 3]) -> bool {
    mode != 1 || centroid[0] < 5.0
}

fn within_value(mode: u32, p: &[f64; 3], r: f64) -> bool {
    if mode == 1 {
        p[0] < 4.0 + r * 0.1
    } else {
        p[2] > 2.0 - r * 0.05
    }
}

fn color_value(mode: u32, centroid: [f32; 3]) -> i32 {
    match mode {
        1 => i32::from(centroid[0] > 5.0) * 2 - 1,
        2 => 2,
        _ => 0,
    }
}

#[test]
fn repair_matches_probe() {
    let Some(probe) = probe() else {
        return;
    };
    let grid = grid_soup(3);
    let t_junction = TriSoup {
        pos: vec![
            [0.0, 0.0, 0.0],
            [10.0, 0.0, 0.0],
            [0.0, 10.0, 0.0],
            [5.0, 0.0, 0.0],
            [10.0, 0.0, 0.0],
            [5.0, 5.0, 0.0],
            [5.0, 5.0, 0.0],
            [6.0, 5.0, 0.0],
            [5.0, 6.0, 0.0],
        ],
        nrm: vec![[0.0, 0.0, 0.0]; 9],
        exclude_weight: Vec::new(),
    };
    let soups = [&grid, &t_junction];
    for soup in soups {
        for quant in [WELD_GRID_EXPORT, WELD_GRID_GEOMETRY] {
            let input = soup_bytes(soup);
            let expected = run_probe(&probe, &["defects".into(), bits64(quant)], &input);
            let actual = count_edge_defects(soup, quant);
            let mut bytes = Vec::new();
            push_u32(&mut bytes, actual.open as u32);
            push_u32(&mut bytes, actual.non_manifold as u32);
            push_u32(&mut bytes, actual.triangles as u32);
            assert_eq!(bytes, expected, "defects");
            let expected = run_probe(&probe, &["slivers".into()], &input);
            let mut bytes = Vec::new();
            push_u32(&mut bytes, count_area_slivers(soup) as u32);
            assert_eq!(bytes, expected, "slivers");
        }
        for color_present in [false, true] {
            let colors: Vec<i32> = (0..soup.pos.len() / 3)
                .map(|t| if t % 2 == 0 { 3 } else { 7 })
                .collect();
            let input = repair_input(soup, &colors, color_present);
            for max_iters in [0, 1, 4] {
                let options = RepairOptions {
                    max_iters,
                    ..RepairOptions::default()
                };
                let args = vec![
                    "repair".into(),
                    bits64(options.weld_quant),
                    bits64(options.on_seg_tol),
                    options.max_iters.to_string(),
                    u8::from(color_present).to_string(),
                ];
                let expected = run_probe(&probe, &args, &input);
                let mut actual_colors = colors.clone();
                let color_arg = color_present.then_some(&mut actual_colors);
                let result = resolve_t_junctions(soup, &options, color_arg);
                let mut bytes = soup_bytes(&result);
                append_repair_colors(&mut bytes, &actual_colors, color_present);
                assert_eq!(
                    bytes, expected,
                    "repair color={color_present} iters={max_iters}"
                );
            }
        }
    }
}

#[test]
fn decimate_matches_probe() {
    let Some(probe) = probe() else {
        return;
    };
    let soup = grid_soup(3);
    let nt = soup.pos.len() / 3;
    let locked = (0..nt).map(|t| u8::from(t % 7 == 0)).collect::<Vec<_>>();
    let colors: Vec<i32> = (0..nt).map(|t| (t % 3) as i32).collect();
    let cases = [
        (4usize, false, 0.005, false, false, 0),
        (4, true, 0.005, false, false, 0),
        (4, true, 0.005, true, false, 0),
        (4, true, 0.5, true, true, 0),
        (0, true, 0.005, true, true, 0),
        (4, true, 0.005, false, false, 1),
        (4, true, 0.005, false, false, 2),
        (4, true, 0.005, false, false, 3),
    ];
    for (target, harvest_flat, harvest_tol, use_locked, use_color, progress_mode) in cases {
        let mut input = soup_bytes(&soup);
        if use_locked {
            input.extend_from_slice(&locked);
        }
        if use_color {
            push_u32(&mut input, colors.len() as u32);
            for c in &colors {
                push_i32(&mut input, *c);
            }
        }
        let args = vec![
            "decimate".into(),
            target.to_string(),
            u8::from(harvest_flat).to_string(),
            bits64(harvest_tol),
            u8::from(use_locked).to_string(),
            u8::from(use_color).to_string(),
            progress_mode.to_string(),
        ];
        let expected = run_probe(&probe, &args, &input);
        let mut calls = 0;
        let mut progress = |_fraction: f64| -> bool {
            calls += 1;
            match progress_mode {
                0 | 1 => true,
                2 => false,
                _ => calls < 2,
            }
        };
        let result = decimate(
            &soup,
            DecimateRequest {
                target_triangles: target,
                harvest_flat,
                harvest_tol,
                locked_faces: if use_locked { locked.as_slice() } else { &[] },
                on_progress: if progress_mode != 0 {
                    Some(&mut progress)
                } else {
                    None
                },
                face_color: if use_color { colors.as_slice() } else { &[] },
            },
        );
        let mut bytes = soup_bytes(&result.geometry);
        push_u32(&mut bytes, result.face_color.len() as u32);
        for c in &result.face_color {
            push_i32(&mut bytes, *c);
        }
        push_u32(&mut bytes, u32::from(result.locked_over_budget));
        push_u32(&mut bytes, u32::from(result.target_cost_detail));
        assert_eq!(
            bytes, expected,
            "decimate target={target} harvest={harvest_flat} locked={use_locked} color={use_color} progress={progress_mode}"
        );
    }
}

#[test]
fn pipeline_matches_probe() {
    let Some(probe) = probe() else {
        return;
    };
    let soup = grid_soup(3);
    let nt = soup.pos.len() / 3;
    let excluded = (0..nt).map(|t| u8::from(t % 5 == 0)).collect::<Vec<_>>();
    struct Case {
        mode: PipelineMode,
        refine: f64,
        regularize: bool,
        relocate: bool,
        flip: bool,
        amplitude: f32,
        use_excluded: bool,
        max_triangles: usize,
        harvest_flat: bool,
        harvest_tol: f64,
        preserve: bool,
        clamp: bool,
        bottom_snap: f64,
        painted_mode: u32,
        within_mode: u32,
        color_mode: u32,
        sample_mode: u32,
        progress_mode: u32,
        safety_cap: i32,
    }
    let cases = [
        Case {
            mode: PipelineMode::Bake,
            refine: 5.0,
            regularize: true,
            relocate: false,
            flip: true,
            amplitude: 0.2,
            use_excluded: false,
            max_triangles: 750_000,
            harvest_flat: true,
            harvest_tol: 0.005,
            preserve: true,
            clamp: false,
            bottom_snap: 0.1,
            painted_mode: 0,
            within_mode: 0,
            color_mode: 0,
            sample_mode: 0,
            progress_mode: 0,
            safety_cap: 16_000_000,
        },
        Case {
            mode: PipelineMode::Bake,
            refine: 5.0,
            regularize: true,
            relocate: true,
            flip: true,
            amplitude: 0.3,
            use_excluded: true,
            max_triangles: 750_000,
            harvest_flat: true,
            harvest_tol: 0.005,
            preserve: true,
            clamp: true,
            bottom_snap: 0.2,
            painted_mode: 1,
            within_mode: 1,
            color_mode: 1,
            sample_mode: 0,
            progress_mode: 1,
            safety_cap: 16_000_000,
        },
        Case {
            mode: PipelineMode::Export,
            refine: 5.0,
            regularize: true,
            relocate: false,
            flip: true,
            amplitude: 0.2,
            use_excluded: false,
            max_triangles: 4,
            harvest_flat: true,
            harvest_tol: 0.005,
            preserve: true,
            clamp: false,
            bottom_snap: 0.1,
            painted_mode: 0,
            within_mode: 0,
            color_mode: 1,
            sample_mode: 0,
            progress_mode: 1,
            safety_cap: 16_000_000,
        },
        Case {
            mode: PipelineMode::Export,
            refine: 5.0,
            regularize: false,
            relocate: false,
            flip: false,
            amplitude: 0.0,
            use_excluded: true,
            max_triangles: 750_000,
            harvest_flat: true,
            harvest_tol: 0.005,
            preserve: true,
            clamp: false,
            bottom_snap: 0.0,
            painted_mode: 0,
            within_mode: 0,
            color_mode: 0,
            sample_mode: 1,
            progress_mode: 1,
            safety_cap: 16_000_000,
        },
        Case {
            mode: PipelineMode::Bake,
            refine: 5.0,
            regularize: true,
            relocate: false,
            flip: true,
            amplitude: 0.2,
            use_excluded: false,
            max_triangles: 750_000,
            harvest_flat: true,
            harvest_tol: 0.005,
            preserve: true,
            clamp: false,
            bottom_snap: 0.1,
            painted_mode: 0,
            within_mode: 0,
            color_mode: 0,
            sample_mode: 0,
            progress_mode: 2,
            safety_cap: 16_000_000,
        },
        Case {
            mode: PipelineMode::Bake,
            refine: 5.0,
            regularize: true,
            relocate: false,
            flip: true,
            amplitude: 0.2,
            use_excluded: false,
            max_triangles: 750_000,
            harvest_flat: true,
            harvest_tol: 0.005,
            preserve: true,
            clamp: false,
            bottom_snap: 0.1,
            painted_mode: 0,
            within_mode: 0,
            color_mode: 0,
            sample_mode: 0,
            progress_mode: 4,
            safety_cap: 16_000_000,
        },
        Case {
            mode: PipelineMode::Export,
            refine: 5.0,
            regularize: true,
            relocate: false,
            flip: true,
            amplitude: 0.2,
            use_excluded: false,
            max_triangles: 4,
            harvest_flat: true,
            harvest_tol: 0.005,
            preserve: true,
            clamp: false,
            bottom_snap: 0.1,
            painted_mode: 0,
            within_mode: 0,
            color_mode: 0,
            sample_mode: 0,
            progress_mode: 5,
            safety_cap: 16_000_000,
        },
        Case {
            mode: PipelineMode::Bake,
            refine: 5.0,
            regularize: false,
            relocate: false,
            flip: false,
            amplitude: 0.0,
            use_excluded: true,
            max_triangles: 750_000,
            harvest_flat: true,
            harvest_tol: 0.005,
            preserve: false,
            clamp: false,
            bottom_snap: 0.0,
            painted_mode: 2,
            within_mode: 2,
            color_mode: 2,
            sample_mode: 2,
            progress_mode: 1,
            safety_cap: 2,
        },
    ];
    for case in cases {
        let mut input = soup_bytes(&soup);
        if case.use_excluded {
            input.extend_from_slice(&excluded);
        }
        let settings = PipelineSettings {
            refine_length: case.refine,
            regularize: case.regularize,
            relocate: case.relocate,
            flip_edges: case.flip,
            displace: DisplaceSettings {
                amplitude: case.amplitude,
                ..DisplaceSettings::default()
            },
            max_triangles: case.max_triangles,
            harvest_flat: case.harvest_flat,
            harvest_tol: case.harvest_tol,
            preserve_untextured: case.preserve,
            clamp_below_plate: case.clamp,
            bottom_snap_tol: case.bottom_snap,
            safety_cap: case.safety_cap,
            painted: (case.painted_mode != 0).then(|| {
                let mode = case.painted_mode;
                Box::new(move |centroid: [f32; 3]| painted_value(mode, centroid))
                    as Box<dyn Fn([f32; 3]) -> bool>
            }),
            paint_within: (case.within_mode != 0).then(|| {
                let mode = case.within_mode;
                Box::new(move |p: &[f64; 3], r: f64| within_value(mode, p, r))
                    as Box<dyn Fn(&[f64; 3], f64) -> bool>
            }),
            ..PipelineSettings::default()
        };
        let bounds = DisplaceBounds {
            min: [0.0, 0.0, -1.0],
            max: [0.0, 0.0, 10.0],
        };
        let mut params = Vec::new();
        push_u32(&mut params, u32::from(case.mode == PipelineMode::Export));
        push_u64(&mut params, case.refine.to_bits());
        push_u32(&mut params, u32::from(case.regularize));
        push_u64(&mut params, 1.1f64.to_bits());
        push_u32(&mut params, u32::from(case.relocate));
        push_u32(&mut params, u32::from(case.flip));
        push_u32(&mut params, case.amplitude.to_bits());
        push_u32(&mut params, 0);
        push_u32(&mut params, settings.displace.bottom_angle_limit.to_bits());
        push_u32(&mut params, settings.displace.top_angle_limit.to_bits());
        push_u32(&mut params, u32::from(settings.displace.no_downward_z));
        push_u32(&mut params, settings.displace.boundary_falloff.to_bits());
        push_i32(&mut params, settings.displace.blend_normal_smoothing);
        push_u32(&mut params, bounds.min[2].to_bits());
        push_u32(&mut params, bounds.max[2].to_bits());
        push_u64(&mut params, case.max_triangles as u64);
        push_u32(&mut params, u32::from(case.harvest_flat));
        push_u64(&mut params, case.harvest_tol.to_bits());
        push_u32(&mut params, u32::from(case.preserve));
        push_u32(&mut params, u32::from(case.clamp));
        push_u64(&mut params, case.bottom_snap.to_bits());
        push_i32(&mut params, case.safety_cap);
        push_u32(&mut params, case.painted_mode);
        push_u32(&mut params, case.within_mode);
        push_u32(&mut params, case.color_mode);
        push_u32(&mut params, case.sample_mode);
        push_u32(&mut params, case.progress_mode);
        input.extend_from_slice(&params);
        let args = vec!["pipeline".into(), u8::from(case.use_excluded).to_string()];
        let expected = run_probe(&probe, &args, &input);
        let sample = |p: [f32; 3], sn: [f32; 3], bn: [f32; 3]| -> f32 {
            match case.sample_mode {
                1 => 0.5,
                2 => p[2] / 10.0,
                _ => probe_sample(p, sn, bn),
            }
        };
        let color_sample = |centroid: [f32; 3], _normal: [f32; 3]| -> i32 {
            color_value(case.color_mode, centroid)
        };
        let mut calls = 0;
        let mut progress = |stage: &str, fraction: f64| -> bool {
            calls += 1;
            match case.progress_mode {
                0 | 1 => true,
                2 => !(stage == "subdivide" && fraction > 0.0),
                3 => stage != "regularize",
                4 => stage != "align edges",
                5 => stage != "decimate",
                _ => calls < 3,
            }
        };
        let request = PipelineRequest {
            settings: &settings,
            bounds: &bounds,
            mode: case.mode,
            face_excluded: if case.use_excluded {
                excluded.as_slice()
            } else {
                &[]
            },
            on_progress: if case.progress_mode != 0 {
                Some(&mut progress)
            } else {
                None
            },
            color_sample: (case.color_mode != 0)
                .then_some(&color_sample as &ares_core::texture_bake::ColorSampleFn<'_>),
        };
        let result = run_pipeline(&soup, sample, request);
        let mut bytes = soup_bytes(&result.geometry);
        push_u32(&mut bytes, result.face_color.len() as u32);
        for c in &result.face_color {
            push_i32(&mut bytes, *c);
        }
        push_u32(&mut bytes, result.face_parent_id.len() as u32);
        for id in &result.face_parent_id {
            push_i32(&mut bytes, *id);
        }
        push_u32(&mut bytes, u32::from(result.safety_cap_hit));
        push_u32(&mut bytes, u32::from(result.locked_over_budget));
        push_u32(&mut bytes, result.collapse_count as u32);
        push_u32(&mut bytes, u32::from(result.canceled));
        push_u32(&mut bytes, result.triangles_refined as u32);
        push_u32(&mut bytes, result.triangles_budget as u32);
        push_u32(&mut bytes, u32::from(result.budget_limited));
        push_u32(&mut bytes, u32::from(result.simplified));
        assert_eq!(
            bytes,
            expected,
            "pipeline mode={:?} refine={} reg={} reloc={} flip={} excl={} painted={} within={} color={} sample={} progress={}",
            case.mode,
            case.refine,
            case.regularize,
            case.relocate,
            case.flip,
            case.use_excluded,
            case.painted_mode,
            case.within_mode,
            case.color_mode,
            case.sample_mode,
            case.progress_mode
        );
    }
}

fn torus_soup() -> TriSoup {
    const NU: usize = 96;
    const NV: usize = 48;
    let (big_r, small_r) = (20.0f64, 6.0f64);
    let mut points = Vec::with_capacity(NU * NV);
    for i in 0..NU {
        let u = 2.0 * std::f64::consts::PI * i as f64 / NU as f64;
        for j in 0..NV {
            let v = 2.0 * std::f64::consts::PI * j as f64 / NV as f64;
            let radius = big_r + small_r * v.cos();
            points.push([
                (radius * u.cos()) as f32,
                (radius * u.sin()) as f32,
                (small_r * v.sin()) as f32,
            ]);
        }
    }
    let mut pos = Vec::with_capacity(NU * NV * 6);
    for i in 0..NU {
        for j in 0..NV {
            let a = i * NV + j;
            let b = ((i + 1) % NU) * NV + j;
            let c = i * NV + (j + 1) % NV;
            let d = ((i + 1) % NU) * NV + (j + 1) % NV;
            for t in [[a, b, c], [b, d, c]] {
                pos.extend(t.map(|vertex| points[vertex]));
            }
        }
    }
    TriSoup {
        nrm: vec![[0.0; 3]; pos.len()],
        pos,
        exclude_weight: Vec::new(),
    }
}

fn box_soup() -> TriSoup {
    const W: f64 = 40.0;
    const D: f64 = 30.0;
    const H: f64 = 8.0;
    let mut pos = Vec::new();
    let mut push = |tri: [[f32; 3]; 3]| pos.extend_from_slice(&tri);
    for i in 0..60 {
        let x0 = W * i as f64 / 60.0;
        let x1 = W * (i + 1) as f64 / 60.0;
        for j in 0..45 {
            let y0 = D * j as f64 / 45.0;
            let y1 = D * (j + 1) as f64 / 45.0;
            let a = [x0 as f32, y0 as f32, H as f32];
            let b = [x1 as f32, y0 as f32, H as f32];
            let c = [x0 as f32, y1 as f32, H as f32];
            let d = [x1 as f32, y1 as f32, H as f32];
            push([a, b, c]);
            push([b, d, c]);
        }
    }
    let bottom = [
        [0.0f32, 0.0, 0.0],
        [W as f32, 0.0, 0.0],
        [W as f32, D as f32, 0.0],
        [0.0, D as f32, 0.0],
    ];
    let top = [
        [0.0f32, 0.0, H as f32],
        [W as f32, 0.0, H as f32],
        [W as f32, D as f32, H as f32],
        [0.0, D as f32, H as f32],
    ];
    push([bottom[0], bottom[2], bottom[1]]);
    push([bottom[0], bottom[3], bottom[2]]);
    for k in 0..4 {
        let k2 = (k + 1) % 4;
        push([bottom[k], bottom[k2], top[k2]]);
        push([bottom[k], top[k2], top[k]]);
    }
    TriSoup {
        nrm: vec![[0.0; 3]; pos.len()],
        pos,
        exclude_weight: Vec::new(),
    }
}

fn cone_soup() -> TriSoup {
    const N: usize = 200;
    const R: f64 = 10.0;
    const H: f64 = 15.0;
    let tip = [0.0f32, 0.0, H as f32];
    let base: Vec<[f32; 3]> = (0..N)
        .map(|i| {
            let a = 2.0 * std::f64::consts::PI * i as f64 / N as f64;
            [(R * a.cos()) as f32, (R * a.sin()) as f32, 0.0]
        })
        .collect();
    let mut pos = Vec::new();
    for i in 0..N {
        pos.extend_from_slice(&[tip, base[i], base[(i + 1) % N]]);
    }
    for i in 1..N - 1 {
        pos.extend_from_slice(&[base[0], base[i], base[i + 1]]);
    }
    TriSoup {
        nrm: vec![[0.0; 3]; pos.len()],
        pos,
        exclude_weight: Vec::new(),
    }
}

fn subdivide_result_bytes(result: &ares_core::texture_bake::SubdivideResult) -> Vec<u8> {
    let mut bytes = soup_bytes(&result.geometry);
    push_u32(&mut bytes, result.face_parent_id.len() as u32);
    for id in &result.face_parent_id {
        push_i32(&mut bytes, *id);
    }
    push_u32(&mut bytes, u32::from(result.safety_cap_hit));
    bytes
}

fn regularize_result_bytes(result: &ares_core::texture_bake::RegularizeResult) -> Vec<u8> {
    let mut bytes = soup_bytes(&result.geometry);
    push_u32(&mut bytes, result.face_parent_id.len() as u32);
    for id in &result.face_parent_id {
        push_i32(&mut bytes, *id);
    }
    push_u32(&mut bytes, result.collapse_count as u32);
    let stats = &result.reject_stats;
    for value in [
        stats.frozen,
        stats.wing_count,
        stats.link_condition,
        stats.edge_cap,
        stats.normal_change,
        stats.degenerate,
        stats.folded_apex,
    ] {
        push_u32(&mut bytes, value as u32);
    }
    bytes
}

fn pipeline_params(
    mode: PipelineMode,
    settings: &PipelineSettings,
    bounds: &DisplaceBounds,
) -> Vec<u8> {
    let mut params = Vec::new();
    push_u32(&mut params, u32::from(mode == PipelineMode::Export));
    push_u64(&mut params, settings.refine_length.to_bits());
    push_u32(&mut params, u32::from(settings.regularize));
    push_u64(&mut params, settings.regularize_second_pass_mul.to_bits());
    push_u32(&mut params, u32::from(settings.relocate));
    push_u32(&mut params, u32::from(settings.flip_edges));
    push_u32(&mut params, settings.displace.amplitude.to_bits());
    push_u32(&mut params, u32::from(settings.displace.symmetric));
    push_u32(&mut params, settings.displace.bottom_angle_limit.to_bits());
    push_u32(&mut params, settings.displace.top_angle_limit.to_bits());
    push_u32(&mut params, u32::from(settings.displace.no_downward_z));
    push_u32(&mut params, settings.displace.boundary_falloff.to_bits());
    push_i32(&mut params, settings.displace.blend_normal_smoothing);
    push_u32(&mut params, bounds.min[2].to_bits());
    push_u32(&mut params, bounds.max[2].to_bits());
    push_u64(&mut params, settings.max_triangles as u64);
    push_u32(&mut params, u32::from(settings.harvest_flat));
    push_u64(&mut params, settings.harvest_tol.to_bits());
    push_u32(&mut params, u32::from(settings.preserve_untextured));
    push_u32(&mut params, u32::from(settings.clamp_below_plate));
    push_u64(&mut params, settings.bottom_snap_tol.to_bits());
    push_i32(&mut params, settings.safety_cap);
    for mode in [0u32, 0, 0, 0, 0] {
        push_u32(&mut params, mode);
    }
    params
}

fn pipeline_result_bytes(result: &ares_core::texture_bake::PipelineResult) -> Vec<u8> {
    let mut bytes = soup_bytes(&result.geometry);
    push_u32(&mut bytes, result.face_color.len() as u32);
    for c in &result.face_color {
        push_i32(&mut bytes, *c);
    }
    push_u32(&mut bytes, result.face_parent_id.len() as u32);
    for id in &result.face_parent_id {
        push_i32(&mut bytes, *id);
    }
    push_u32(&mut bytes, u32::from(result.safety_cap_hit));
    push_u32(&mut bytes, u32::from(result.locked_over_budget));
    push_u32(&mut bytes, result.collapse_count as u32);
    push_u32(&mut bytes, u32::from(result.canceled));
    push_u32(&mut bytes, result.triangles_refined as u32);
    push_u32(&mut bytes, result.triangles_budget as u32);
    push_u32(&mut bytes, u32::from(result.budget_limited));
    push_u32(&mut bytes, u32::from(result.simplified));
    bytes
}

fn check_large_stages(probe: &Path, base: &TriSoup, refine: f64, bounds: DisplaceBounds) {
    let input = soup_bytes(base);
    let args = vec![
        "subdivide".into(),
        bits64(refine),
        "0".into(),
        "0".into(),
        "16000000".into(),
        "0".into(),
        "0".into(),
    ];
    let expected = run_probe(probe, &args, &input);
    let sub = subdivide(
        base,
        SubdivideRequest {
            max_edge_length: refine,
            safety_cap: 16_000_000,
            ..SubdivideRequest::default()
        },
    );
    assert!(
        sub.geometry.pos.len() / 3 >= 200_000,
        "{}",
        sub.geometry.pos.len() / 3
    );
    assert!(
        sub.geometry.pos.len() / 3 <= 400_000,
        "{}",
        sub.geometry.pos.len() / 3
    );
    assert_eq!(subdivide_result_bytes(&sub), expected, "large subdivide");
    let refined = sub.geometry;

    let input = soup_bytes(&refined);
    let args = vec![
        "regularize".into(),
        bits64(refine),
        bits64(RegularizeOptions::default().aspect_threshold),
        bits64(RegularizeOptions::default().slack),
        bits64(RegularizeOptions::default().aggressive_slack),
        bits64(RegularizeOptions::default().extreme_sliver_aspect),
        bits64(RegularizeOptions::default().max_normal_delta_cos),
        bits64(RegularizeOptions::default().aggressive_normal_delta_cos),
        bits64(RegularizeOptions::default().sharp_edge_cos),
        RegularizeOptions::default().maxrounds.to_string(),
        "0".into(),
    ];
    let expected = run_probe(probe, &args, &input);
    let reg = regularize_mesh(&refined, &[], refine, &RegularizeOptions::default());
    assert_eq!(regularize_result_bytes(&reg), expected, "large regularize");

    let relocate_settings = RelocateSettings::default();
    let args = vec![
        "relocate".into(),
        relocate_settings.iterations.to_string(),
        bits64(relocate_settings.max_move_fraction),
        bits64(relocate_settings.min_gradient_fraction),
        bits64(relocate_settings.contour_level),
        bits64(relocate_settings.gradient_step_fraction),
        "0".into(),
        "0".into(),
    ];
    let expected = run_probe(probe, &args, &input);
    let rel = relocate_to_contours(&refined, probe_sample, &relocate_settings, &[]);
    let mut bytes = soup_bytes(&rel.geometry);
    push_u32(&mut bytes, rel.moved as u32);
    push_u32(&mut bytes, rel.rejected as u32);
    assert_eq!(bytes, expected, "large relocate");

    let flip_settings = FlipSettings::default();
    let mut flip_input = input.clone();
    push_u32(&mut flip_input, 0);
    let args = vec![
        "flip".into(),
        flip_settings.passes.to_string(),
        bits64(flip_settings.min_gain_fraction),
        bits64(flip_settings.min_planar_cos),
        "0".into(),
        "0".into(),
    ];
    let expected = run_probe(probe, &args, &flip_input);
    let fl = flip_edges_to_height(&refined, &[], probe_sample, &flip_settings, &[]);
    let mut bytes = soup_bytes(&fl.geometry);
    push_u32(&mut bytes, fl.face_parent_id.len() as u32);
    for id in &fl.face_parent_id {
        push_i32(&mut bytes, *id);
    }
    push_u32(&mut bytes, fl.flipped as u32);
    assert_eq!(bytes, expected, "large flip");

    let displace_settings = DisplaceSettings::default();
    let args = vec![
        "displace".into(),
        bits(displace_settings.amplitude),
        u8::from(displace_settings.symmetric).to_string(),
        bits(displace_settings.bottom_angle_limit),
        bits(displace_settings.top_angle_limit),
        u8::from(displace_settings.no_downward_z).to_string(),
        bits(displace_settings.boundary_falloff),
        displace_settings.blend_normal_smoothing.to_string(),
        bits(bounds.min[2]),
        "0".into(),
        "0".into(),
    ];
    let expected = run_probe(probe, &args, &input);
    let disp = apply_displacement(&refined, probe_sample, &displace_settings, &bounds);
    assert_eq!(soup_bytes(&disp), expected, "large displace");

    let harvest_tol = (refine / 32.0).clamp(0.005, 0.05);
    let decimate_args = vec![
        "decimate".into(),
        "50000".into(),
        "1".into(),
        bits64(harvest_tol),
        "0".into(),
        "0".into(),
        "0".into(),
    ];
    let expected = run_probe(probe, &decimate_args, &input);
    let dec = decimate(
        &refined,
        DecimateRequest {
            target_triangles: 50_000,
            harvest_flat: true,
            harvest_tol,
            ..DecimateRequest::default()
        },
    );
    let mut bytes = soup_bytes(&dec.geometry);
    push_u32(&mut bytes, dec.face_color.len() as u32);
    push_u32(&mut bytes, u32::from(dec.locked_over_budget));
    push_u32(&mut bytes, u32::from(dec.target_cost_detail));
    assert_eq!(bytes, expected, "large decimate");
    let decimated = dec.geometry;

    let repair_input = soup_bytes(&decimated);
    let args = vec![
        "repair".into(),
        bits64(RepairOptions::default().weld_quant),
        bits64(RepairOptions::default().on_seg_tol),
        RepairOptions::default().max_iters.to_string(),
        "0".into(),
    ];
    let expected = run_probe(probe, &args, &repair_input);
    let repaired = resolve_t_junctions(&decimated, &RepairOptions::default(), None);
    let mut bytes = soup_bytes(&repaired);
    push_u32(&mut bytes, 0);
    assert_eq!(bytes, expected, "large repair");

    for (mode, max_triangles) in [
        (PipelineMode::Bake, 750_000),
        (PipelineMode::Export, 750_000),
        (PipelineMode::Export, 50_000),
    ] {
        let settings = PipelineSettings {
            refine_length: refine,
            regularize: false,
            displace: DisplaceSettings {
                amplitude: 1.0,
                bottom_angle_limit: 0.0,
                top_angle_limit: 0.0,
                blend_normal_smoothing: 32,
                ..DisplaceSettings::default()
            },
            max_triangles,
            harvest_flat: true,
            harvest_tol,
            preserve_untextured: true,
            clamp_below_plate: true,
            bottom_snap_tol: 0.1,
            ..PipelineSettings::default()
        };
        let mut pipe_input = soup_bytes(base);
        pipe_input.extend_from_slice(&pipeline_params(mode, &settings, &bounds));
        let expected = run_probe(probe, &["pipeline".into(), "0".into()], &pipe_input);
        let request = PipelineRequest {
            settings: &settings,
            bounds: &bounds,
            mode,
            face_excluded: &[],
            on_progress: None,
            color_sample: None,
        };
        let result = run_pipeline(base, probe_sample, request);
        assert_eq!(
            pipeline_result_bytes(&result),
            expected,
            "large pipeline mode={mode:?} budget={max_triangles}"
        );
    }
}

#[test]
fn large_torus_stages_match_probe() {
    let Some(probe) = probe() else {
        return;
    };
    check_large_stages(
        &probe,
        &torus_soup(),
        0.3,
        DisplaceBounds {
            min: [0.0, 0.0, -6.0],
            max: [0.0, 0.0, 6.0],
        },
    );
}

#[test]
fn large_box_stages_match_probe() {
    let Some(probe) = probe() else {
        return;
    };
    check_large_stages(
        &probe,
        &box_soup(),
        0.25,
        DisplaceBounds {
            min: [0.0, 0.0, 0.0],
            max: [0.0, 0.0, 8.0],
        },
    );
}

#[test]
fn large_cone_stages_match_probe() {
    let Some(probe) = probe() else {
        return;
    };
    check_large_stages(
        &probe,
        &cone_soup(),
        0.4,
        DisplaceBounds {
            min: [0.0, 0.0, 0.0],
            max: [0.0, 0.0, 15.0],
        },
    );
}

#[test]
fn clamp_below_bottom_matches_probe() {
    let Some(probe) = probe() else {
        return;
    };
    let soup = box_soup();
    let input = soup_bytes(&soup);
    let bottom = 0.05f32;
    let args = vec!["clamp".into(), bits(bottom)];
    let expected = run_probe(&probe, &args, &input);
    let mut actual = soup;
    clamp_below_bottom(&mut actual, bottom);
    assert_eq!(soup_bytes(&actual), expected, "clamp_below_bottom");
}

#[test]
fn snap_bottom_to_flat_matches_probe() {
    let Some(probe) = probe() else {
        return;
    };
    let soup = box_soup();
    let input = soup_bytes(&soup);
    for (bottom, tol) in [(0.05f32, 0.1f64), (0.0f32, 0.05f64), (0.05, 0.0)] {
        let args = vec!["snap".into(), bits(bottom), bits64(tol)];
        let expected = run_probe(&probe, &args, &input);
        let mut actual = soup.clone();
        let dirty = snap_bottom_to_flat(&mut actual, bottom, tol);
        let mut bytes = soup_bytes(&actual);
        push_u32(&mut bytes, dirty as u32);
        assert_eq!(
            bytes, expected,
            "snap_bottom_to_flat bottom={bottom} tol={tol}"
        );
    }
}
