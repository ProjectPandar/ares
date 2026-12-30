//! `Object too large` measurement, volume sorting and 3MF batch rules for
//! geometry add (`Plater.cpp:10377-10403, 10355, 9008-9015`).

use ares_core::{
    ConfigOverrides, ModelFileDecisions, ModelUnitScale, PlaterSession, ProfileSliceRequest,
    ProjectVolumeType, read_model_file_geometry, read_three_mf_geometry,
};

use super::load;

const ENDER3: &str = "tests/parity/orca_cli_ender3.3mf";
const PAINTED_MODIFIER: &str =
    "tests/parity/painted-fuzzy/stock-fuzzy-painted-modifier-fuzzy-settings.3mf";
const CATALOG: &str = r#"{"vendors":[{"id":"SyntheticCurrent","index":{"name":"SyntheticCurrent","machine_model_list":[{"name":"SyntheticCube","sub_path":"model.json"}],"machine_list":[{"sub_path":"machine.json"}],"process_list":[{"sub_path":"process.json"}],"filament_list":[{"sub_path":"filament.json"}]},"files":{"model.json":{"name":"SyntheticCube","nozzle_diameter":"0.4"},"machine.json":{"type":"machine","name":"current-machine","from":"system","instantiation":"true","printer_model":"SyntheticCube","printer_variant":"0.4","nozzle_diameter":[0.4],"layer_change_gcode":"G92 E0","printable_area":["0x0","256x0","256x256","0x256"]},"process.json":{"type":"process","name":"current-process","from":"system","instantiation":"true","layer_height":"0.27"},"filament.json":{"type":"filament","name":"current-filament","from":"system","instantiation":"true","filament_diameter":[1.75]}}}],"imports":[]}"#;
const SELECTION: &str =
    r#"{"machine":"current-machine","process":"current-process","filaments":["current-filament"]}"#;

fn read_painted_geometry() -> ares_core::LoadedModelFile {
    let bytes = std::fs::read(crate::runner::repo_root().join(PAINTED_MODIFIER)).unwrap();
    read_painted_bytes(&bytes)
}

fn read_painted_bytes(bytes: &[u8]) -> ares_core::LoadedModelFile {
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

fn read_swapped_painted_geometry() -> ares_core::LoadedModelFile {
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
            data.extend_from_slice(&text[end..].as_bytes());
        }
        writer
            .start_file(file.name(), zip::write::SimpleFileOptions::default())
            .unwrap();
        std::io::Write::write_all(&mut writer, &data).unwrap();
    }
    let bytes = writer.finish().unwrap().into_inner();
    read_painted_bytes(&bytes)
}

fn stl_box(size: [f32; 3], origin: [f32; 3]) -> Vec<u8> {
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

fn stl_cube(size: [f32; 3]) -> Vec<u8> {
    stl_box(size, [0.0; 3])
}

fn size_of(session: &PlaterSession, object: usize) -> [f64; 3] {
    session
        .scale_and_size(object, 0, ares_core::CoordinateType::World)
        .unwrap()
        .1
}

#[test]
fn geometry_prepare_measures_too_large_after_unit_and_merge_answers() {
    let mut session = load(ENDER3);
    session.delete_all_objects().unwrap();
    let bytes = stl_cube([3000.0, 3000.0, 3000.0]);
    let prepared = session
        .prepare_geometry_file(
            read_model_file_geometry("huge.stl", &bytes).unwrap(),
            ModelFileDecisions::default(),
            true,
        )
        .unwrap();
    assert_eq!(prepared.questions().len(), 1);
    let entry = &prepared.questions()[0];
    assert!((entry.ratio - 3000.0 / 218.0).abs() < 1e-4);
    assert!(!entry.scale_mesh);
    let mismatch = session
        .add_geometry_files(prepared, Vec::new())
        .unwrap_err();
    assert_eq!(
        mismatch.to_string(),
        "Object too large answers: expected 1, got 0"
    );
    assert!(session.project().objects().is_empty());

    let mut kept = load(ENDER3);
    kept.delete_all_objects().unwrap();
    let prepared = kept
        .prepare_geometry_file(
            read_model_file_geometry("huge.stl", &bytes).unwrap(),
            ModelFileDecisions::default(),
            true,
        )
        .unwrap();
    kept.add_geometry_files(prepared, vec![false]).unwrap();
    assert!((size_of(&kept, 0)[0] - 3000.0).abs() < 1e-3);

    let mut scaled = load(ENDER3);
    scaled.delete_all_objects().unwrap();
    let prepared = scaled
        .prepare_geometry_file(
            read_model_file_geometry("huge.stl", &bytes).unwrap(),
            ModelFileDecisions::default(),
            true,
        )
        .unwrap();
    scaled.add_geometry_files(prepared, vec![true]).unwrap();
    assert!((size_of(&scaled, 0)[0] - 218.0).abs() < 1e-3);

    let mesh_bytes = stl_cube([3_000_000.0, 3_000_000.0, 3_000_000.0]);
    let mut mesh = load(ENDER3);
    mesh.delete_all_objects().unwrap();
    let prepared = mesh
        .prepare_geometry_file(
            read_model_file_geometry("huge.stl", &mesh_bytes).unwrap(),
            ModelFileDecisions::default(),
            true,
        )
        .unwrap();
    assert!(prepared.questions()[0].scale_mesh);
    mesh.add_geometry_files(prepared, vec![true]).unwrap();
    assert!((size_of(&mesh, 0)[0] - 218.0).abs() < 1e-2);

    let meters_bytes = stl_box([2.5, 0.05, 0.05], [0.0; 3]);
    let mut raw = load(ENDER3);
    raw.delete_all_objects().unwrap();
    let prepared = raw
        .prepare_geometry_file(
            read_model_file_geometry("meters.stl", &meters_bytes).unwrap(),
            ModelFileDecisions::default(),
            true,
        )
        .unwrap();
    assert!(prepared.questions().is_empty());
    let mut meters = load(ENDER3);
    meters.delete_all_objects().unwrap();
    let decisions = ModelFileDecisions {
        unit_scale: Some(ModelUnitScale::Meters),
        merge_multipart: false,
    };
    let prepared = meters
        .prepare_geometry_file(
            read_model_file_geometry("meters.stl", &meters_bytes).unwrap(),
            decisions,
            true,
        )
        .unwrap();
    assert_eq!(prepared.questions().len(), 1);
    assert!((prepared.questions()[0].ratio - 2500.0 / 218.0).abs() < 1e-4);
    meters.add_geometry_files(prepared, vec![true]).unwrap();
    assert!((size_of(&meters, 0)[0] - 218.0).abs() < 1e-3);

    let left = stl_box([1500.0; 3], [0.0; 3]);
    let right = stl_box([1500.0; 3], [1500.0, 0.0, 0.0]);
    for bytes in [&left, &right] {
        let mut single = load(ENDER3);
        single.delete_all_objects().unwrap();
        let prepared = single
            .prepare_geometry_file(
                read_model_file_geometry("part.stl", bytes).unwrap(),
                ModelFileDecisions::default(),
                true,
            )
            .unwrap();
        assert!(prepared.questions().is_empty());
    }
    let mut merged = load(ENDER3);
    merged.delete_all_objects().unwrap();
    let paired = vec![
        (
            read_model_file_geometry("left.stl", &left).unwrap(),
            ModelFileDecisions::default(),
        ),
        (
            read_model_file_geometry("right.stl", &right).unwrap(),
            ModelFileDecisions::default(),
        ),
    ];
    let prepared = merged.prepare_geometry_files(paired, true, true).unwrap();
    assert_eq!(prepared.questions().len(), 1);
    assert!((prepared.questions()[0].ratio - 3000.0 / 218.0).abs() < 1e-4);
    merged.add_geometry_files(prepared, vec![true]).unwrap();
    assert_eq!(merged.project().objects().len(), 1);
    assert!((size_of(&merged, 0)[0] - 218.0).abs() < 1e-3);
}

#[test]
fn geometry_prepare_sorts_volumes_and_ignores_batch_auto_drop_with_3mf() {
    let mut session = load(ENDER3);
    session.delete_all_objects().unwrap();
    let prepared = session
        .prepare_geometry_file(
            read_swapped_painted_geometry(),
            ModelFileDecisions::default(),
            true,
        )
        .unwrap();
    assert!(prepared.questions().is_empty());
    session.add_geometry_files(prepared, Vec::new()).unwrap();
    let volumes = session.project().objects()[0].volumes();
    assert_eq!(volumes[0].volume_type(), ProjectVolumeType::ModelPart);
    assert_eq!(
        volumes[1].volume_type(),
        ProjectVolumeType::ParameterModifier
    );

    let mut batch = load(ENDER3);
    batch.delete_all_objects().unwrap();
    let prepared = batch
        .prepare_geometry_files(
            vec![
                (read_painted_geometry(), ModelFileDecisions::default()),
                (
                    read_model_file_geometry("cube.stl", &stl_cube([4.0; 3])).unwrap(),
                    ModelFileDecisions::default(),
                ),
            ],
            true,
            false,
        )
        .unwrap();
    assert!(prepared.questions().is_empty());
    batch.add_geometry_files(prepared, Vec::new()).unwrap();
    assert_eq!(batch.project().objects().len(), 2);
    assert!(
        batch
            .project()
            .objects()
            .iter()
            .all(|object| object.instances()[0].auto_drop())
    );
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
