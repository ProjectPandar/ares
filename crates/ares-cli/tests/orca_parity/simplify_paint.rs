//! Simplify Model `keep_painting` annotation maps (`GLGizmoSimplify.cpp:562-571`)
//! against the original `ModelVolume::save_painting` / `restore_painting` in
//! `tools/chain-probe/simplify-paint.nix`.

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use ares_core::{IndexedTriangleSet, PlaterSession};

use super::simplify_painting_support::{
    model_maps_by_object, object_volumes, simplify_volume, with_all_painting, with_non_model_part,
};

fn probe_maps(
    probe: &Path,
    fixture: &[u8],
    simplified: &IndexedTriangleSet,
) -> BTreeMap<String, BTreeMap<usize, String>> {
    let temp = tempfile::tempdir().unwrap();
    let input = temp.path().join("input.3mf");
    let raw = temp.path().join("new.raw");
    let output = temp.path().join("maps.json");
    let data = temp.path().join("data");
    fs::create_dir(&data).unwrap();
    fs::write(&input, fixture).unwrap();
    let mut bytes = Vec::new();
    bytes.extend_from_slice(&(simplified.vertices.len() as u32).to_le_bytes());
    for vertex in &simplified.vertices {
        for value in vertex {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
    }
    bytes.extend_from_slice(&(simplified.indices.len() as u32).to_le_bytes());
    for triangle in &simplified.indices {
        for value in triangle {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
    }
    fs::write(&raw, bytes).unwrap();
    let resources = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("OrcaSlicer/resources");
    let status = Command::new(probe)
        .args(["simplify-with-keep-painting"])
        .arg(&input)
        .arg(&raw)
        .arg(&output)
        .arg(resources)
        .arg(&data)
        .status()
        .unwrap();
    assert!(status.success(), "probe failed in {:?}", temp.path());
    let json: serde_json::Value = serde_json::from_slice(&fs::read(output).unwrap()).unwrap();
    ["supported", "seam", "mmu", "fuzzy"]
        .into_iter()
        .map(|name| {
            let map = json[name]
                .as_object()
                .unwrap()
                .iter()
                .map(|(triangle, codes)| {
                    (
                        triangle.parse::<usize>().unwrap(),
                        codes.as_str().unwrap().to_owned(),
                    )
                })
                .collect();
            (name.to_owned(), map)
        })
        .collect()
}

fn assert_maps_match(
    ares: &BTreeMap<String, BTreeMap<usize, String>>,
    probe: &BTreeMap<String, BTreeMap<usize, String>>,
) {
    for (ares_name, probe_name) in [
        ("paint_supports", "supported"),
        ("paint_seam", "seam"),
        ("paint_color", "mmu"),
        ("paint_fuzzy_skin", "fuzzy"),
    ] {
        assert_eq!(ares[ares_name], probe[probe_name], "{ares_name}");
    }
}

#[test]
fn simplify_keep_painting_maps_match_the_upstream_probe() {
    let Some(probe) = crate::native_environment::binary("ARES_SIMPLIFY_PAINT_BIN") else {
        return;
    };
    let mut session = PlaterSession::load(with_all_painting()).unwrap();
    let (object, volumes) = object_volumes(&session);
    let simplified = simplify_volume(&session, 0, volumes[0]);
    let before = model_maps_by_object(&session);
    let removed = session
        .apply_simplified_mesh(object, volumes[0], simplified.clone(), true)
        .unwrap();
    assert!(!removed);
    let after = model_maps_by_object(&session);
    let worked = &after[&(volumes[0] as usize)];
    assert!(worked.values().any(|map| !map.is_empty()));
    assert_eq!(
        before[&(volumes[1] as usize)],
        after[&(volumes[1] as usize)],
        "other volume painting must stay"
    );
    let reference = probe_maps(&probe, &with_all_painting(), &simplified);
    assert_maps_match(worked, &reference);
}

#[test]
fn simplify_keep_painting_non_model_part_matches_the_upstream_probe() {
    let Some(probe) = crate::native_environment::binary("ARES_SIMPLIFY_PAINT_BIN") else {
        return;
    };
    let fixture = with_non_model_part(&with_all_painting());
    let mut session = PlaterSession::load(fixture.clone()).unwrap();
    let (object, volumes) = object_volumes(&session);
    let simplified = simplify_volume(&session, 0, volumes[0]);
    let before = model_maps_by_object(&session);
    let removed = session
        .apply_simplified_mesh(object, volumes[0], simplified.clone(), true)
        .unwrap();
    assert!(!removed);
    let after = model_maps_by_object(&session);
    let worked = &after[&(volumes[0] as usize)];
    assert!(worked.values().all(|map| map.is_empty()), "{worked:?}");
    assert_eq!(
        before[&(volumes[1] as usize)],
        after[&(volumes[1] as usize)],
        "other volume painting must stay"
    );
    let reference = probe_maps(&probe, &fixture, &simplified);
    assert_maps_match(worked, &reference);
}
