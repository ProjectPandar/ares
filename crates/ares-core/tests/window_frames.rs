use ares_core::{
    ConfigOverrides, GuiProfileSliceRequest, Placement, PlaterSession, ProfileSliceRequest,
};
use serde_json::json;

const CUBE: &[u8] = include_bytes!("../../../tests/parity/cube10.stl");

type Box3 = ([f64; 3], [f64; 3]);

fn grow(b: &mut Box3, p: [f64; 3]) {
    let (min, max) = b;
    for ((lo, hi), value) in min.iter_mut().zip(max.iter_mut()).zip(p) {
        *lo = lo.min(value);
        *hi = hi.max(value);
    }
}

fn grow_instance(
    b: &mut Box3,
    instance: &ares_core::ProjectInstance,
    volume: &ares_core::ProjectVolume,
) {
    if volume.volume_type() != ares_core::ProjectVolumeType::ModelPart {
        return;
    }
    for vertex in volume.mesh().vertices() {
        let p = instance
            .transform()
            .transform_point(volume.transform().transform_point(*vertex));
        grow(b, [p.x, p.y, p.z]);
    }
}

fn world(session: &PlaterSession) -> Box3 {
    let mut b = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for object in session.project().objects() {
        for instance in object.instances() {
            for volume in object.volumes() {
                grow_instance(&mut b, instance, volume);
            }
        }
    }
    b
}

fn stl(bytes: &[u8]) -> Box3 {
    let mut b = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for facet in bytes[84..].as_chunks::<50>().0 {
        for vertex in facet[12..48].as_chunks::<12>().0 {
            let v: Vec<f64> = vertex
                .as_slice()
                .as_chunks::<4>()
                .0
                .iter()
                .map(|c| f64::from(f32::from_le_bytes(*c)))
                .collect();
            grow(&mut b, [v[0], v[1], v[2]]);
        }
    }
    b
}

fn assert_same(label: &str, session: &PlaterSession) {
    let out = match session.export_stl_all("x.3mf", &[], false) {
        Ok(out) => out,
        Err(error) => panic!("{label}: export refused: {error}"),
    };
    assert!(!out.files.is_empty(), "{label}: no file");
    let a = world(session);
    let b = stl(&out.files[0].bytes);
    let d: Vec<f64> = (0..3)
        .flat_map(|i| [b.0[i] - a.0[i], b.1[i] - a.1[i]])
        .collect();
    assert!(
        d.iter().all(|v| v.abs() <= 1e-3),
        "{label}: scene {:.3?}..{:.3?} exported {:.3?}..{:.3?}",
        a.0,
        a.1,
        b.0,
        b.1
    );
}

fn shifted(shift: [f32; 3]) -> Vec<u8> {
    let mut bytes = CUBE.to_vec();
    for facet in bytes[84..].as_chunks_mut::<50>().0 {
        for vertex in facet[12..48].as_chunks_mut::<12>().0 {
            for (c, s) in vertex
                .as_mut_slice()
                .as_chunks_mut::<4>()
                .0
                .iter_mut()
                .zip(shift)
            {
                let v = f32::from_le_bytes(*c) + s;
                c.copy_from_slice(&v.to_le_bytes());
            }
        }
    }
    bytes
}

fn catalog() -> String {
    json!({"vendors": [{
        "id": "Acme",
        "index": {
            "name": "Acme",
            "machine_model_list": [{"name": "Acme MM", "sub_path": "model.json"}],
            "machine_list": [{"sub_path": "printer.json"}],
            "process_list": [{"sub_path": "process.json"}],
            "filament_list": [{"sub_path": "pla.json"}]
        },
        "files": {
            "model.json": {"name": "Acme MM", "nozzle_diameter": "0.4"},
            "printer.json": {
                "type": "machine", "name": "Acme MM", "from": "system", "instantiation": "true",
                "printer_model": "Acme MM", "printer_variant": "0.4", "nozzle_diameter": [0.4],
                "printable_area": ["0x0", "256x0", "256x256", "0x256"]
            },
            "process.json": {"type": "process", "name": "Standard", "from": "system", "instantiation": "true"},
            "pla.json": {"type": "filament", "name": "Acme PLA", "from": "system", "instantiation": "true"}
        }
    }], "imports": []})
    .to_string()
}

#[tokio::test]
async fn window_frames_match_exported_stl_for_loaded_and_edited_objects() {
    let catalog = catalog();
    let selection =
        json!({"machine": "Acme MM", "process": "Standard", "filaments": ["Acme PLA"]}).to_string();
    let overrides = ConfigOverrides::default();
    for shift in [[0.0f32, 0.0, 0.0], [20.0, 30.0, 5.0]] {
        let bytes = shifted(shift);
        let load = || async {
            let loaded = ares_core::read_model_file("cube10.stl", &bytes).unwrap();
            PlaterSession::load_loaded_model_with_profiles(
                &loaded,
                ProfileSliceRequest {
                    filename: "cube10.stl",
                    catalog_json: &catalog,
                    selection_json: &selection,
                    plate: None,
                    overrides: &overrides,
                    placement: Placement::Center,
                },
            )
            .unwrap()
        };
        let mut s = load().await;
        assert_same(&format!("stl {shift:?} loaded"), &s);
        s.rotate_instance(0, 0, [0.0, 0.0, 0.6]).unwrap();
        assert_same(&format!("stl {shift:?} rotated z"), &s);
        let mut s = load().await;
        s.rotate_instance(0, 0, [1.2, 0.0, 0.0]).unwrap();
        assert_same(&format!("stl {shift:?} rotated x"), &s);
        let mut s = load().await;
        s.scale_instance(0, 0, [2.0, 1.5, 1.0]).unwrap();
        assert_same(&format!("stl {shift:?} scaled"), &s);
        let mut s = load().await;
        s.translate_instance(0, 0, [10.0, -20.0, 0.0]).unwrap();
        assert_same(&format!("stl {shift:?} moved"), &s);
        let mut s = load().await;
        s.mirror(0, 0, 0).unwrap();
        assert_same(&format!("stl {shift:?} mirrored"), &s);
    }
}

#[test]
fn window_frames_match_exported_stl_for_3mf_fixtures() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/parity/");
    for name in [
        "window-export/one-part.3mf",
        "window-export/turned-z90.3mf",
        "window-export/turned-z180.3mf",
        "window-export/turned-xz30.3mf",
        "window-export/mirrored-turned.3mf",
        "window-export/sheared-turned.3mf",
        "window-export/above-bed-5.3mf",
        "window-export/above-bed-5-no-autodrop.3mf",
        "window-export/sunk-2-one-part.3mf",
        "window-export/sunk-2-several-parts.3mf",
        "saved-multipart-affine-instances/scaled.3mf",
        "saved-multipart-affine-instances/rotated.3mf",
        "window-export/rotated.3mf",
        "window-export/scaled.3mf",
        "window-export/mirrored-instance.3mf",
        "window-export/mirrored-volume.3mf",
        "window-export/affine-combined.3mf",
        "window-export/modifier-outside.3mf",
        "window-export/several-instances.3mf",
        "window-export/negative-volume.3mf",
    ] {
        let bytes = std::fs::read(format!("{root}{name}")).unwrap();
        let mut s = PlaterSession::load(bytes).unwrap();
        assert_same(&format!("{name} loaded"), &s);
        if s.rotate_instance(0, 0, [0.0, 0.0, 0.6]).is_ok() {
            assert_same(&format!("{name} rotated z"), &s);
        }
    }
}

#[tokio::test]
async fn off_centre_stl_fixture_matches_export_and_project_save() {
    let catalog = catalog();
    let selection =
        json!({"machine": "Acme MM", "process": "Standard", "filaments": ["Acme PLA"]}).to_string();
    let overrides = ConfigOverrides::default();
    let bytes = include_bytes!("../../../tests/parity/window-export/off-centre.stl");
    let request = GuiProfileSliceRequest(ProfileSliceRequest {
        filename: "off-centre.stl",
        catalog_json: &catalog,
        selection_json: &selection,
        plate: None,
        overrides: &overrides,
        placement: Placement::Center,
    });
    let loaded = ares_core::read_model_file("off-centre.stl", bytes).unwrap();
    let session = PlaterSession::load_loaded_model_with_profiles(&loaded, request).unwrap();
    assert_same("off-centre stl", &session);
    let separate = session.export_stl_all("x.3mf", &[], true).unwrap();
    assert_eq!(separate.files.len(), 1);
    let one = session.export_stl_all("x.3mf", &[], false).unwrap();
    assert_eq!(one.files.len(), 1);
    let generic = session.export_generic_3mf_with_profiles(request).unwrap();
    let generic_session = PlaterSession::load(generic).unwrap();
    assert_same("off-centre stl generic 3MF", &generic_session);
    let saved = session.save_project_with_profiles(request).unwrap();
    let reloaded = PlaterSession::load(saved).unwrap();
    assert_same("off-centre stl saved project", &reloaded);
}

#[test]
fn window_fixtures_survive_project_save_and_reload() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/parity/");
    let overrides = ConfigOverrides::default();
    for name in [
        "window-export/affine-combined.3mf",
        "window-export/modifier-outside.3mf",
        "window-export/several-instances.3mf",
        "window-export/negative-volume.3mf",
    ] {
        let bytes = std::fs::read(format!("{root}{name}")).unwrap();
        let session = PlaterSession::load(bytes).unwrap();
        let saved = session.save_project(&overrides).unwrap();
        let reloaded = PlaterSession::load(saved).unwrap();
        assert_same(&format!("{name} project saved"), &reloaded);
    }
}
