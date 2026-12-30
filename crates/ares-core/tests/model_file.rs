use ares_core::{
    ModelFileDecisions, ModelFileFormat, ModelUnitHint, ModelUnitScale, ProjectVolumeType,
    finish_model_file, read_model_file,
};

const CUBE10: &[u8] =
    include_bytes!("../../../tests/parity/cli-explicit-machine-limits/cube10.stl");
const INCH2: &[u8] = include_bytes!("../../ares-cli/tests/orca_parity/fixtures/inch2.amf");

fn amf(objects: &[(&str, &str, &str)]) -> String {
    let mut xml = String::from("<?xml version=\"1.0\"?><amf unit=\"millimeter\">");
    for (index, (name, vertices, triangles)) in objects.iter().enumerate() {
        xml.push_str(&format!(
            "<object id=\"{}\"><metadata type=\"name\">{}</metadata><mesh><vertices>{}</vertices><volume>{}</volume></mesh></object>",
            index + 1,
            name,
            vertices,
            triangles
        ));
    }
    xml.push_str("</amf>");
    xml
}

fn cube_vertices(x: f32, y: f32, z: f32, size: f32) -> String {
    let mut out = String::new();
    for dz in [0.0, size] {
        for (dx, dy) in [(0.0, 0.0), (size, 0.0), (size, size), (0.0, size)] {
            out.push_str(&format!(
                "<vertex><coordinates><x>{}</x><y>{}</y><z>{}</z></coordinates></vertex>",
                x + dx,
                y + dy,
                z + dz
            ));
        }
    }
    out
}

const CUBE_TRIS: &str = concat!(
    "<triangle><v1>0</v1><v2>2</v2><v3>1</v3></triangle>",
    "<triangle><v1>0</v1><v2>3</v2><v3>2</v3></triangle>",
    "<triangle><v1>4</v1><v2>5</v2><v3>6</v3></triangle>",
    "<triangle><v1>4</v1><v2>6</v2><v3>7</v3></triangle>",
    "<triangle><v1>0</v1><v2>1</v2><v3>5</v3></triangle>",
    "<triangle><v1>0</v1><v2>5</v2><v3>4</v3></triangle>",
    "<triangle><v1>1</v1><v2>2</v2><v3>6</v3></triangle>",
    "<triangle><v1>1</v1><v2>6</v2><v3>5</v3></triangle>",
    "<triangle><v1>2</v1><v2>3</v2><v3>7</v3></triangle>",
    "<triangle><v1>2</v1><v2>7</v2><v3>6</v3></triangle>",
    "<triangle><v1>3</v1><v2>0</v2><v3>4</v3></triangle>",
    "<triangle><v1>3</v1><v2>4</v2><v3>7</v3></triangle>"
);

#[test]
fn unknown_extension_and_empty_files_use_native_errors() {
    let error = read_model_file("cube.txt", CUBE10).unwrap_err().to_string();
    assert_eq!(
        error,
        "Unknown file format: input file must have .stl, .obj, or .amf(.xml) extension."
    );
    for name in ["cube.stl", "cube.oltp", "cube.amf", "cube.drc"] {
        let error = read_model_file(name, b"").unwrap_err().to_string();
        assert_eq!(error, "Loading of a model file failed.", "{name}");
    }
    let error = read_model_file("empty.obj", b"").unwrap_err().to_string();
    assert_eq!(error, "This OBJ file couldn't be read because it's empty.");
}

#[test]
fn stl_read_reports_name_and_finish_places_on_bed() {
    let loaded = read_model_file("dir/cube10.stl", CUBE10).unwrap();
    let info = loaded.info();
    assert_eq!(info.format, ModelFileFormat::Stl);
    assert_eq!(info.object_names, vec!["cube10.stl"]);
    assert!(!info.use_inches);
    assert_eq!(info.zero_volume_removed, 0);
    assert_eq!(info.unit_hint, None);
    assert!(!info.multipart);
    assert!(!info.colors_dropped);
    assert!(!info.must_not_center);

    let project =
        finish_model_file(loaded, ModelFileDecisions::default(), 0.0, [110.0, 110.0]).unwrap();
    let object = &project.objects()[0];
    assert_eq!(object.name(), "cube10.stl");
    let instance = object.instances()[0].transform().to_column_major();
    assert!((instance[12] - 110.0).abs() < 1e-9);
    assert!((instance[13] - 110.0).abs() < 1e-9);
    assert!((instance[14] - 5.0).abs() < 1e-9);
}

#[test]
fn stl_preferred_orientation_rotates_around_z() {
    let loaded = read_model_file("cube10.stl", CUBE10).unwrap();
    let project =
        finish_model_file(loaded, ModelFileDecisions::default(), 90.0, [0.0, 0.0]).unwrap();
    let object = &project.objects()[0];
    let matrix = object.volumes()[0].transform().to_column_major();
    assert!(matrix[0].abs() < 1e-9);
    assert!((matrix[1] - 1.0).abs() < 1e-9);
}

#[test]
fn obj_colors_are_dropped_but_geometry_loads() {
    let obj = b"v 0 0 0 1 0 0\nv 10 0 0 0 1 0\nv 0 10 0 0 0 1\nv 0 0 10 1 1 0\nf 1 3 2\nf 1 2 4\nf 1 4 3\nf 2 3 4\n";
    let loaded = read_model_file("colored.obj", obj).unwrap();
    assert_eq!(loaded.info().format, ModelFileFormat::Obj);
    assert!(loaded.info().colors_dropped);
    assert_eq!(loaded.info().object_names, vec!["colored.obj"]);
    let project =
        finish_model_file(loaded, ModelFileDecisions::default(), 0.0, [100.0, 100.0]).unwrap();
    assert_eq!(project.objects()[0].volumes().len(), 1);
    assert_eq!(
        project.objects()[0].volumes()[0].volume_type(),
        ProjectVolumeType::ModelPart
    );
}

#[test]
fn amf_zero_volume_objects_are_removed_and_named() {
    let flat = cube_vertices(0.0, 0.0, 0.0, 10.0);
    let flat_tris = concat!(
        "<triangle><v1>0</v1><v2>1</v2><v3>2</v3></triangle>",
        "<triangle><v1>0</v1><v2>2</v2><v3>3</v3></triangle>"
    );
    let xml = amf(&[
        ("solid", &cube_vertices(0.0, 0.0, 0.0, 10.0), CUBE_TRIS),
        ("flat", &flat, flat_tris),
    ]);
    let loaded = read_model_file("two.amf", xml.as_bytes()).unwrap();
    assert_eq!(loaded.info().format, ModelFileFormat::Amf);
    assert_eq!(loaded.info().zero_volume_removed, 1);
    assert_eq!(loaded.info().object_names, vec!["solid"]);
    assert!(loaded.info().must_not_center);
}

#[test]
fn amf_multipart_merges_only_when_requested() {
    let mut xml = amf(&[("a", &cube_vertices(0.0, 0.0, 0.0, 10.0), CUBE_TRIS)]);
    xml = xml.replace(
        "</amf>",
        "<constellation id=\"2\"><instance objectid=\"1\"><deltax>0</deltax></instance><instance objectid=\"1\"><deltaz>30</deltaz></instance></constellation></amf>",
    );
    let loaded = read_model_file("multi.amf", xml.as_bytes()).unwrap();
    assert!(loaded.info().multipart);
    let separate = finish_model_file(
        loaded.clone(),
        ModelFileDecisions::default(),
        0.0,
        [100.0, 100.0],
    )
    .unwrap();
    assert_eq!(separate.objects().len(), 2);
    let merged = finish_model_file(
        loaded,
        ModelFileDecisions {
            merge_multipart: true,
            ..Default::default()
        },
        0.0,
        [100.0, 100.0],
    )
    .unwrap();
    assert_eq!(merged.objects().len(), 1);
    assert_eq!(merged.objects()[0].volumes().len(), 2);
    assert_eq!(merged.objects()[0].name(), "multi");
    // The constellation clone carries the default extruder of `Model::add_object`;
    // `convert_multipart_object` copies it onto the clone's merged part.
    assert_eq!(merged.objects()[0].volumes()[0].filament(), None);
    assert_eq!(merged.objects()[0].volumes()[1].filament(), Some(1));
}

#[test]
fn amf_inch_objects_scale_and_report_hints() {
    let loaded = read_model_file("inch2.amf", INCH2).unwrap();
    assert_eq!(loaded.info().format, ModelFileFormat::Amf);
    assert!(loaded.info().use_inches);
    assert_eq!(loaded.info().unit_hint, None);
    assert_eq!(loaded.info().object_names, vec!["Cube A", "Cube B"]);
    let project =
        finish_model_file(loaded, ModelFileDecisions::default(), 0.0, [100.0, 100.0]).unwrap();
    assert_eq!(project.objects().len(), 2);
    assert_eq!(
        project.objects()[0].volumes()[0].mesh().triangles().len(),
        12
    );
}

#[test]
fn tiny_amf_reports_meter_hint_and_scale_decision() {
    let xml = amf(&[("tiny", &cube_vertices(0.0, 0.0, 0.0, 0.1), CUBE_TRIS)]);
    let loaded = read_model_file("tiny.amf", xml.as_bytes()).unwrap();
    assert_eq!(loaded.info().unit_hint, Some(ModelUnitHint::Meters));
    let kept = finish_model_file(
        loaded.clone(),
        ModelFileDecisions::default(),
        0.0,
        [100.0, 100.0],
    )
    .unwrap();
    let kept_size = volume_size(&kept.objects()[0].volumes()[0]);
    let scaled = finish_model_file(
        loaded,
        ModelFileDecisions {
            unit_scale: Some(ModelUnitScale::Meters),
            ..Default::default()
        },
        0.0,
        [100.0, 100.0],
    )
    .unwrap();
    let scaled_size = volume_size(&scaled.objects()[0].volumes()[0]);
    assert!((scaled_size / kept_size - 1000.0).abs() < 1e-3);
}

fn volume_size(volume: &ares_core::ProjectVolume) -> f64 {
    let transform = volume.transform().to_column_major();
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];
    for vertex in volume.mesh().vertices() {
        let x = transform[0] * vertex.x
            + transform[4] * vertex.y
            + transform[8] * vertex.z
            + transform[12];
        let y = transform[1] * vertex.x
            + transform[5] * vertex.y
            + transform[9] * vertex.z
            + transform[13];
        let z = transform[2] * vertex.x
            + transform[6] * vertex.y
            + transform[10] * vertex.z
            + transform[14];
        for (axis, value) in [x, y, z].into_iter().enumerate() {
            min[axis] = min[axis].min(value);
            max[axis] = max[axis].max(value);
        }
    }
    max[0] - min[0]
}

#[test]
fn amf_unplaced_object_before_a_constellation_is_multipart() {
    let mut xml = amf(&[
        ("first", &cube_vertices(0.0, 0.0, 0.0, 10.0), CUBE_TRIS),
        ("second", &cube_vertices(0.0, 0.0, 0.0, 10.0), CUBE_TRIS),
    ]);
    xml = xml.replace(
        "</amf>",
        "<constellation id=\"1\"><instance objectid=\"2\"><deltaz>10</deltaz></instance></constellation></amf>",
    );
    let loaded = read_model_file("unplaced-first.amf", xml.as_bytes()).unwrap();
    assert!(loaded.info().multipart);
}

#[test]
fn amf_unplaced_object_shares_zero_min_z_with_a_placed_object() {
    let mut xml = amf(&[
        ("first", &cube_vertices(0.0, 0.0, 0.0, 10.0), CUBE_TRIS),
        ("second", &cube_vertices(0.0, 0.0, 0.0, 10.0), CUBE_TRIS),
    ]);
    xml = xml.replace(
        "</amf>",
        "<constellation id=\"1\"><instance objectid=\"2\"><deltaz>0</deltaz></instance></constellation></amf>",
    );
    let loaded = read_model_file("unplaced-zero.amf", xml.as_bytes()).unwrap();
    assert!(!loaded.info().multipart);
}
