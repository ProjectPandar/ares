pub use std::fs;
pub use std::path::{Path, PathBuf};
pub use std::process::Command;

pub use ares_core::texture_bake::{
    DecimateRequest, DisplaceBounds, DisplaceSettings, FlipSettings, IndexedTriangleSet,
    PipelineMode, PipelineRequest, PipelineSettings, RegularizeOptions, RelocateSettings,
    RepairOptions, SubdivideRequest, TriSoup, WELD_GRID_DECIMATION, WELD_GRID_EXPORT,
    WELD_GRID_GEOMETRY, apply_displacement, clamp_below_bottom, count_area_slivers,
    count_edge_defects, decimate, flip_edges_to_height, regularize_mesh, relocate_to_contours,
    resolve_t_junctions, run_pipeline, snap_bottom_to_flat, subdivide, to_indexed_triangle_set,
    to_soup, weld_vertices,
};

pub const PROBE: &str = "ARES_TEXTURE_BAKE_BIN";

pub fn probe() -> Option<PathBuf> {
    std::env::var_os(PROBE).map(PathBuf::from)
}

pub fn bits(value: f32) -> String {
    format!("{:08x}", value.to_bits())
}

pub fn push_u32(out: &mut Vec<u8>, value: u32) {
    out.extend_from_slice(&value.to_le_bytes());
}

pub fn push_i32(out: &mut Vec<u8>, value: i32) {
    out.extend_from_slice(&value.to_le_bytes());
}

pub fn push_f32(out: &mut Vec<u8>, value: f32) {
    out.extend_from_slice(&value.to_le_bytes());
}

pub fn positions_bytes(positions: &[[f32; 3]]) -> Vec<u8> {
    let mut out = Vec::new();
    push_u32(&mut out, positions.len() as u32);
    for p in positions {
        for v in p {
            push_f32(&mut out, *v);
        }
    }
    out
}

pub fn indexed_bytes(mesh: &IndexedTriangleSet, excluded: &[u8]) -> Vec<u8> {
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

pub fn soup_bytes(soup: &TriSoup) -> Vec<u8> {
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

pub fn soup_with_colors(soup: &TriSoup, colors: Option<&[i32]>) -> Vec<u8> {
    let mut out = soup_bytes(soup);
    if let Some(colors) = colors {
        push_u32(&mut out, colors.len() as u32);
        for value in colors {
            push_i32(&mut out, *value);
        }
    }
    out
}

pub fn run_probe(probe: &Path, args: &[String], input: &[u8]) -> Vec<u8> {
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

pub fn fixture() -> (IndexedTriangleSet, Vec<[f32; 3]>) {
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

pub fn probe_sample(position: [f32; 3], smooth: [f32; 3], blend: [f32; 3]) -> f32 {
    let a = position[0].to_bits();
    let b = smooth[1].to_bits();
    let c = blend[2].to_bits();
    let h = a ^ (b << 1) ^ (c >> 1);
    (h & 0x3f) as f32 / 63.0f32
}

pub fn bits64(value: f64) -> String {
    format!("{:016x}", value.to_bits())
}

pub fn push_u64(out: &mut Vec<u8>, value: u64) {
    out.extend_from_slice(&value.to_le_bytes());
}

pub fn grid_soup(n: usize) -> TriSoup {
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

pub fn repair_input(soup: &TriSoup, colors: &[i32], color_present: bool) -> Vec<u8> {
    let mut input = soup_bytes(soup);
    if color_present {
        push_u32(&mut input, colors.len() as u32);
        for &c in colors {
            push_i32(&mut input, c);
        }
    }
    input
}

pub fn append_repair_colors(bytes: &mut Vec<u8>, colors: &[i32], color_present: bool) {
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

pub fn painted_value(mode: u32, centroid: [f32; 3]) -> bool {
    mode != 1 || centroid[0] < 5.0
}

pub fn within_value(mode: u32, p: &[f64; 3], r: f64) -> bool {
    if mode == 1 {
        p[0] < 4.0 + r * 0.1
    } else {
        p[2] > 2.0 - r * 0.05
    }
}

pub fn color_value(mode: u32, centroid: [f32; 3]) -> i32 {
    match mode {
        1 => i32::from(centroid[0] > 5.0) * 2 - 1,
        2 => 2,
        _ => 0,
    }
}

pub fn subdivide_result_bytes(result: &ares_core::texture_bake::SubdivideResult) -> Vec<u8> {
    let mut bytes = soup_bytes(&result.geometry);
    push_u32(&mut bytes, result.face_parent_id.len() as u32);
    for id in &result.face_parent_id {
        push_i32(&mut bytes, *id);
    }
    push_u32(&mut bytes, u32::from(result.safety_cap_hit));
    bytes
}

pub fn regularize_result_bytes(result: &ares_core::texture_bake::RegularizeResult) -> Vec<u8> {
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

pub fn pipeline_params(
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

pub fn pipeline_result_bytes(result: &ares_core::texture_bake::PipelineResult) -> Vec<u8> {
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
