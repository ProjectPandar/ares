use std::{env, fs, path::Path};

use ares_core::{CutSnap, PlaterSession};

fn load(path: &Path) -> PlaterSession {
    let bytes = fs::read(path).unwrap_or_else(|err| panic!("{}: {err}", path.display()));
    PlaterSession::load(bytes).unwrap_or_else(|err| panic!("{}: {err}", path.display()))
}

#[test]
#[ignore = "requires ARES_SNAP_MESH_RESULT pointing to a planarCutSnap Playwright case output"]
fn host_cut_matches_the_same_native_meshes_as_wasm() {
    let directory =
        env::var_os("ARES_SNAP_MESH_RESULT").expect("ARES_SNAP_MESH_RESULT is required");
    let directory = Path::new(&directory);
    let expected = load(&directory.join("native/cut.3mf"));
    let mut actual = load(&directory.join("input.3mf"));
    let expected = expected.project().objects();
    assert_eq!(expected.len(), 2);
    match expected[0].volumes().len() {
        1 => actual.cut((0, 0), 5.0, [true, true], false).unwrap(),
        2 => actual
            .cut_with_snap(
                (0, 0),
                5.0,
                serde_json::from_value::<CutSnap>(serde_json::json!({
                    "center": [136.75, 135.0],
                    "radius": 1.5,
                    "depth": 1.5,
                    "radiusTolerance": 0.25,
                    "heightTolerance": 0.5,
                }))
                .unwrap(),
                false,
            )
            .unwrap(),
        count => panic!("unexpected reference volume count: {count}"),
    }
    let actual = actual.project().objects();
    assert_eq!(actual.len(), expected.len());
    for (object, (live, reference)) in actual.iter().zip(expected).enumerate() {
        assert_eq!(live.volumes().len(), reference.volumes().len());
        for (part, (live, reference)) in live.volumes().iter().zip(reference.volumes()).enumerate()
        {
            let role = ["upper", "lower"][object];
            assert_eq!(live.volume_type(), reference.volume_type(), "{role}/{part}");
            let (live, reference) = (live.mesh(), reference.mesh());
            assert_eq!(live.triangles(), reference.triangles(), "{role}/{part}");
            assert_eq!(live.vertices().len(), reference.vertices().len());
            for (index, (live, reference)) in
                live.vertices().iter().zip(reference.vertices()).enumerate()
            {
                let bits = |[x, y, z]: [f64; 3]| [x, y, z].map(|v| (v as f32).to_bits());
                assert_eq!(
                    bits([live.x, live.y, live.z]),
                    bits([reference.x, reference.y, reference.z]),
                    "{role}/{part} vertex {index}"
                );
            }
        }
    }
}
