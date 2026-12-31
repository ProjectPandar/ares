use ares_core::{
    ConfigOverrides, ModelFileDecisions, Placement, PlaterSession, ProfileSliceRequest, Project,
    SliceError, read_model_file,
};
use serde_json::json;

#[tokio::test]
async fn both_slice_entries_use_the_complete_original_model_and_apply_edits_once() {
    let base = part([0.8, 0.3, 0.2], [0.0; 3]);
    let upper = part([0.3, 0.8, 0.2], [12.0, 4.0, 2.0]);
    let files = [("base.stl", &base[..]), ("upper.stl", &upper[..])];
    let vendor = json!({"id":"Acme", "index":{"name":"Acme", "machine_model_list":[{"name":"A1", "sub_path":"model.json"}], "machine_list":[{"sub_path":"machine.json"}], "process_list":[{"sub_path":"process.json"}], "filament_list":[{"sub_path":"filament.json"}]}, "files":{
        "model.json":{"name":"A1", "nozzle_diameter":"0.4"},
        "machine.json":{"type":"machine", "name":"A1", "from":"system", "instantiation":"true", "printer_model":"A1", "printer_variant":"0.4", "nozzle_diameter":[0.4], "printable_area":["0x0","256x0","256x256","0x256"], "use_relative_e_distances":false},
        "process.json":{"type":"process", "name":"Standard", "from":"system", "instantiation":"true", "layer_height":"0.2"},
        "filament.json":{"type":"filament", "name":"PLA", "from":"system", "instantiation":"true", "filament_diameter":[1.75]}
    }});
    let catalog = json!({"vendors":[vendor], "imports":[]}).to_string();
    let selection = json!({"machine":"A1", "process":"Standard", "filaments":["PLA"]}).to_string();
    let overrides = ares_core::ConfigOverrides::default();
    let request = ares_core::ProfileSliceRequest {
        filename: "base.stl",
        catalog_json: &catalog,
        selection_json: &selection,
        plate: Some(1),
        overrides: &overrides,
        placement: ares_core::Placement::Center,
    };
    let mut session = load_session(&files, true, true, request).unwrap();
    session.translate_instance(0, 0, [10.0, 0.0, 0.0]).unwrap();
    session.increase_instances(0, 1).unwrap();
    let positions: Vec<_> = session.project().objects()[0]
        .instances()
        .iter()
        .map(|i| i.transform())
        .collect();
    assert_eq!(positions.len(), 2);
    let metadata = ares_core::GenerationMetadata::deterministic(2026, 11, 12, 0, 0, 0);
    let plain = ares_core::slice_plater_plate(
        &session,
        ares_core::PlaterSlice {
            plate: Some(1),
            overrides: &overrides,
            validate_print: false,
        },
        metadata,
        ares_core::SlicerContext::new(0),
    )
    .await
    .unwrap();
    let profiled = ares_core::slice_plater_with_profiles(
        &session,
        request,
        false,
        metadata,
        ares_core::SlicerContext::new(0),
    )
    .await
    .unwrap();
    // `--load-settings` leaves the AMS counts empty, the window has its sidebar's two empty tables (Plater.cpp:1526-1539).
    let profiled = String::from_utf8(profiled.gcode).unwrap().replace(
        "; extruder_ams_count = \n",
        "; extruder_ams_count = 1#0|4#0;1#0|4#0\n",
    );
    assert_eq!(String::from_utf8(plain.gcode.clone()).unwrap(), profiled);
    assert!(plain.gcode.windows(3).any(|w| w == b"G1 "));
    assert_eq!(
        session.project().objects()[0]
            .instances()
            .iter()
            .map(|i| i.transform())
            .collect::<Vec<_>>(),
        positions
    );
    let alternate = [files[0], ("upper.stl", &base[..])];
    let mut other = load_session(&alternate, true, true, request).unwrap();
    other.translate_instance(0, 0, [10.0, 0.0, 0.0]).unwrap();
    other.increase_instances(0, 1).unwrap();
    let changed = ares_core::slice_plater_with_profiles(
        &other,
        request,
        false,
        metadata,
        ares_core::SlicerContext::new(0),
    )
    .await
    .unwrap();
    assert_ne!(plain.gcode, changed.gcode);
}

fn assert_auto_drop_on(boxes: &[([f64; 3], [f64; 3])], as_multipart: bool) {
    let expected_z = if as_multipart { [0.0, 4.0] } else { [0.0, 0.0] };
    for (actual, expected) in boxes.iter().zip(expected_z) {
        assert!(
            (actual.0[2] - expected).abs() < 1e-5,
            "{as_multipart}: {boxes:?}"
        );
    }
    if as_multipart {
        assert!((boxes[1].0[0] - boxes[0].0[0] - 14.5).abs() < 1e-5);
        assert!((boxes[1].0[1] - boxes[0].0[1] - 1.5).abs() < 1e-5);
    }
}

fn assert_auto_drop_off(boxes: &[([f64; 3], [f64; 3])], as_multipart: bool) {
    let fixture = if as_multipart {
        YES_FIXTURE
    } else {
        NO_FIXTURE
    };
    assert_matches_fixture(boxes, fixture);
}

fn assert_matches_fixture(boxes: &[([f64; 3], [f64; 3])], fixture: &[u8]) {
    let reference = PlaterSession::load(fixture.to_vec()).unwrap();
    let expected = bounds(reference.project());
    assert_eq!(expected.len(), boxes.len());
    for (part, ((actual_min, actual_max), (expected_min, expected_max))) in
        boxes.iter().zip(&expected).enumerate()
    {
        for axis in 0..3 {
            assert!(
                (actual_min[axis] - expected_min[axis]).abs() < 1e-5
                    && (actual_max[axis] - expected_max[axis]).abs() < 1e-5,
                "part {part} axis {axis}: {boxes:?} vs {expected:?}"
            );
        }
    }
}

type Input<'a> = (&'a str, &'a [u8]);

const YES_FIXTURE: &[u8] = include_bytes!("../../../tests/parity/geometry-auto-drop/yes.3mf");
const NO_FIXTURE: &[u8] = include_bytes!("../../../tests/parity/geometry-auto-drop/no.3mf");
const CATALOG: &str = r#"{"vendors":[{"id":"Acme","index":{"name":"Acme","machine_model_list":[{"name":"A1","sub_path":"model.json"}],"machine_list":[{"sub_path":"machine.json"}],"process_list":[{"sub_path":"process.json"}],"filament_list":[{"sub_path":"filament.json"}]},"files":{"model.json":{"name":"A1","nozzle_diameter":"0.4"},"machine.json":{"type":"machine","name":"A1","from":"system","instantiation":"true","printer_model":"A1","printer_variant":"0.4","nozzle_diameter":[0.4],"printable_area":["0x0","256x0","256x256","0x256"]},"process.json":{"type":"process","name":"Standard","from":"system","instantiation":"true","layer_height":"0.2"},"filament.json":{"type":"filament","name":"PLA","from":"system","instantiation":"true","filament_diameter":[1.75]}}}],"imports":[]}"#;
const SELECTION: &str = r#"{"machine":"A1","process":"Standard","filaments":["PLA"]}"#;

fn load_default_session(
    files: &[Input<'_>],
    merge_files: bool,
    auto_drop: bool,
) -> Result<PlaterSession, SliceError> {
    let overrides = ConfigOverrides::default();
    load_session(
        files,
        merge_files,
        auto_drop,
        ProfileSliceRequest {
            filename: "base.stl",
            catalog_json: CATALOG,
            selection_json: SELECTION,
            plate: Some(1),
            overrides: &overrides,
            placement: Placement::Center,
        },
    )
}

fn load_session<'a>(
    files: &[Input<'_>],
    merge_files: bool,
    auto_drop: bool,
    request: ProfileSliceRequest<'a>,
) -> Result<PlaterSession, SliceError> {
    let mut session = PlaterSession::load_empty_with_profiles(request)?;
    let loaded = files
        .iter()
        .map(|(name, bytes)| {
            read_model_file(name, bytes).map(|loaded| (loaded, ModelFileDecisions::default()))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let prepared = session.prepare_geometry_files(loaded, merge_files, auto_drop)?;
    let answers = vec![false; prepared.questions().len()];
    session.add_geometry_files(prepared, answers)?;
    Ok(session)
}

fn part(scale: [f32; 3], offset: [f32; 3]) -> Vec<u8> {
    let mut bytes = include_bytes!("../../../tests/parity/cube10.stl").to_vec();
    for facet in (84..bytes.len()).step_by(50) {
        for vertex in (facet + 12..facet + 48).step_by(12) {
            for axis in 0..3 {
                let at = vertex + axis * 4;
                let value = f32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
                bytes[at..at + 4]
                    .copy_from_slice(&(value * scale[axis] + offset[axis]).to_le_bytes());
            }
        }
    }
    bytes
}

fn bounds(project: &Project) -> Vec<([f64; 3], [f64; 3])> {
    project
        .objects()
        .iter()
        .flat_map(|object| {
            object.volumes().iter().map(move |volume| {
                let mut min = [f64::INFINITY; 3];
                let mut max = [f64::NEG_INFINITY; 3];
                for point in volume.mesh().vertices() {
                    let point = object.instances()[0]
                        .transform()
                        .transform_point(volume.transform().transform_point(*point));
                    let position = [point.x, point.y, point.z];
                    min = std::array::from_fn(|axis| min[axis].min(position[axis]));
                    max = std::array::from_fn(|axis| max[axis].max(position[axis]));
                }
                (min, max)
            })
        })
        .collect()
}

#[test]
fn four_choices_keep_all_parts_and_apply_the_requested_ground_policy() {
    let base = part([0.8, 0.3, 0.2], [0.0, 0.0, 3.0]);
    let upper = part([0.3, 0.8, 0.2], [12.0, 4.0, 7.0]);
    let files = [("base.stl", &base[..]), ("upper.stl", &upper[..])];
    for as_multipart in [true, false] {
        for auto_drop in [true, false] {
            let session = load_default_session(&files, as_multipart, auto_drop).unwrap();
            let project = session.project();
            assert_eq!(project.objects().len(), if as_multipart { 1 } else { 2 });
            let volumes: Vec<_> = project.objects().iter().flat_map(|o| o.volumes()).collect();
            assert_eq!(
                volumes.iter().map(|v| v.name()).collect::<Vec<_>>(),
                ["base.stl", "upper.stl"]
            );
            assert!(volumes.iter().all(|v| v.mesh().triangles().len() == 12));
            let boxes = bounds(project);
            assert_eq!(boxes.len(), 2);
            assert!((boxes[0].1[0] - boxes[0].0[0] - 8.0).abs() < 1e-5);
            if auto_drop {
                assert_auto_drop_on(&boxes, as_multipart);
            } else {
                assert_auto_drop_off(&boxes, as_multipart);
            }
        }
    }
}

#[test]
fn no_drop_lifts_negative_parts_together_before_splitting() {
    let base = part([0.8, 0.3, 0.2], [0.0, 0.0, -2.0]);
    let upper = part([0.3, 0.8, 0.2], [12.0, 4.0, 2.0]);
    let files = [("base.stl", &base[..]), ("upper.stl", &upper[..])];
    let session = load_default_session(&files, false, false).unwrap();
    let boxes = bounds(session.project());
    assert_eq!(boxes[0].0[2], 0.0);
    assert_eq!(boxes[1].0[2], 4.0);
    assert!(
        session
            .project()
            .objects()
            .iter()
            .all(|o| !o.instances()[0].auto_drop())
    );
}

#[test]
fn malformed_later_input_cannot_replace_the_loaded_session() {
    let bytes = part([0.8, 0.3, 0.2], [0.0; 3]);
    let files = [("base.stl", &bytes[..]), ("upper.stl", &bytes[..])];
    let session = load_default_session(&files, true, true).unwrap();
    let invalid = [files[0], ("broken.stl", &b"not an STL"[..])];
    assert!(load_default_session(&invalid, true, true).is_err());
    assert_eq!(session.project().objects()[0].volumes().len(), 2);
}
