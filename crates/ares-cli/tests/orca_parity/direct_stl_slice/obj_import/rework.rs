use std::{fmt::Write as _, fs, path::Path};

use serde_json::json;

use super::{
    fixture,
    harness::{
        Harness, assemble_args, compare_failure, compare_success, export_native_3mf, harness,
        slice_args, stage_files,
    },
};

fn assemble_entries(
    harness: &Harness,
    label: &str,
    files: &[(&str, &[u8])],
    objects: &[serde_json::Value],
) {
    let list = fixture::list_entries(objects);
    let mut staged = files.to_vec();
    staged.push(("list.json", &list));
    let native = assemble_args(harness, "list.json", true, true);
    let ares = assemble_args(harness, "list.json", false, true);
    compare_success(harness, label, &native, &ares, &|cwd| {
        stage_files(cwd, &staged);
    });
}

#[test]
fn assemble_obj_vertex_three_and_negative_volume_colours_match_native() {
    let harness = harness("rework-colours");
    let three = fixture::three_colors();
    assemble_entries(
        &harness,
        "three-colours",
        &[("a.obj", &three)],
        &[fixture::entry("a.obj", json!({}))],
    );
    let negative = fixture::negative_four();
    assemble_entries(
        &harness,
        "negative-volume",
        &[("a.obj", &negative)],
        &[fixture::entry("a.obj", json!({}))],
    );
}

#[test]
fn assemble_obj_quads_three_materials_and_map_kd_match_native() {
    let harness = harness("rework-materials");
    let quads = fixture::quad_mtl_obj();
    assemble_entries(
        &harness,
        "quads-three-materials",
        &[("a.obj", &quads), ("m.mtl", fixture::mtl_three())],
        &[fixture::entry("a.obj", json!({}))],
    );
    let map_kd = fixture::mtl_map_kd_obj();
    assemble_entries(
        &harness,
        "map-kd-list",
        &[("a.obj", &map_kd), ("m.mtl", fixture::mtl_map_kd())],
        &[fixture::entry("a.obj", json!({}))],
    );
}

#[test]
fn assemble_obj_w4_and_two_coloured_with_plain_match_native() {
    let harness = harness("rework-inputs");
    let w4 = fixture::w4_obj();
    assemble_entries(
        &harness,
        "xyz-w",
        &[("a.obj", &w4)],
        &[fixture::entry("a.obj", json!({}))],
    );
    let two = fixture::vertex_colors();
    let three = fixture::three_colors();
    let plain = fixture::plain();
    assemble_entries(
        &harness,
        "two-coloured-and-plain",
        &[("a.obj", &two), ("b.obj", &three), ("c.obj", &plain)],
        &[
            fixture::entry("a.obj", json!({"pos_x": [-30]})),
            fixture::entry("b.obj", json!({"pos_x": [0]})),
            fixture::entry("c.obj", json!({"pos_x": [30], "filaments": [3]})),
        ],
    );
}

#[test]
fn assemble_obj_group_copies_and_extruder_override_match_native() {
    let harness = harness("rework-groups");
    let two = fixture::vertex_colors();
    let plain = fixture::plain();
    assemble_entries(
        &harness,
        "group",
        &[("a.obj", &two), ("c.obj", &plain)],
        &[
            fixture::entry("a.obj", json!({"pos_x": [-20], "assemble_index": [1]})),
            fixture::entry(
                "c.obj",
                json!({"pos_x": [5], "filaments": [2], "assemble_index": [1]}),
            ),
        ],
    );
    assemble_entries(
        &harness,
        "copies",
        &[("a.obj", &two)],
        &[fixture::entry(
            "a.obj",
            json!({
                "count": 2,
                "filaments": [2, 1],
                "pos_x": [-20, 40],
                "pos_y": [0, 0],
                "pos_z": [0, 0],
            }),
        )],
    );
    let three = fixture::three_colors();
    assemble_entries(
        &harness,
        "group-extruder-override",
        &[("a.obj", &three)],
        &[fixture::entry(
            "a.obj",
            json!({
                "assemble_index": [1],
                "print_params": {"extruder": "2"},
            }),
        )],
    );
}

#[test]
fn assemble_obj_palette_overflow_matches_native() {
    let harness = harness("rework-overflow");
    let grid = fixture::grid_obj(2);
    assemble_entries(
        &harness,
        "palette-overflow",
        &[("a.obj", &grid), ("b.obj", &grid)],
        &[
            fixture::entry("a.obj", json!({"pos_x": [-20]})),
            fixture::entry("b.obj", json!({"pos_x": [20]})),
        ],
    );
}

#[test]
fn assemble_obj_more_than_sixteen_colours_matches_native() {
    let harness = harness("rework-many-colours");
    let grid = fixture::grid_obj(3);
    assemble_entries(
        &harness,
        "more-than-sixteen",
        &[("a.obj", &grid)],
        &[fixture::entry("a.obj", json!({}))],
    );
}

#[test]
fn assemble_obj_3mf_with_more_than_sixteen_colours_matches_native() {
    let harness = harness("rework-3mf");
    let grid = fixture::grid_obj(3);
    let list = fixture::list_entries(&[fixture::entry("a.obj", json!({}))]);
    let bytes = export_native_3mf(&harness, &[("a.obj", &grid), ("list.json", &list)]);
    let input = Path::new("saved.3mf");
    let native = slice_args(&harness, input, true);
    let ares = slice_args(&harness, input, false);
    compare_success(&harness, "3mf-many-colours", &native, &ares, &|cwd| {
        fs::write(cwd.join("saved.3mf"), &bytes).unwrap();
    });
}

const PILLAR_VERTICES: [[f32; 3]; 8] = [
    [108.0, 122.0, 0.0],
    [118.0, 122.0, 0.0],
    [118.0, 132.0, 0.0],
    [108.0, 132.0, 0.0],
    [108.0, 122.0, 10.0],
    [118.0, 122.0, 10.0],
    [118.0, 132.0, 10.0],
    [108.0, 132.0, 10.0],
];
const PILLAR_TRIANGLES: [[u32; 3]; 12] = [
    [0, 3, 2],
    [0, 2, 1],
    [4, 5, 6],
    [4, 6, 7],
    [0, 1, 5],
    [0, 5, 4],
    [1, 2, 6],
    [1, 6, 5],
    [2, 3, 7],
    [2, 7, 6],
    [3, 0, 4],
    [3, 4, 7],
];
const PILLAR_COLORS: [[f32; 3]; 2] = [[0.9, 0.1, 0.1], [0.1, 0.2, 0.9]];

fn number(value: f32) -> String {
    let mut text = format!("{value:.6}");
    while text.ends_with('0') {
        text.pop();
    }
    if text.ends_with('.') {
        text.pop();
    }
    text
}

fn write_vertices(output: &mut String, vertices: &[[f32; 3]], colors: Option<&[[f32; 3]]>) {
    for (index, [x, y, z]) in vertices.iter().enumerate() {
        write!(output, "v {} {} {}", number(*x), number(*y), number(*z)).unwrap();
        if let Some(colors) = colors {
            let [r, g, b] = colors[index];
            write!(output, " {} {} {}", number(r), number(g), number(b)).unwrap();
        }
        output.push('\n');
    }
}

fn write_faces(output: &mut String, faces: &[[u32; 3]], offset: u32) {
    for [a, b, c] in faces {
        writeln!(
            output,
            "f {} {} {}",
            a + offset + 1,
            b + offset + 1,
            c + offset + 1
        )
        .unwrap();
    }
}

fn pillars_obj(nx: u32, ny: u32) -> Vec<u8> {
    let mut vertices = Vec::new();
    let mut colors = Vec::new();
    let mut faces = Vec::new();
    for i in 0..nx {
        for j in 0..ny {
            let base = vertices.len() as u32;
            for (k, vertex) in PILLAR_VERTICES.iter().enumerate() {
                vertices.push([
                    90.0 + i as f32 * 5.0 + (vertex[0] - 108.0) / 10.0 * 4.0,
                    100.0 + j as f32 * 5.0 + (vertex[1] - 122.0) / 10.0 * 4.0,
                    vertex[2] / 10.0,
                ]);
                colors.push(PILLAR_COLORS[(k + i as usize + j as usize) % 2]);
            }
            for triangle in PILLAR_TRIANGLES {
                faces.push([triangle[0] + base, triangle[1] + base, triangle[2] + base]);
            }
        }
    }
    let mut output = String::new();
    write_vertices(&mut output, &vertices, Some(&colors));
    for [a, b, c] in faces {
        writeln!(output, "f {} {} {}", a + 1, b + 1, c + 1).unwrap();
    }
    output.into_bytes()
}

fn hex_float_obj() -> Vec<u8> {
    let mut output = String::new();
    let colors = [["0x1p3", "0x10", "0x0.8p0"], ["0x1p-1", "0x1p-2", "0x0p0"]];
    for (index, [x, y, z]) in PILLAR_VERTICES.iter().enumerate() {
        let [r, g, b] = colors[index % 2];
        writeln!(
            output,
            "v {} {} {} {} {} {}",
            number(*x),
            number(*y),
            number(*z),
            r,
            g,
            b
        )
        .unwrap();
    }
    write_faces(&mut output, &PILLAR_TRIANGLES, 0);
    output.into_bytes()
}

fn two_mtllib_obj() -> Vec<u8> {
    let mut output = String::from("mtllib one.mtl\nmtllib two.mtl\n");
    write_vertices(&mut output, &PILLAR_VERTICES, None);
    for (index, [a, b, c]) in PILLAR_TRIANGLES.into_iter().enumerate() {
        let material = if index < 6 { "a" } else { "b" };
        writeln!(output, "usemtl {material}").unwrap();
        writeln!(output, "f {} {} {}", a + 1, b + 1, c + 1).unwrap();
    }
    output.into_bytes()
}

#[test]
fn assemble_obj_per_island_pillar_segmentation_matches_native() {
    let harness = harness("rework-islands");
    let p30 = pillars_obj(6, 5);
    assemble_entries(
        &harness,
        "p30low",
        &[("a.obj", &p30)],
        &[fixture::entry("a.obj", json!({}))],
    );
    let p72 = pillars_obj(9, 8);
    assemble_entries(
        &harness,
        "p72low",
        &[("a.obj", &p72)],
        &[fixture::entry("a.obj", json!({}))],
    );
}

#[test]
fn assemble_obj_hex_float_numbers_match_native() {
    let harness = harness("rework-hex");
    let obj = hex_float_obj();
    let list = fixture::list_entries(&[fixture::entry("a.obj", json!({}))]);
    let native = assemble_args(&harness, "list.json", true, true);
    let ares = assemble_args(&harness, "list.json", false, true);
    compare_failure(&harness, "hex-float", 250, (&native, &ares), &|cwd| {
        stage_files(
            cwd,
            &[("a.obj", obj.as_slice()), ("list.json", list.as_slice())],
        );
    });
}

#[test]
fn assemble_obj_two_mtllib_files_match_native() {
    let harness = harness("rework-mtllib");
    let obj = two_mtllib_obj();
    assemble_entries(
        &harness,
        "two-mtllib-kd",
        &[
            ("a.obj", &obj),
            ("one.mtl", b"newmtl a\nKd 0.9 0.1 0.1\n"),
            ("two.mtl", b"Kd 0.1 0.2 0.9\nnewmtl b\nKd 0.1 0.8 0.2\n"),
        ],
        &[fixture::entry("a.obj", json!({}))],
    );
    let obj = two_mtllib_obj();
    assemble_entries(
        &harness,
        "two-mtllib-map-kd",
        &[
            ("a.obj", &obj),
            ("one.mtl", b"newmtl a\nKd 0.9 0.1 0.1\n"),
            ("two.mtl", b"map_Kd t.png\nnewmtl b\nKd 0.1 0.8 0.2\n"),
        ],
        &[fixture::entry("a.obj", json!({}))],
    );
}
