use ares_wasm::{
    ModelFileHandle, PlaterSession, read_model_file_wasm, scene_from_bytes, scene_from_bytes_named,
};

const ASCII_STL: &[u8] = b"solid pyramid\nfacet normal 0 0 1\nouter loop\nvertex 0 0 0\nvertex 10 0 0\nvertex 0 10 0\nendloop\nendfacet\nfacet normal 0 0 1\nouter loop\nvertex 0 0 0\nvertex 0 10 0\nvertex 0 0 10\nendloop\nendfacet\nfacet normal 0 0 1\nouter loop\nvertex 0 0 0\nvertex 0 0 10\nvertex 10 0 0\nendloop\nendfacet\nfacet normal 0 0 1\nouter loop\nvertex 10 0 0\nvertex 0 0 10\nvertex 0 10 0\nendloop\nendfacet\nendsolid pyramid";
const OBJ: &[u8] = b"v 0 0 0 1 0 0\nv 10 0 0 0 1 0\nv 0 10 0 0 0 1\nv 0 0 10 1 1 0\nf 1 3 2\nf 1 2 4\nf 1 4 3\nf 2 3 4\n";
const AMF: &[u8] = br#"<?xml version="1.0"?><amf unit="millimeter"><object id="1"><metadata type="name">Cube</metadata><mesh><vertices><vertex><coordinates><x>0</x><y>0</y><z>0</z></coordinates></vertex><vertex><coordinates><x>10</x><y>0</y><z>0</z></coordinates></vertex><vertex><coordinates><x>0</x><y>10</y><z>0</z></coordinates></vertex><vertex><coordinates><x>0</x><y>0</y><z>10</z></coordinates></vertex></vertices><volume><triangle><v1>0</v1><v2>1</v2><v3>2</v3></triangle><triangle><v1>0</v1><v2>1</v2><v3>3</v3></triangle><triangle><v1>0</v1><v2>2</v2><v3>3</v3></triangle><triangle><v1>1</v1><v2>2</v2><v3>3</v3></triangle></volume></mesh></object></amf>"#;

fn metadata(scene: &mut ares_wasm::SceneData) -> serde_json::Value {
    serde_json::from_str(&scene.metadata()).unwrap()
}

#[test]
fn named_stl_scene_keeps_old_buffers_and_uses_filename_name() {
    let mut old = scene_from_bytes(ASCII_STL).unwrap();
    let mut named = scene_from_bytes_named("dir/part.stl", ASCII_STL).unwrap();
    let old_meta = metadata(&mut old);
    let named_meta = metadata(&mut named);
    assert_eq!(named_meta["format"], "stl");
    assert_eq!(named_meta["objects"][0]["name"], "part.stl");
    assert_eq!(
        named_meta["objects"][0]["instances"],
        old_meta["objects"][0]["instances"]
    );
    assert_eq!(named.take_positions(), old.take_positions());
    assert_eq!(named.take_indices(), old.take_indices());
}

#[test]
fn named_obj_and_amf_scenes_report_format_and_model_file() {
    let mut obj = scene_from_bytes_named("colored.obj", OBJ).unwrap();
    let obj_meta = metadata(&mut obj);
    assert_eq!(obj_meta["format"], "obj");
    assert_eq!(obj_meta["objects"][0]["name"], "colored.obj");
    assert_eq!(obj_meta["modelFile"]["format"], "obj");
    assert_eq!(obj_meta["modelFile"]["colorsDropped"], true);
    assert!(!obj.take_positions().is_empty());

    let mut amf = scene_from_bytes_named("cube.amf", AMF).unwrap();
    let amf_meta = metadata(&mut amf);
    assert_eq!(amf_meta["format"], "amf");
    assert_eq!(amf_meta["objects"][0]["name"], "Cube");
    assert_eq!(amf_meta["modelFile"]["mustNotCenter"], true);
    assert!(!amf.take_indices().is_empty());
}

#[test]
fn named_unknown_extension_uses_unknown_error() {
    let error = match scene_from_bytes_named("model.txt", ASCII_STL) {
        Ok(_) => panic!("unknown extension accepted"),
        Err(error) => error.to_string(),
    };
    assert_eq!(
        error,
        "Unknown file format: input file must have .stl, .obj, or .amf(.xml) extension."
    );
}

#[test]
fn read_handle_keeps_parsed_value_between_calls() {
    let mut handle: ModelFileHandle =
        read_model_file_wasm(OBJ.to_vec(), "part.obj".into()).unwrap();
    let info: serde_json::Value = serde_json::from_str(&handle.info()).unwrap();
    assert_eq!(info["format"], "obj");
    assert_eq!(info["objectNames"][0], "part.obj");
    assert_eq!(info["colorsDropped"], true);
    let mut scene = handle
        .finish(
            "{\"unitScale\":\"none\",\"mergeMultipart\":false}".into(),
            0.0,
            100.0,
            100.0,
        )
        .unwrap();
    assert_eq!(metadata(&mut scene)["format"], "obj");
    assert!(handle.finish("{}".into(), 0.0, 100.0, 100.0).is_err());
}

#[test]
fn plater_session_from_named_obj_and_amf_loads() {
    for (name, bytes, object) in [("part.obj", OBJ, "part.obj"), ("cube.amf", AMF, "Cube")] {
        let session = PlaterSession::from_bytes(bytes.to_vec(), name.to_owned()).unwrap();
        let mut scene = session.scene().unwrap();
        let meta = metadata(&mut scene);
        assert_eq!(meta["objects"][0]["name"], object);
        assert!(!scene.take_positions().is_empty());
    }
}
