//! Geometry add into the open plater (`Plater::open_3mf_file` LoadGeometry,
//! `Plater::priv::load_files` LoadModel + `load_model_objects`,
//! `Plater.cpp:10339-10510`).

use ares_core::{
    ConfigOverrides, GeometryDecisions, ModelFileDecisions, PlaterSession, ProfileSliceRequest,
    read_model_file_geometry, read_step_geometry, read_three_mf_geometry,
};

use super::{TWO_PLATES, assert_oracle_like_native, load};

const ENDER3: &str = "tests/parity/orca_cli_ender3.3mf";
const PAINTED_MODIFIER: &str =
    "tests/parity/painted-fuzzy/stock-fuzzy-painted-modifier-fuzzy-settings.3mf";
const STEP: &[u8] = include_bytes!("../../../../tests/parity/export-stl-direct/cube.step");
const CATALOG: &str = r#"{"vendors":[{"id":"SyntheticCurrent","index":{"name":"SyntheticCurrent","machine_model_list":[{"name":"SyntheticCube","sub_path":"model.json"}],"machine_list":[{"sub_path":"machine.json"}],"process_list":[{"sub_path":"process.json"}],"filament_list":[{"sub_path":"filament.json"}]},"files":{"model.json":{"name":"SyntheticCube","nozzle_diameter":"0.4"},"machine.json":{"type":"machine","name":"current-machine","from":"system","instantiation":"true","printer_model":"SyntheticCube","printer_variant":"0.4","nozzle_diameter":[0.4],"layer_change_gcode":"G92 E0","printable_area":["0x0","256x0","256x256","0x256"]},"process.json":{"type":"process","name":"current-process","from":"system","instantiation":"true","layer_height":"0.27"},"filament.json":{"type":"filament","name":"current-filament","from":"system","instantiation":"true","filament_diameter":[1.75]}}}],"imports":[]}"#;
const SELECTION: &str =
    r#"{"machine":"current-machine","process":"current-process","filaments":["current-filament"]}"#;

fn read_painted_geometry(bed: [f64; 2]) -> ares_core::LoadedModelFile {
    let bytes = std::fs::read(crate::runner::repo_root().join(PAINTED_MODIFIER)).unwrap();
    let overrides = ConfigOverrides::default();
    tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap()
        .block_on(read_three_mf_geometry(
            bytes,
            "stock-fuzzy-painted-modifier-fuzzy-settings.3mf",
            ProfileSliceRequest {
                filename: "stock-fuzzy-painted-modifier-fuzzy-settings.3mf",
                catalog_json: CATALOG,
                selection_json: SELECTION,
                plate: None,
                overrides: &overrides,
                placement: ares_core::Placement::None,
            },
            bed,
        ))
        .unwrap()
}

fn stl_cube(size: [f32; 3]) -> Vec<u8> {
    let triangles: [[[f32; 3]; 3]; 12] = [
        [[0., 0., 0.], [1., 0., 0.], [1., 1., 0.]],
        [[0., 0., 0.], [1., 1., 0.], [0., 1., 0.]],
        [[0., 0., 1.], [1., 1., 1.], [1., 0., 1.]],
        [[0., 0., 1.], [0., 1., 1.], [1., 1., 1.]],
        [[0., 0., 0.], [1., 0., 0.], [1., 0., 1.]],
        [[0., 0., 0.], [1., 0., 1.], [0., 0., 1.]],
        [[1., 0., 0.], [1., 1., 0.], [1., 1., 1.]],
        [[1., 0., 0.], [1., 1., 1.], [1., 0., 1.]],
        [[1., 1., 0.], [0., 1., 0.], [0., 1., 1.]],
        [[1., 1., 0.], [0., 1., 1.], [1., 1., 1.]],
        [[0., 1., 0.], [0., 0., 0.], [0., 0., 1.]],
        [[0., 1., 0.], [0., 0., 1.], [0., 1., 1.]],
    ];
    let mut out = vec![0u8; 80];
    out.extend_from_slice(&(triangles.len() as u32).to_le_bytes());
    for triangle in triangles {
        out.extend_from_slice(&[0u8; 12]);
        for [x, y, z] in triangle {
            out.extend_from_slice(&((x - 0.5) * size[0]).to_le_bytes());
            out.extend_from_slice(&((y - 0.5) * size[1]).to_le_bytes());
            out.extend_from_slice(&((z - 0.5) * size[2]).to_le_bytes());
        }
        out.extend_from_slice(&0u16.to_le_bytes());
    }
    out
}

fn saved_and_slice_like_native(label: &str, session: &PlaterSession, plate: u32) {
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    let reopened = PlaterSession::load(saved.clone()).unwrap();
    assert_oracle_like_native(label, &reopened, saved, plate);
}

#[test]
fn geometry_add_3mf_keeps_current_project_and_adds_metadata_on_empty_and_occupied_plates() {
    let mut empty = load(ENDER3);
    empty.delete_all_objects().unwrap();
    let before_layer_height = empty.project().settings().process.object.layer_height.0;
    let loaded = read_painted_geometry([220.0, 220.0]);
    let info = loaded.info();
    assert_eq!(info.format, ares_core::ModelFileFormat::ThreeMf);
    assert_eq!(info.object_names, ["cube10.stl"]);
    let added = empty
        .add_geometry_file(loaded, GeometryDecisions::default(), true)
        .unwrap();
    assert_eq!(added, [0]);
    let object = &empty.project().objects()[0];
    assert_eq!(object.name(), "cube10.stl");
    assert_eq!(object.volumes().len(), 2);
    assert_eq!(
        object.volumes()[0].volume_type(),
        ares_core::ProjectVolumeType::ModelPart
    );
    assert_eq!(
        object.volumes()[1].volume_type(),
        ares_core::ProjectVolumeType::ParameterModifier
    );
    assert_eq!(empty.project().plates().len(), 1);
    assert_eq!(
        empty.project().settings().process.object.layer_height.0,
        before_layer_height
    );
    let saved = empty.save_project(&ConfigOverrides::default()).unwrap();
    let entries = zip_members(&saved);
    let model = String::from_utf8(entries["Metadata/model_settings.config"].clone()).unwrap();
    assert!(model.contains("subtype=\"modifier_part\""));
    assert!(model.contains("fuzzy_skin_thickness"));
    assert!(model.contains("fuzzy_skin_point_distance"));
    let geometry = entries
        .iter()
        .filter(|(name, _)| name.ends_with(".model"))
        .map(|(_, bytes)| String::from_utf8_lossy(bytes))
        .collect::<String>();
    assert!(geometry.contains("paint_fuzzy_skin"));
    let reopened = PlaterSession::load(saved.clone()).unwrap();
    assert_oracle_like_native("geometry-add-empty", &reopened, saved, 1);

    let mut occupied = load(TWO_PLATES);
    occupied
        .translate_instance(0, 0, [-60.0, 0.0, 0.0])
        .unwrap();
    let before_ids: Vec<u32> = occupied
        .project()
        .objects()
        .iter()
        .map(|item| item.id())
        .collect();
    let before_plates = occupied.plates();
    let loaded = read_painted_geometry([220.0, 220.0]);
    let added = occupied
        .add_geometry_file(loaded, GeometryDecisions::default(), true)
        .unwrap();
    assert_eq!(added, [2]);
    let objects = occupied.project().objects();
    assert_eq!(objects.len(), 3);
    assert_eq!(
        &objects[..2]
            .iter()
            .map(|item| item.id())
            .collect::<Vec<_>>(),
        &before_ids
    );
    let existing = objects[0].instances()[0].transform().to_column_major();
    assert_eq!([existing[12], existing[13]], [50.0, 110.0]);
    assert_ne!(objects[2].id(), objects[0].id());
    assert_eq!(objects[2].name(), "cube10.stl");
    let placed = objects[2].instances()[0].transform().to_column_major();
    assert_eq!([placed[12], placed[13]], [110.0, 110.0]);
    assert_eq!(
        objects[2].volumes()[1].volume_type(),
        ares_core::ProjectVolumeType::ParameterModifier
    );
    let after_plates = occupied.plates();
    assert_eq!(after_plates.len(), before_plates.len());
    assert_eq!(occupied.current_plate(), 0);
    assert_eq!(after_plates[1].instances, before_plates[1].instances);
    assert_eq!(occupied.project().plates().len(), 2);
    let saved = occupied.save_project(&ConfigOverrides::default()).unwrap();
    let entries = zip_members(&saved);
    let model = String::from_utf8(entries["Metadata/model_settings.config"].clone()).unwrap();
    assert_eq!(model.matches("<object ").count(), 3);
    assert_eq!(model.matches("<plate>").count(), 2);
    assert!(model.contains("subtype=\"modifier_part\""));
    let reopened = PlaterSession::load(saved.clone()).unwrap();
    assert_oracle_like_native("geometry-add-occupied", &reopened, saved, 1);
}

#[test]
fn geometry_add_step_and_several_files_place_on_current_plate() {
    let mut session = load(ENDER3);
    session.delete_all_objects().unwrap();
    let loaded = read_step_geometry(STEP, "cube.step", Default::default(), [220.0, 220.0]).unwrap();
    let added = session
        .add_geometry_file(loaded, GeometryDecisions::default(), true)
        .unwrap();
    assert_eq!(added, [0]);
    assert_eq!(session.project().objects()[0].name(), "cube.step");
    assert!(!session.project().objects()[0].volumes().is_empty());
    saved_and_slice_like_native("geometry-add-step", &session, 1);

    let mut several = load(ENDER3);
    several.delete_all_objects().unwrap();
    let first =
        read_model_file_geometry("left.stl", &stl_cube([4.0, 4.0, 4.0]), [220.0, 220.0]).unwrap();
    let second =
        read_model_file_geometry("right.stl", &stl_cube([4.0, 4.0, 4.0]), [220.0, 220.0]).unwrap();
    let added = several
        .add_geometry_files(
            vec![
                (
                    first,
                    GeometryDecisions::from(ModelFileDecisions::default()),
                ),
                (
                    second,
                    GeometryDecisions::from(ModelFileDecisions::default()),
                ),
            ],
            false,
            true,
        )
        .unwrap();
    assert_eq!(added, [0, 1]);
    for object in &several.project().objects()[..2] {
        let matrix = object.instances()[0].transform().to_column_major();
        assert_eq!([matrix[12], matrix[13]], [110.0, 110.0]);
    }
    several.translate_instance(1, 0, [40.0, 0.0, 0.0]).unwrap();
    saved_and_slice_like_native("geometry-add-several", &several, 1);
}

#[test]
fn geometry_reader_reports_too_large_and_answers_scale_like_native_rules() {
    let bytes = stl_cube([3000.0, 3000.0, 3000.0]);
    let loaded = read_model_file_geometry("huge.stl", &bytes, [220.0, 220.0]).unwrap();
    assert_eq!(loaded.info().too_large.len(), 1);
    let entry = &loaded.info().too_large[0];
    assert!((entry.ratio - 3000.0 / 218.0).abs() < 1e-6);
    assert!(!entry.scale_mesh);
    let mut session = load(ENDER3);
    session.delete_all_objects().unwrap();
    let added = session
        .add_geometry_file(
            loaded,
            GeometryDecisions {
                scale_too_large: vec![true],
                ..Default::default()
            },
            true,
        )
        .unwrap();
    assert_eq!(added, [0]);
    let size = session
        .scale_and_size(0, 0, ares_core::CoordinateType::World)
        .unwrap()
        .1;
    assert!((size[0] - 218.0).abs() < 1e-3);

    let mesh_bytes = stl_cube([3_000_000.0, 3_000_000.0, 3_000_000.0]);
    let mesh_loaded = read_model_file_geometry("huge.stl", &mesh_bytes, [220.0, 220.0]).unwrap();
    assert!(mesh_loaded.info().too_large[0].scale_mesh);
    let mut session = load(ENDER3);
    session.delete_all_objects().unwrap();
    session
        .add_geometry_file(mesh_loaded, GeometryDecisions::default(), true)
        .unwrap();
    let size = session
        .scale_and_size(0, 0, ares_core::CoordinateType::World)
        .unwrap()
        .1;
    assert!((size[0] - 218.0).abs() < 1e-2);
}

fn zip_members(bytes: &[u8]) -> std::collections::BTreeMap<String, Vec<u8>> {
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut entries = std::collections::BTreeMap::new();
    for index in 0..archive.len() {
        let mut file = archive.by_index(index).unwrap();
        let mut data = Vec::new();
        std::io::Read::read_to_end(&mut file, &mut data).unwrap();
        entries.insert(file.name().to_owned(), data);
    }
    entries
}
