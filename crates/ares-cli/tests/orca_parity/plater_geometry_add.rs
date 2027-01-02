//! Geometry add into the open plater (`Plater::open_3mf_file` LoadGeometry,
//! `Plater::priv::load_files` LoadModel + `load_model_objects`,
//! `Plater.cpp:10339-10510`).

use ares_core::{
    ConfigOverrides, ModelFileDecisions, PlaterSession, ProfileSliceRequest, ProjectVolumeType,
    read_model_file_geometry, read_step_geometry, read_three_mf_geometry,
};

use super::{TWO_PLATES, assert_oracle_like_native, load};

pub(super) const ENDER3: &str = "tests/parity/orca_cli_ender3.3mf";
pub(super) const PAINTED_MODIFIER: &str =
    "tests/parity/painted-fuzzy/stock-fuzzy-painted-modifier-fuzzy-settings.3mf";
const STEP: &[u8] = include_bytes!("../../../../tests/parity/export-stl-direct/cube.step");
pub(super) const CATALOG: &str = r#"{"vendors":[{"id":"SyntheticCurrent","index":{"name":"SyntheticCurrent","machine_model_list":[{"name":"SyntheticCube","sub_path":"model.json"}],"machine_list":[{"sub_path":"machine.json"}],"process_list":[{"sub_path":"process.json"}],"filament_list":[{"sub_path":"filament.json"}]},"files":{"model.json":{"name":"SyntheticCube","nozzle_diameter":"0.4"},"machine.json":{"type":"machine","name":"current-machine","from":"system","instantiation":"true","printer_model":"SyntheticCube","printer_variant":"0.4","nozzle_diameter":[0.4],"layer_change_gcode":"G92 E0","printable_area":["0x0","256x0","256x256","0x256"]},"process.json":{"type":"process","name":"current-process","from":"system","instantiation":"true","layer_height":"0.27"},"filament.json":{"type":"filament","name":"current-filament","from":"system","instantiation":"true","filament_diameter":[1.75]}}}],"imports":[]}"#;
pub(super) const SELECTION: &str =
    r#"{"machine":"current-machine","process":"current-process","filaments":["current-filament"]}"#;

pub(super) fn read_painted_geometry() -> ares_core::LoadedModelFile {
    let bytes = std::fs::read(crate::runner::repo_root().join(PAINTED_MODIFIER)).unwrap();
    read_painted_bytes(&bytes)
}

pub(super) fn read_painted_bytes(bytes: &[u8]) -> ares_core::LoadedModelFile {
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
        ))
        .unwrap()
}

pub(super) fn read_swapped_painted_geometry() -> ares_core::LoadedModelFile {
    let source = std::fs::read(crate::runner::repo_root().join(PAINTED_MODIFIER)).unwrap();
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(source)).unwrap();
    let mut writer = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut file = archive.by_index(index).unwrap();
        let mut data = Vec::new();
        std::io::Read::read_to_end(&mut file, &mut data).unwrap();
        if file.name() == "Metadata/model_settings.config" {
            let text = String::from_utf8(data).unwrap();
            let start = text.find("<part id=\"1\"").unwrap();
            let second = text.find("<part id=\"2\"").unwrap();
            let end = text[second..].find("</part>").unwrap() + second + "</part>".len();
            let first_end = text[start..].find("</part>").unwrap() + start + "</part>".len();
            data = format!(
                "{}{}{}{}",
                &text[..start],
                &text[second..end],
                &text[first_end..second],
                &text[start..first_end]
            )
            .into_bytes();
            data.extend_from_slice(&text.as_bytes()[end..]);
        }
        writer
            .start_file(file.name(), zip::write::SimpleFileOptions::default())
            .unwrap();
        std::io::Write::write_all(&mut writer, &data).unwrap();
    }
    let bytes = writer.finish().unwrap().into_inner();
    read_painted_bytes(&bytes)
}

pub(super) fn stl_box(size: [f32; 3], origin: [f32; 3]) -> Vec<u8> {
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
            out.extend_from_slice(&(origin[0] + (x - 0.5) * size[0]).to_le_bytes());
            out.extend_from_slice(&(origin[1] + (y - 0.5) * size[1]).to_le_bytes());
            out.extend_from_slice(&(origin[2] + (z - 0.5) * size[2]).to_le_bytes());
        }
        out.extend_from_slice(&0u16.to_le_bytes());
    }
    out
}

pub(super) fn stl_cube(size: [f32; 3]) -> Vec<u8> {
    stl_box(size, [0.0; 3])
}

pub(super) fn saved_and_slice_like_native(label: &str, session: &PlaterSession, plate: u32) {
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    let mut reopened = PlaterSession::load(saved.clone()).unwrap();
    assert_oracle_like_native(label, &mut reopened, saved, plate);
}

pub(super) fn size_of(session: &PlaterSession, object: usize) -> [f64; 3] {
    session
        .scale_and_size(object, 0, ares_core::CoordinateType::World)
        .unwrap()
        .1
}

#[test]
fn geometry_add_3mf_keeps_current_project_and_adds_metadata_on_empty_and_occupied_plates() {
    let mut empty = load(ENDER3);
    empty.delete_all_objects().unwrap();
    let before_layer_height = empty.project().settings().process.object.layer_height.0;
    let loaded = read_painted_geometry();
    let info = loaded.info();
    assert_eq!(info.format, ares_core::ModelFileFormat::ThreeMf);
    assert_eq!(info.object_names, ["cube10.stl"]);
    let prepared = empty
        .prepare_geometry_file(loaded, ModelFileDecisions::default(), true)
        .unwrap();
    assert!(prepared.questions().is_empty());
    let added = empty.add_geometry_files(prepared, Vec::new()).unwrap();
    assert_eq!(added, [0]);
    let object = &empty.project().objects()[0];
    assert_eq!(object.name(), "cube10.stl");
    assert_eq!(object.volumes().len(), 2);
    assert_eq!(
        object.volumes()[0].volume_type(),
        ProjectVolumeType::ModelPart
    );
    assert_eq!(
        object.volumes()[1].volume_type(),
        ProjectVolumeType::ParameterModifier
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
    let mut reopened = PlaterSession::load(saved.clone()).unwrap();
    assert_oracle_like_native("geometry-add-empty", &mut reopened, saved, 1);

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
    let loaded = read_painted_geometry();
    let prepared = occupied
        .prepare_geometry_file(loaded, ModelFileDecisions::default(), true)
        .unwrap();
    assert!(prepared.questions().is_empty());
    let added = occupied.add_geometry_files(prepared, Vec::new()).unwrap();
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
        ProjectVolumeType::ParameterModifier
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
    let mut reopened = PlaterSession::load(saved.clone()).unwrap();
    assert_oracle_like_native("geometry-add-occupied", &mut reopened, saved, 1);
}

#[test]
fn geometry_add_step_and_several_files_place_on_current_plate() {
    let mut session = load(ENDER3);
    session.delete_all_objects().unwrap();
    let loaded = read_step_geometry(STEP, "cube.step", Default::default()).unwrap();
    let prepared = session
        .prepare_geometry_file(loaded, ModelFileDecisions::default(), true)
        .unwrap();
    assert!(prepared.questions().is_empty());
    let added = session.add_geometry_files(prepared, Vec::new()).unwrap();
    assert_eq!(added, [0]);
    assert_eq!(session.project().objects()[0].name(), "cube.step");
    assert!(!session.project().objects()[0].volumes().is_empty());
    saved_and_slice_like_native("geometry-add-step", &session, 1);

    let mut several = load(ENDER3);
    several.delete_all_objects().unwrap();
    let first = read_model_file_geometry("left.stl", &stl_cube([4.0, 4.0, 4.0])).unwrap();
    let second = read_model_file_geometry("right.stl", &stl_cube([4.0, 4.0, 4.0])).unwrap();
    let prepared = several
        .prepare_geometry_files(
            vec![
                (first, ModelFileDecisions::default()),
                (second, ModelFileDecisions::default()),
            ],
            false,
            true,
        )
        .unwrap();
    assert!(prepared.questions().is_empty());
    let added = several.add_geometry_files(prepared, Vec::new()).unwrap();
    assert_eq!(added, [0, 1]);
    for object in &several.project().objects()[..2] {
        let matrix = object.instances()[0].transform().to_column_major();
        assert_eq!([matrix[12], matrix[13]], [110.0, 110.0]);
    }
    several.translate_instance(1, 0, [40.0, 0.0, 0.0]).unwrap();
    saved_and_slice_like_native("geometry-add-several", &several, 1);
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
