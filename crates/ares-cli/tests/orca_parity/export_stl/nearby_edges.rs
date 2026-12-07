use std::fs;

use super::{OrcaRunner, ares, compare, names, native, write_native_presets};
use crate::case_support::direct_stl_slice::square_stl;

#[test]
fn exports_exact_cube() {
    compare_export(10.0, 10.0, false);
}

#[test]
fn closes_shifted_cube_facet() {
    compare_export(10.0, 10.0005, false);
}

#[test]
fn closes_and_reorients_shifted_cube_facet() {
    compare_export(10.0, 10.0005, true);
}

#[test]
fn exports_exact_wide_box() {
    compare_export(20.0, 10.0, false);
}

#[test]
fn closes_shifted_wide_box_facet_on_second_pass() {
    compare_export(20.0, 9.9995, false);
}

fn compare_export(width: f32, facet_z: f32, reverse: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let filename = "model.stl";
    fs::write(
        runner.work_dir().join(filename),
        box_stl(width, facet_z, reverse),
    )
    .unwrap();
    write_native_presets(runner.work_dir());
    let expected = native(&runner, filename, true, false);
    assert_eq!(names(&expected), ["obj_1_model.stl"]);
    assert_eq!(expected[0].1.len(), 84 + 12 * 50);
    compare(&expected, &ares(&runner, filename, true, false));
}

fn box_stl(width: f32, facet_z: f32, reverse: bool) -> Vec<u8> {
    let mut bytes = square_stl([0.0, 0.0], width, 10.0);
    let axis_normals = [
        [0.0_f32, 0.0, -1.0],
        [0.0, 0.0, 1.0],
        [0.0, -1.0, 0.0],
        [1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [-1.0, 0.0, 0.0],
    ];
    for (index, facet) in bytes[84..].as_chunks_mut::<50>().0.iter_mut().enumerate() {
        let mut normal = axis_normals[index / 2];
        if index == 2 {
            for vertex in facet[12..48].as_chunks_mut::<12>().0 {
                vertex[8..12].copy_from_slice(&facet_z.to_le_bytes());
            }
            if reverse {
                let (second, third) = facet[24..48].split_at_mut(12);
                second.swap_with_slice(third);
                normal[2] = -normal[2];
            }
        }
        for (slot, value) in facet[..12].as_chunks_mut::<4>().0.iter_mut().zip(normal) {
            slot.copy_from_slice(&value.to_le_bytes());
        }
    }
    bytes
}
