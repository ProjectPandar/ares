use std::io::{Cursor, Read};

use ares_core::{
    ConfigOverrides, LoadSettingsRequest, PaintChannel, SliceError, export_3mf, load_project,
};

const BASE: &[u8] = include_bytes!("../../../tests/parity/fix-model/damaged-painted.3mf");

const MODEL: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<model unit="millimeter" xml:lang="en-US" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02">
 <resources>
  <object id="1" type="model">
   <mesh>
    <vertices>
     <vertex x="0" y="0" z="0"/>
     <vertex x="10" y="0" z="0"/>
     <vertex x="0" y="10" z="0"/>
     <vertex x="0" y="0" z="10"/>
    </vertices>
    <triangles>
     <triangle v1="0" v2="2" v3="1" paint_supports="4" paint_seam="8" paint_color="0C" paint_fuzzy_skin="4" face_property="custom-property"/>
     <triangle v1="0" v2="1" v3="3"/>
    </triangles>
   </mesh>
  </object>
  <object id="2" type="model">
   <components>
    <component objectid="1" transform="1 0 0 0 1 0 0 0 1 0 0 0"/>
   </components>
  </object>
  <object id="3" type="model">
   <mesh>
    <vertices>
     <vertex x="0" y="0" z="0"/>
     <vertex x="1" y="0" z="0"/>
    </vertices>
    <triangles>
     <triangle v1="0" v2="1" v3="0"/>
    </triangles>
    <vertices>
     <vertex x="0" y="1" z="0"/>
     <vertex x="0" y="0" z="1"/>
     <vertex x="1" y="1" z="1"/>
    </vertices>
    <triangles>
     <triangle v1="2" v2="3" v3="4"/>
    </triangles>
   </mesh>
  </object>
 </resources>
 <build>
  <item objectid="1" transform="1 0 0 0 1 0 0 0 1 0 0 0" printable="1"/>
  <item objectid="3" transform="1 0 0 0 1 0 0 0 1 50 0 0" printable="1"/>
 </build>
</model>
"#;

fn archive_with_model(model: &str) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(Cursor::new(BASE)).unwrap();
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        if entry.name() == "3D/3dmodel.model" {
            writer
                .start_file("3D/3dmodel.model", zip::write::SimpleFileOptions::default())
                .unwrap();
            std::io::Write::write_all(&mut writer, model.as_bytes()).unwrap();
        } else {
            let mut bytes = Vec::new();
            entry.read_to_end(&mut bytes).unwrap();
            writer
                .start_file(entry.name(), zip::write::SimpleFileOptions::default())
                .unwrap();
            std::io::Write::write_all(&mut writer, &bytes).unwrap();
        }
    }
    writer.finish().unwrap().into_inner()
}

#[test]
fn mesh_elements_on_supported_parents_attach_all_geometry_and_paint() {
    let project = load_project(archive_with_model(MODEL)).unwrap();
    let first = project
        .objects()
        .iter()
        .find(|object| object.id() == 1)
        .unwrap();
    assert_eq!(first.volumes().len(), 1);
    let volume = &first.volumes()[0];
    let mesh = volume.mesh();
    assert_eq!(mesh.vertices().len(), 4);
    assert_eq!(mesh.triangles(), &[[0, 2, 1], [0, 1, 3]]);
    assert_eq!(
        volume.painted_triangle_strings(PaintChannel::Support),
        vec!["4", ""]
    );
    assert_eq!(
        volume.painted_triangle_strings(PaintChannel::Seam),
        vec!["8", ""]
    );
    assert_eq!(
        volume.painted_triangle_strings(PaintChannel::Color),
        vec!["0C", ""]
    );
    assert_eq!(
        volume.painted_triangle_strings(PaintChannel::Fuzzy),
        vec!["4", ""]
    );
    assert_eq!(
        mesh.face_properties(),
        &[Box::<str>::from("custom-property"), Box::<str>::from("")]
    );

    let component = project.objects().iter().find(|object| object.id() == 2);
    assert!(component.is_none_or(|component| component.volumes().is_empty()));

    let second = project
        .objects()
        .iter()
        .find(|object| object.id() == 3)
        .unwrap();
    assert_eq!(second.volumes().len(), 1);
    let mesh = second.volumes()[0].mesh();
    assert_eq!(mesh.vertices().len(), 5);
    assert_eq!(mesh.triangles(), &[[0, 1, 0], [2, 3, 4]]);
}

/// Relief layers (`bbs_3mf.cpp:7800-7812`) have no field yet: an export must fail instead of
/// dropping their painting.
#[test]
fn an_export_with_relief_painting_is_refused() {
    let export = |model: &str| -> Result<Vec<u8>, SliceError> {
        export_3mf(
            &archive_with_model(model),
            "model.3mf",
            LoadSettingsRequest {
                loaded_sources: None,
                settings: &[],
                filaments: &[],
                overrides: &ConfigOverrides::default(),
            },
        )
    };
    let relief = MODEL.replace(
        r#"face_property="custom-property""#,
        r#"paint_texture_0="4""#,
    );
    export(MODEL).unwrap();
    assert!(export(&relief).is_err());
}
