//! TextureBake slice 1 (`TextureBakeIndex.cpp`, `TextureBakeMesh.cpp`,
//! `TextureBakeDisplace.cpp`, v2.5.5 `3c88cf76`) against the original functions
//! built by `tools/chain-probe/texture-bake.nix`. Every output byte must match.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use ares_core::texture_bake::{
    DisplaceBounds, DisplaceSettings, IndexedTriangleSet, TriSoup, WELD_GRID_DECIMATION,
    WELD_GRID_EXPORT, WELD_GRID_GEOMETRY, apply_displacement, to_indexed_triangle_set, to_soup,
    weld_vertices,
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
