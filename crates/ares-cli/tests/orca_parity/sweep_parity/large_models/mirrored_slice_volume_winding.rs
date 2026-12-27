//! Parity for `PrintObjectSlice.cpp:118-124` (`slice_volume`):
//! `params2.trafo.rotation().determinant() < 0.` uses Eigen's proper-rotation
//! factor (`computeRotationScaling`), so mirrored transforms do not invoke
//! `its_flip_triangles(its)`. On open/non-manifold meshes (`frog_legs.obj`),
//! keeping the unflipped edge orientation preserves loop-repair chaining.

use std::{
    fs,
    io::{Cursor, Write},
};

use super::compare_changed_process_file;
use crate::{
    case_support::sweep_parity::temp_root,
    runner::{OrcaRunner, repo_root},
};

const MIRROR_MAT3: [[f64; 3]; 3] = [
    [0.7986355100472928, 0.5454296418383431, 0.2543380189739574],
    [0.6018150231520483, -0.7238095817598482, -0.3375179510205838],
    [0.0, -0.42261826174069944, 0.9063077870366499],
];

const UNMIRRORED_MAT3: [[f64; 3]; 3] = [
    [-0.7986355100472928, 0.5454296418383431, 0.2543380189739574],
    [
        -0.6018150231520483,
        -0.7238095817598482,
        -0.3375179510205838,
    ],
    [0.0, -0.42261826174069944, 0.9063077870366499],
];

#[test]
fn mirrored_open_mesh_slice_volume_matches_native() {
    run_case("frog-mirrored", "frog_legs.obj", MIRROR_MAT3, 1.0);
}

#[test]
fn unmirrored_open_mesh_control_matches_native() {
    run_case("frog-unmirrored", "frog_legs.obj", UNMIRRORED_MAT3, 1.0);
}

#[test]
fn mirrored_watertight_mesh_control_matches_native() {
    run_case("cube-mirrored", "20mm_cube.obj", MIRROR_MAT3, 2.0);
}

fn run_case(label: &str, obj_name: &str, mat3: [[f64; 3]; 3], z_sink: f64) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root(&format!("mirrored-slice-volume-{label}-"));
    let project = root.join("input.3mf");
    fs::write(&project, build_transformed_obj_3mf(obj_name, mat3, z_sink)).unwrap();
    compare_changed_process_file(
        &runner,
        &root,
        ("BBL", "Bambu Lab X1 Carbon 0.4 nozzle"),
        &[
            ("wall_generator", "classic"),
            ("seam_position", "nearest"),
            ("enable_support", "0"),
            ("wall_loops", "1"),
            ("sparse_infill_density", "0%"),
            ("top_shell_layers", "0"),
            ("bottom_shell_layers", "0"),
            ("enable_arc_fitting", "0"),
            ("brim_type", "no_brim"),
            ("slow_down_for_overhangs", "0"),
            ("resolution", "0"),
            ("slice_closing_radius", "0"),
        ],
        &project,
    );
}

fn build_transformed_obj_3mf(obj_name: &str, mat3: [[f64; 3]; 3], z_sink: f64) -> Vec<u8> {
    let (body_mesh, offset) = load_obj_mesh_xml(obj_name, mat3);
    let [tx, ty, tz] = offset;
    let comp_tf = fmt_3mf_transform(mat3, tx, ty, tz);
    let ms_matrix = fmt_ms_matrix(mat3, tx, ty, tz);
    let item_tz = -z_sink;
    let objects_xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<model unit="millimeter" xml:lang="en-US" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02" xmlns:p="http://schemas.microsoft.com/3dmanufacturing/production/2015/06">
 <resources>
  <object id="1" p:UUID="00010000-0000-4000-8000-000000000001" type="model">
   {body_mesh}
  </object>
 </resources>
</model>
"#
    );
    let root_model_xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<model unit="millimeter" xml:lang="en-US" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02" xmlns:BambuStudio="http://schemas.bambulab.com/package/2021" xmlns:p="http://schemas.microsoft.com/3dmanufacturing/production/2015/06" requiredextensions="p">
 <metadata name="Application">BambuStudio-02.08.01.55</metadata>
 <metadata name="OrcaSlicer">2.5.0</metadata>
 <metadata name="BambuStudio:3mfVersion">1</metadata>
 <resources>
  <object id="2" p:UUID="00030000-0000-4000-8000-000000000002" type="model">
   <components>
    <component p:path="/3D/Objects/body.model" objectid="1" p:UUID="00020000-0000-4000-8000-000000000001" transform="{comp_tf}"/>
   </components>
  </object>
 </resources>
 <build p:UUID="2c7c17d8-22b5-4d84-8835-1976022ea369">
  <item objectid="2" p:UUID="00040000-0000-4000-8000-000000000002" transform="1 0 0 0 1 0 0 0 1 120.0000 105.0000 {item_tz:.4}" printable="1"/>
 </build>
</model>
"#
    );
    let model_settings_xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<config>
  <object id="2" auto_drop="1">
    <metadata key="name" value="body_0"/>
    <metadata key="extruder" value="1"/>
    <part id="1" subtype="normal_part">
      <metadata key="name" value="body"/>
      <metadata key="matrix" value="{ms_matrix}"/>
    </part>
  </object>
  <plate>
    <metadata key="plater_id" value="1"/>
    <metadata key="plater_name" value=""/>
    <metadata key="locked" value="false"/>
    <metadata key="filament_map_mode" value="Auto For Flush"/>
    <metadata key="gcode_file" value=""/>
    <model_instance>
      <metadata key="object_id" value="2"/>
      <metadata key="instance_id" value="0"/>
      <metadata key="identify_id" value="20"/>
    </model_instance>
  </plate>
  <assemble/>
</config>
"#
    );
    let content_types = r#"<?xml version="1.0" encoding="UTF-8"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
 <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
 <Default Extension="model" ContentType="application/vnd.ms-package.3dmanufacturing-3dmodel+xml"/>
 <Default Extension="config" ContentType="text/xml"/>
</Types>
"#;
    let rels = r#"<?xml version="1.0" encoding="UTF-8"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
 <Relationship Target="/3D/3dmodel.model" Id="rel-1" Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"/>
</Relationships>
"#;
    let model_rels = r#"<?xml version="1.0" encoding="UTF-8"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
 <Relationship Target="/3D/Objects/body.model" Id="rel-1" Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"/>
</Relationships>
"#;

    let mut out = Cursor::new(Vec::new());
    {
        let mut writer = zip::ZipWriter::new(&mut out);
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        for (name, body) in [
            ("[Content_Types].xml", content_types),
            ("_rels/.rels", rels),
            ("3D/_rels/3dmodel.model.rels", model_rels),
            ("3D/Objects/body.model", objects_xml.as_str()),
            ("3D/3dmodel.model", root_model_xml.as_str()),
            (
                "Metadata/model_settings.config",
                model_settings_xml.as_str(),
            ),
        ] {
            writer.start_file(name, options).unwrap();
            writer.write_all(body.as_bytes()).unwrap();
        }
        writer.finish().unwrap();
    }
    out.into_inner()
}

fn fmt_3mf_transform(m: [[f64; 3]; 3], tx: f64, ty: f64, tz: f64) -> String {
    format!(
        "{:.6} {:.6} {:.6} {:.6} {:.6} {:.6} {:.6} {:.6} {:.6} {:.4} {:.4} {:.4}",
        m[0][0], m[1][0], m[2][0], m[0][1], m[1][1], m[2][1], m[0][2], m[1][2], m[2][2], tx, ty, tz
    )
}

fn fmt_ms_matrix(m: [[f64; 3]; 3], tx: f64, ty: f64, tz: f64) -> String {
    format!(
        "{:.6} {:.6} {:.6} {:.4} {:.6} {:.6} {:.6} {:.4} {:.6} {:.6} {:.6} {:.4} 0 0 0 1",
        m[0][0], m[0][1], m[0][2], tx, m[1][0], m[1][1], m[1][2], ty, m[2][0], m[2][1], m[2][2], tz
    )
}

fn load_obj_mesh_xml(obj_name: &str, mat3: [[f64; 3]; 3]) -> (String, [f64; 3]) {
    let text = fs::read_to_string(repo_root().join("OrcaSlicer/tests/data").join(obj_name))
        .expect("read test obj");
    let mut verts = Vec::<[f64; 3]>::new();
    let mut tris = Vec::<[usize; 3]>::new();
    for line in text.lines() {
        let mut parts = line.split_whitespace();
        match parts.next() {
            Some("v") => {
                let x = parts.next().unwrap().parse::<f64>().unwrap();
                let y = parts.next().unwrap().parse::<f64>().unwrap();
                let z = parts.next().unwrap().parse::<f64>().unwrap();
                verts.push([x, y, z]);
            }
            Some("f") => {
                let idx = |tok: &str| tok.split('/').next().unwrap().parse::<usize>().unwrap() - 1;
                let a = idx(parts.next().unwrap());
                let b = idx(parts.next().unwrap());
                let c = idx(parts.next().unwrap());
                tris.push([a, b, c]);
            }
            _ => {}
        }
    }
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];
    for &[x, y, z] in &verts {
        let p = [
            mat3[0][0] * x + mat3[0][1] * y + mat3[0][2] * z,
            mat3[1][0] * x + mat3[1][1] * y + mat3[1][2] * z,
            mat3[2][0] * x + mat3[2][1] * y + mat3[2][2] * z,
        ];
        for axis in 0..3 {
            min[axis] = min[axis].min(p[axis]);
            max[axis] = max[axis].max(p[axis]);
        }
    }
    let offset = [-0.5 * (min[0] + max[0]), -0.5 * (min[1] + max[1]), -min[2]];
    let mut xml = String::from("<mesh><vertices>");
    for &[x, y, z] in &verts {
        xml.push_str(&format!("<vertex x=\"{x:.6}\" y=\"{y:.6}\" z=\"{z:.6}\"/>"));
    }
    xml.push_str("</vertices><triangles>");
    for [a, b, c] in tris {
        xml.push_str(&format!("<triangle v1=\"{a}\" v2=\"{b}\" v3=\"{c}\"/>"));
    }
    xml.push_str("</triangles></mesh>");
    (xml, offset)
}
