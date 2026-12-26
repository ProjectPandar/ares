use std::collections::HashMap;

use ares_core::{
    CadImportOptions, GenerationMetadata, InputFormat, PlaterSession, ProjectVolume, SliceError,
    SliceOptions, SlicerContext, load_model, load_project, load_step_model, load_step_project,
    slice, slice_project, step_triangle_count,
};

const UTF8_NAMES: &[u8] = include_bytes!("fixtures/cad/step/utf8_part_names.step");
const SECURITY_CLASS: &[u8] = include_bytes!("fixtures/cad/step/security_classification.step");
const CONE_TILTED: &[u8] = include_bytes!("fixtures/cad/step/cone_tilted_seam_pcurve.step");
const SURFACE_SET: &[u8] = include_bytes!("fixtures/cad/step/surface_model_geometric_set.step");
const BEAR_AP242: &[u8] = include_bytes!("fixtures/cad/step/bear.step");

fn quantize(p: [f64; 3]) -> [i64; 3] {
    [
        (p[0] * 1e4).round() as i64,
        (p[1] * 1e4).round() as i64,
        (p[2] * 1e4).round() as i64,
    ]
}

fn open_and_non_manifold_edges(volume: &ProjectVolume) -> (usize, usize) {
    let mesh = volume.mesh();
    let verts = mesh.vertices();
    let mut counts: HashMap<([i64; 3], [i64; 3]), usize> = HashMap::new();
    for &[i0, i1, i2] in mesh.triangles() {
        let pts = [verts[i0 as usize], verts[i1 as usize], verts[i2 as usize]];
        for e in 0..3 {
            let a = quantize([pts[e].x, pts[e].y, pts[e].z]);
            let b = quantize([pts[(e + 1) % 3].x, pts[(e + 1) % 3].y, pts[(e + 1) % 3].z]);
            let key = if a <= b { (a, b) } else { (b, a) };
            *counts.entry(key).or_insert(0) += 1;
        }
    }
    let open = counts.values().filter(|&&c| c == 1).count();
    let non_manifold = counts.values().filter(|&&c| c > 2).count();
    (open, non_manifold)
}

fn volume_size(volume: &ProjectVolume) -> [f64; 3] {
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];
    for v in volume.mesh().vertices() {
        let p = [v.x, v.y, v.z];
        for axis in 0..3 {
            min[axis] = min[axis].min(p[axis]);
            max[axis] = max[axis].max(p[axis]);
        }
    }
    std::array::from_fn(|axis| max[axis] - min[axis])
}

#[test]
fn detects_step_with_and_without_utf8_bom() {
    assert_eq!(InputFormat::detect(UTF8_NAMES), InputFormat::Step);
    let with_bom = [b"\xEF\xBB\xBF  \n".as_slice(), SECURITY_CLASS].concat();
    assert_eq!(InputFormat::detect(&with_bom), InputFormat::Step);
}

/// Mirrors `OrcaSlicer/tests/libslic3r/test_step.cpp:42-55`.
#[test]
fn step_utf8_part_names_survive_import_in_source_order() {
    let project = load_step_project(
        UTF8_NAMES,
        "utf8_part_names.step",
        CadImportOptions::default(),
    )
    .expect("load utf8_part_names.step");
    assert_eq!(project.objects().len(), 1);
    let volumes = project.objects()[0].volumes();
    assert_eq!(volumes.len(), 3);
    assert_eq!(volumes[0].name(), "pi\u{00E8}ce");
    assert_eq!(volumes[1].name(), "Geh\u{00E4}use");
    assert_eq!(volumes[2].name(), "bracket");
    for volume in volumes {
        assert_eq!(volume.mesh().triangles().len(), 12);
        assert_eq!(open_and_non_manifold_edges(volume), (0, 0));
    }
    assert_eq!(
        step_triangle_count(UTF8_NAMES, CadImportOptions::default()).unwrap(),
        36
    );
}

/// Mirrors `OrcaSlicer/tests/libslic3r/test_step.cpp:57-69`.
#[test]
fn step_security_classification_faceted_brep_imports_exact_tetrahedron() {
    let project = load_step_project(
        SECURITY_CLASS,
        "security_classification.step",
        CadImportOptions::default(),
    )
    .expect("load security_classification.step");
    assert_eq!(project.objects().len(), 1);
    let volumes = project.objects()[0].volumes();
    assert_eq!(volumes.len(), 1);
    assert_eq!(volumes[0].name(), "tetrahedron");
    assert_eq!(volumes[0].mesh().triangles().len(), 4);
    assert_eq!(open_and_non_manifold_edges(&volumes[0]), (0, 0));
    let size = volume_size(&volumes[0]);
    for dim in size {
        assert!((dim - 10.0).abs() < 1e-4, "expected 10mm, got {dim}");
    }
}

/// Mirrors `OrcaSlicer/tests/libslic3r/test_step.cpp:72-86`.
#[test]
fn step_cone_tilted_seam_imports_watertight() {
    let project = load_step_project(
        CONE_TILTED,
        "cone_tilted_seam_pcurve.step",
        CadImportOptions::default(),
    )
    .expect("load cone_tilted_seam_pcurve.step");
    assert_eq!(project.objects().len(), 1);
    let volumes = project.objects()[0].volumes();
    assert_eq!(volumes.len(), 1);
    assert!(!volumes[0].mesh().triangles().is_empty());
    assert_eq!(open_and_non_manifold_edges(&volumes[0]), (0, 0));
    let size = volume_size(&volumes[0]);
    assert!((size[0] - 72.8).abs() < 0.05, "dx={}", size[0]);
    assert!((size[1] - 72.8).abs() < 0.05, "dy={}", size[1]);
    assert!((size[2] - 25.0).abs() < 0.01, "dz={}", size[2]);
}

/// Mirrors `OrcaSlicer/tests/libslic3r/test_step.cpp:90-106`.
#[test]
fn step_surface_model_geometric_set_imports_with_and_without_split() {
    for split_compound in [false, true] {
        let options = CadImportOptions {
            split_compound,
            ..CadImportOptions::default()
        };
        let project = load_step_project(SURFACE_SET, "surface_model_geometric_set.step", options)
            .expect("load surface_model_geometric_set.step");
        assert_eq!(project.objects().len(), 1);
        let volumes = project.objects()[0].volumes();
        assert_eq!(volumes.len(), 1);
        assert!(volumes[0].mesh().triangles().len() >= 4);
    }
}

#[test]
fn step_bear_ap242_nurbs_imports_watertight() {
    let project = load_step_project(BEAR_AP242, "bear.step", CadImportOptions::default())
        .expect("load bear.step");
    assert_eq!(project.objects().len(), 1);
    let volumes = project.objects()[0].volumes();
    assert_eq!(volumes.len(), 1);
    assert_eq!(volumes[0].name(), "Part 1");
    assert!(volumes[0].mesh().triangles().len() > 100);
    assert_eq!(open_and_non_manifold_edges(&volumes[0]), (0, 0));
}

#[test]
fn step_inch_unit_scales_to_millimeters() {
    let text = std::str::from_utf8(SECURITY_CLASS).unwrap();
    let inch = text.replace(
        "#13=(LENGTH_UNIT()NAMED_UNIT(*)SI_UNIT(.MILLI.,.METRE.));",
        "#130=(LENGTH_UNIT()NAMED_UNIT(*)SI_UNIT(.MILLI.,.METRE.));\n#131=LENGTH_MEASURE_WITH_UNIT(LENGTH_MEASURE(25.4),#130);\n#132=DIMENSIONAL_EXPONENTS(1.,0.,0.,0.,0.,0.,0.);\n#13=(CONVERSION_BASED_UNIT('INCH',#131)LENGTH_UNIT()NAMED_UNIT(#132));",
    );
    let project = load_step_project(inch.as_bytes(), "inch.step", CadImportOptions::default())
        .expect("load inch STEP");
    let volume = &project.objects()[0].volumes()[0];
    assert_eq!(volume.mesh().triangles().len(), 4);
    assert_eq!(open_and_non_manifold_edges(volume), (0, 0));
    for dim in volume_size(volume) {
        assert!((dim - 254.0).abs() < 1e-3, "expected 254mm, got {dim}");
    }
}

#[test]
fn step_rejects_invalid_deflections_and_malformed_or_empty_inputs() {
    for bad in [
        CadImportOptions {
            linear_deflection: 0.0,
            ..CadImportOptions::default()
        },
        CadImportOptions {
            linear_deflection: f64::NAN,
            ..CadImportOptions::default()
        },
        CadImportOptions {
            angle_deflection: -0.1,
            ..CadImportOptions::default()
        },
    ] {
        assert!(matches!(
            load_step_project(SECURITY_CLASS, "bad.step", bad),
            Err(SliceError::InvalidInput(_))
        ));
    }
    assert!(matches!(
        load_step_project(b"", "empty.step", CadImportOptions::default()),
        Err(SliceError::EmptyInput)
    ));
    assert!(matches!(
        load_step_project(
            b"ISO-10303-21;\nGARBAGE",
            "bad.step",
            CadImportOptions::default()
        ),
        Err(SliceError::InvalidInput(_))
    ));
    let empty_data = b"ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\nFILE_NAME('empty','2026-01-01T00:00:00',(''),(''),'','','');\nFILE_SCHEMA(('AUTOMOTIVE_DESIGN'));\nENDSEC;\nDATA;\nENDSEC;\nEND-ISO-10303-21;\n";
    assert!(matches!(
        load_step_project(empty_data, "empty_data.step", CadImportOptions::default()),
        Err(SliceError::InvalidInput(_))
    ));
}

#[tokio::test]
async fn step_slices_end_to_end_via_model_project_plater_and_slice() {
    let model = load_model(UTF8_NAMES).expect("load_model auto-dispatches STEP");
    assert_eq!(model.format(), InputFormat::Step);
    assert_eq!(model.triangles().len(), 36);

    let explicit = load_step_model(SECURITY_CLASS, CadImportOptions::default()).unwrap();
    assert_eq!(explicit.triangles().len(), 4);

    let project = load_project(UTF8_NAMES).expect("load_project auto-dispatches STEP");
    assert_eq!(project.objects().len(), 1);
    assert_eq!(project.objects()[0].volumes().len(), 3);

    let session = PlaterSession::load(UTF8_NAMES.to_vec()).expect("PlaterSession::load STEP");
    assert_eq!(session.project().objects()[0].volumes().len(), 3);

    let gcode = slice(UTF8_NAMES, SliceOptions::default())
        .await
        .expect("slice STEP bytes");
    let gcode_text = String::from_utf8_lossy(&gcode);
    assert!(
        gcode_text.contains("G1 "),
        "expected extrusion moves in G-code"
    );

    let project_gcode = slice_project(
        UTF8_NAMES,
        GenerationMetadata::default(),
        SlicerContext::new(0),
    )
    .await
    .expect("slice_project STEP bytes");
    assert!(!project_gcode.is_empty());
}

fn trimmed_surface_step(name: &str, surface_def: &str, v_span: &str) -> String {
    format!(
        "ISO-10303-21;\n\
         HEADER;\n\
         FILE_DESCRIPTION(('trimmed'),'2;1');\n\
         FILE_NAME('{name}.step','2026-01-01T00:00:00',(''),(''),'','','');\n\
         FILE_SCHEMA(('AUTOMOTIVE_DESIGN'));\n\
         ENDSEC;\n\
         DATA;\n\
         #1 = APPLICATION_PROTOCOL_DEFINITION('international standard','automotive_design',2000,#2);\n\
         #2 = APPLICATION_CONTEXT('core data for automotive mechanical design processes');\n\
         #3 = PRODUCT('{name}','{name}','',(#4));\n\
         #4 = PRODUCT_CONTEXT('',#2,'mechanical');\n\
         #5 = PRODUCT_DEFINITION_FORMATION('','',#3);\n\
         #6 = PRODUCT_DEFINITION('design','',#5,#7);\n\
         #7 = PRODUCT_DEFINITION_CONTEXT('part definition',#2,'design');\n\
         #8 = PRODUCT_DEFINITION_SHAPE('','',#6);\n\
         #9 = GEOMETRICALLY_BOUNDED_SURFACE_SHAPE_REPRESENTATION('',(#10,#40),#15);\n\
         #10 = AXIS2_PLACEMENT_3D('',#11,#12,#13);\n\
         #11 = CARTESIAN_POINT('',(0.,0.,0.));\n\
         #12 = DIRECTION('',(0.,0.,1.));\n\
         #13 = DIRECTION('',(1.,0.,0.));\n\
         #14 = SHAPE_DEFINITION_REPRESENTATION(#8,#9);\n\
         #15 = ( GEOMETRIC_REPRESENTATION_CONTEXT(3) GLOBAL_UNCERTAINTY_ASSIGNED_CONTEXT((#25)) GLOBAL_UNIT_ASSIGNED_CONTEXT((#20,#21,#23)) REPRESENTATION_CONTEXT('','3D') );\n\
         #20 = ( LENGTH_UNIT() NAMED_UNIT(*) SI_UNIT(.MILLI.,.METRE.) );\n\
         #21 = ( NAMED_UNIT(*) PLANE_ANGLE_UNIT() SI_UNIT($,.RADIAN.) );\n\
         #23 = ( NAMED_UNIT(*) SI_UNIT($,.STERADIAN.) SOLID_ANGLE_UNIT() );\n\
         #25 = UNCERTAINTY_MEASURE_WITH_UNIT(LENGTH_MEASURE(1.E-07),#20,'distance_accuracy_value','');\n\
         #30 = {surface_def};\n\
         #31 = RECTANGULAR_TRIMMED_SURFACE('',#30,0.,6.283185307179586,{v_span},.T.,.T.);\n\
         #40 = GEOMETRIC_SET('',(#31));\n\
         ENDSEC;\n\
         END-ISO-10303-21;\n"
    )
}

#[test]
fn step_rectangular_trimmed_cone_and_torus_tessellate_with_expected_bounds() {
    let cone_step = trimmed_surface_step("ConePatch", "CONICAL_SURFACE('',#10,5.,0.25)", "0.,10.");
    let cone = load_step_project(
        cone_step.as_bytes(),
        "cone_patch.step",
        CadImportOptions::default(),
    )
    .expect("load rectangular trimmed cone");
    let cone_vol = &cone.objects()[0].volumes()[0];
    assert!(cone_vol.mesh().triangles().len() >= 16);
    let cone_size = volume_size(cone_vol);
    let expected_diam = 2.0 * (5.0 + 10.0 * 0.25_f64.tan());
    assert!(
        (cone_size[0] - expected_diam).abs() < 0.05,
        "dx={}",
        cone_size[0]
    );
    assert!(
        (cone_size[1] - expected_diam).abs() < 0.05,
        "dy={}",
        cone_size[1]
    );
    assert!((cone_size[2] - 10.0).abs() < 0.01, "dz={}", cone_size[2]);
    assert_eq!(
        step_triangle_count(cone_step.as_bytes(), CadImportOptions::default()).unwrap(),
        cone_vol.mesh().triangles().len()
    );

    let torus_step = trimmed_surface_step(
        "TorusPatch",
        "TOROIDAL_SURFACE('',#10,10.,3.)",
        "0.,6.283185307179586",
    );
    let torus = load_step_project(
        torus_step.as_bytes(),
        "torus_patch.step",
        CadImportOptions::default(),
    )
    .expect("load rectangular trimmed torus");
    let torus_vol = &torus.objects()[0].volumes()[0];
    assert!(torus_vol.mesh().triangles().len() >= 64);
    let torus_size = volume_size(torus_vol);
    assert!((torus_size[0] - 26.0).abs() < 0.05, "dx={}", torus_size[0]);
    assert!((torus_size[1] - 26.0).abs() < 0.05, "dy={}", torus_size[1]);
    assert!((torus_size[2] - 6.0).abs() < 0.05, "dz={}", torus_size[2]);
    assert_eq!(
        step_triangle_count(torus_step.as_bytes(), CadImportOptions::default()).unwrap(),
        torus_vol.mesh().triangles().len()
    );
}

#[test]
fn step_iso10303_latin1_escape_part_names_are_preserved_and_non_utf8_falls_back() {
    let base = std::str::from_utf8(SECURITY_CLASS).unwrap();
    for (escaped, expected) in [
        (r"caf\X2\00E9\X0\", "caf\u{00E9}"),
        (r"Geh\X\E4use", "Geh\u{00E4}use"),
    ] {
        let step = base.replace("tetrahedron", escaped);
        let project = load_step_project(
            step.as_bytes(),
            "latin1_escape.step",
            CadImportOptions::default(),
        )
        .expect("load STEP with ISO-10303-21 Latin-1 escape");
        assert_eq!(project.objects()[0].volumes()[0].name(), expected);
    }

    let mut non_utf8 = Vec::new();
    let mut rest = SECURITY_CLASS;
    let needle = b"tetrahedron";
    while let Some(pos) = rest.windows(needle.len()).position(|w| w == needle) {
        non_utf8.extend_from_slice(&rest[..pos]);
        non_utf8.extend_from_slice(b"\xD6\xD0\xCE\xC4");
        rest = &rest[pos + needle.len()..];
    }
    non_utf8.extend_from_slice(rest);
    let project = load_step_project(&non_utf8, "gbk.step", CadImportOptions::default())
        .expect("load STEP with raw non-UTF-8 bytes");
    assert_eq!(project.objects()[0].volumes()[0].name(), "1");
}
