use ares_core::{
    ConfigOverrides, GenerationMetadata, OrcaFloat, ProjectSettings, SlicerContext,
    gcode_processor::{self, EMoveType},
    slice_project_plate_processed,
};

#[test]
fn processor_plate_mass_records_segment_moments_box_and_layer_totals() {
    let mut settings = ProjectSettings::default();
    settings.filament.gcode.filament_density.0 = vec![OrcaFloat(2.0)];
    let input = ";TYPE:Inner wall\nG90\nM83\nG1 X10 Y0 Z0.2 F1200\nG1 X20 Y0 E1 F1200\nG1 X20 Y10 E1 F1200\n";
    let output = gcode_processor::process_gcode(input, &settings, false, false);
    assert!(
        output
            .result
            .moves
            .iter()
            .any(|m| m.move_type == EMoveType::Extrude)
    );
    let mass = &output.result.plate_mass;
    assert_eq!(mass.printed_up_to_layer.len(), 1);
    let total = mass.total();
    let area = std::f32::consts::PI * (0.5_f32 * 1.75).powi(2);
    let segment_volume = (f64::from(area) * 1.0) as f32;
    let expected_volume = f64::from(segment_volume) + f64::from(segment_volume);
    assert_eq!(total.volume.to_bits(), expected_volume.to_bits());
    assert_eq!(total.mass.to_bits(), (expected_volume * 2.0).to_bits());
    assert!(mass.bounds.defined);
    assert_eq!(mass.bounds.min, [10.0, 0.0, 0.0]);
    assert_eq!(mass.bounds.max, [20.0, 10.0, f64::from(0.2_f32)]);
    let center = [
        total.moment[0] / total.mass,
        total.moment[1] / total.mass,
        total.moment[2] / total.mass,
    ];
    assert!((center[0] - 17.5).abs() < 1e-12, "{center:?}");
    assert!((center[1] - 2.5).abs() < 1e-12, "{center:?}");
    assert!((center[2] - 0.1).abs() < 1e-8, "{center:?}");
    // `sum.second` is Σ m x² (not centred); the second moment about the
    // centre follows `second / mass - center * center`.
    let spread_x = total.second[0] / total.mass - center[0] * center[0];
    assert!(spread_x > 0.0, "{spread_x}");
}

#[tokio::test]
async fn processed_slice_populates_plate_object_and_support_masses() {
    let project = crate::plugin_project::cube_with_selection(false);
    let output = slice_project_plate_processed(
        &project,
        GenerationMetadata::default(),
        None,
        &ConfigOverrides::default(),
        SlicerContext::new(0),
    )
    .await
    .expect("cube slice");
    let result = &output.result;
    assert!(result.plate_mass.total().mass > 0.0);
    assert!(result.plate_mass.bounds.defined);
    assert_eq!(result.object_masses.len(), 1);
    assert_eq!(result.support_masses.len(), 1);
    let object = &result.object_masses[0];
    assert!(!object.name.is_empty());
    assert_eq!(object.instance, 0);
    assert!(object.total().mass > 0.0);
    assert!(object.total().volume > 0.0);
    let density = f64::from(result.filament_densities[0]);
    assert!(
        (object.total().mass - object.total().volume * density).abs()
            <= 1e-9 * object.total().mass.max(1.0)
    );
    assert!(!object.printed_up_to_layer.is_empty());
    assert!(object.bounds.defined);
    assert!(result.body_masses.is_empty());
}

#[tokio::test]
async fn assembly_body_masses_split_by_connected_body() {
    let project = include_bytes!(
        "../../../tests/parity/by-object-filament-header/mixed-parts-by-object-tower.3mf"
    );
    let result = slice_project_plate_processed(
        project,
        GenerationMetadata::default(),
        None,
        &ConfigOverrides::default(),
        SlicerContext::new(0),
    )
    .await
    .expect("mixed parts slice")
    .result;
    assert_eq!(result.object_masses.len(), 1);
    assert!(result.object_masses[0].assembly);
    assert_eq!(result.body_masses.len(), 2);
    let object = result.object_masses[0].total().mass;
    let bodies: f64 = result
        .body_masses
        .iter()
        .map(|body| body.total().mass)
        .sum();
    assert!(bodies > 0.0);
    assert!((bodies - object).abs() <= 1e-9 * object);
    assert_eq!(result.support_masses.len(), 1);
    assert_eq!(result.support_masses[0].total().mass, 0.0);
}

#[tokio::test]
async fn unlocated_extrusions_stay_out_of_object_and_body_masses() {
    let project = include_bytes!("../../../tests/parity/planar-auto-brim-support/auto-grid.3mf");
    let result = slice_project_plate_processed(
        project,
        GenerationMetadata::default(),
        None,
        &ConfigOverrides::default(),
        SlicerContext::new(0),
    )
    .await
    .expect("support slice")
    .result;
    assert!(result.plate_mass.total().mass > 0.0);
    assert!(result.support_masses[0].total().mass > 0.0);
    assert!(result.object_masses[0].total().mass > 0.0);
    assert!(result.body_masses.is_empty());
}

type MeshData = (Vec<[f32; 3]>, Vec<[u32; 3]>);

fn box_mesh(lo: [f32; 3], hi: [f32; 3]) -> MeshData {
    let mut vertices = Vec::with_capacity(8);
    for i in 0..8 {
        vertices.push([
            if i & 1 == 0 { lo[0] } else { hi[0] },
            if i & 2 == 0 { lo[1] } else { hi[1] },
            if i & 4 == 0 { lo[2] } else { hi[2] },
        ]);
    }
    let faces = [
        [0, 2, 1],
        [1, 2, 3],
        [4, 5, 6],
        [5, 7, 6],
        [0, 1, 4],
        [1, 5, 4],
        [2, 6, 3],
        [3, 6, 7],
        [0, 4, 2],
        [2, 4, 6],
        [1, 3, 5],
        [3, 7, 5],
    ];
    (vertices, faces.to_vec())
}

#[test]
fn mass_properties_match_a_box_and_its_mirrored_scaled_transform() {
    let (vertices, triangles) = box_mesh([0.0; 3], [10.0, 20.0, 30.0]);
    let mass = ares_core::center_of_mass::its_mass_properties(&vertices, &triangles);
    assert!((mass.volume - 6000.0).abs() < 1e-9);
    assert!((mass.mass - 6000.0).abs() < 1e-9);
    assert!((mass.center[0] - 5.0).abs() < 1e-12);
    assert!((mass.center[1] - 10.0).abs() < 1e-12);
    assert!((mass.center[2] - 15.0).abs() < 1e-12);
    assert!((mass.spread[0][0] - 100.0 / 12.0).abs() < 1e-9);
    assert!((mass.spread[1][1] - 400.0 / 12.0).abs() < 1e-9);
    assert!((mass.spread[2][2] - 900.0 / 12.0).abs() < 1e-9);
    let transform = ares_core::Transform3d::parse_3mf("-2 0 0 0 1.5 0 0 0 0.5 3 4 5").unwrap();
    let transformed = mass.transformed(transform);
    assert!((transformed.volume - 9000.0).abs() < 1e-9);
    assert!((transformed.center[0] + 7.0).abs() < 1e-9);
    assert!((transformed.center[1] - 19.0).abs() < 1e-9);
    assert!((transformed.center[2] - 12.5).abs() < 1e-9);
    assert!((transformed.spread[0][0] - 4.0 * 100.0 / 12.0).abs() < 1e-8);
    assert!((transformed.spread[1][1] - 2.25 * 400.0 / 12.0).abs() < 1e-8);
    assert!((transformed.spread[2][2] - 0.25 * 900.0 / 12.0).abs() < 1e-8);
}

fn body_volumes(meshes: &[([f32; 3], [f32; 3])]) -> Vec<MeshData> {
    meshes.iter().map(|&(lo, hi)| box_mesh(lo, hi)).collect()
}

#[test]
fn solid_bodies_split_touch_overlap_and_negative_cuts() {
    use ares_core::center_of_mass::{MeshInPlace, solid_bodies};
    let meshes = body_volumes(&[
        ([0.0, 0.0, 0.0], [10.0, 10.0, 10.0]),
        ([12.0, 0.0, 0.0], [22.0, 10.0, 10.0]),
    ]);
    let solids: Vec<_> = meshes
        .iter()
        .map(|(vertices, triangles)| MeshInPlace {
            vertices,
            triangles,
            transform: ares_core::Transform3d::IDENTITY,
        })
        .collect();
    let bodies = solid_bodies(&solids, &[1.0, 2.0], &[], 500).unwrap();
    assert_eq!(bodies.len(), 2);
    assert!((bodies[0].mass - 1000.0).abs() < 1e-6);
    assert!((bodies[1].mass - 2000.0).abs() < 1e-6);

    let touching = body_volumes(&[
        ([0.0, 0.0, 0.0], [10.0, 10.0, 10.0]),
        ([10.0, 0.0, 0.0], [20.0, 10.0, 10.0]),
    ]);
    let solids: Vec<_> = touching
        .iter()
        .map(|(vertices, triangles)| MeshInPlace {
            vertices,
            triangles,
            transform: ares_core::Transform3d::IDENTITY,
        })
        .collect();
    let bodies = solid_bodies(&solids, &[1.0, 2.0], &[], 500).unwrap();
    assert_eq!(bodies.len(), 1);
    assert!((bodies[0].mass - 3000.0).abs() < 1e-6);
    assert!((bodies[0].volume - 2000.0).abs() < 1e-6);

    let overlap = body_volumes(&[
        ([0.0, 0.0, 0.0], [10.0, 10.0, 10.0]),
        ([5.0, 0.0, 0.0], [15.0, 10.0, 10.0]),
    ]);
    let solids: Vec<_> = overlap
        .iter()
        .map(|(vertices, triangles)| MeshInPlace {
            vertices,
            triangles,
            transform: ares_core::Transform3d::IDENTITY,
        })
        .collect();
    let bodies = solid_bodies(&solids, &[1.0, 2.0], &[], 500).unwrap();
    assert_eq!(bodies.len(), 1);
    assert!((bodies[0].volume - 1500.0).abs() < 1e-6);
    assert!((bodies[0].mass - 2500.0).abs() < 1e-6);

    let solid = body_volumes(&[([0.0, 0.0, 0.0], [20.0, 10.0, 10.0])]);
    let split = body_volumes(&[([8.0, -1.0, -1.0], [12.0, 11.0, 11.0])]);
    let solid = MeshInPlace {
        vertices: &solid[0].0,
        triangles: &solid[0].1,
        transform: ares_core::Transform3d::IDENTITY,
    };
    let negative = MeshInPlace {
        vertices: &split[0].0,
        triangles: &split[0].1,
        transform: ares_core::Transform3d::IDENTITY,
    };
    let bodies = solid_bodies(&[solid], &[1.3], &[negative], 500).unwrap();
    assert_eq!(bodies.len(), 2);
    assert!((bodies[0].mass + bodies[1].mass - 2080.0).abs() < 1e-5);
}

#[test]
fn prepare_markers_split_assembly_bodies_and_keep_plate_sums() {
    let bytes = include_bytes!(
        "../../../tests/parity/by-object-filament-header/mixed-parts-by-object-tower.3mf"
    );
    let project = ares_core::load_project(bytes).unwrap();
    let mut center_of_mass = ares_core::center_of_mass::CenterOfMass::new();
    let markers = center_of_mass.model_markers(&project, false).unwrap();
    assert_eq!(markers.objects.len(), 1);
    assert!(markers.objects[0].assembly);
    assert_eq!(markers.bodies.len(), 2);
    assert_eq!(markers.plates.len(), 1);
    assert!(markers.objects[0].sum.mass > 0.0);
    assert!(
        (markers.objects[0].sum.mass - markers.bodies.iter().map(|b| b.sum.mass).sum::<f64>())
            .abs()
            < 1e-6
    );
    assert!(markers.plates[0].bounds.defined);
    let again = center_of_mass.model_markers(&project, true).unwrap();
    assert_eq!(again, markers);
}
