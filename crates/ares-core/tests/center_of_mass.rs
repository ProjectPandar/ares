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

#[test]
fn prepare_markers_split_assembly_bodies_and_keep_plate_sums() {
    let bytes = include_bytes!(
        "../../../tests/parity/by-object-filament-header/mixed-parts-by-object-tower.3mf"
    );
    let mut session = ares_core::PlaterSession::load(bytes.to_vec()).unwrap();
    let markers = session
        .center_of_mass_markers(&[1.24, 1.24, 1.24], false)
        .unwrap();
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
    let again = session
        .center_of_mass_markers(&[1.24, 1.24, 1.24], true)
        .unwrap();
    assert_eq!(again, markers);
    session.scale_instance(0, 0, [2.0, 1.0, 1.0]).unwrap();
    let scaled = session
        .center_of_mass_markers(&[1.24, 1.24, 1.24], false)
        .unwrap();
    assert!((scaled.objects[0].sum.mass - 2.0 * markers.objects[0].sum.mass).abs() < 1e-6);
    session.delete_object(0).unwrap();
    let empty = session
        .center_of_mass_markers(&[1.24, 1.24, 1.24], false)
        .unwrap();
    assert!(empty.objects.is_empty());
    assert!(empty.bodies.is_empty());
    assert!(empty.plates.is_empty());
}

#[test]
fn prepare_markers_transform_one_instance_with_the_client_delta() {
    let bytes = include_bytes!(
        "../../../tests/parity/by-object-filament-header/mixed-parts-by-object-tower.3mf"
    );
    let mut session = ares_core::PlaterSession::load(bytes.to_vec()).unwrap();
    let markers = session
        .center_of_mass_markers(&[1.24, 1.24, 1.24], false)
        .unwrap();
    let delta = ares_core::Transform3d::parse_3mf("1 0 0 0 1 0 0 0 1 4 -2 0").unwrap();
    let moved = markers.transformed_instance(0, 0, delta);
    session.translate_instance(0, 0, [4.0, -2.0, 0.0]).unwrap();
    let asked = session
        .center_of_mass_markers(&[1.24, 1.24, 1.24], false)
        .unwrap();
    assert_eq!(moved.plates.len(), asked.plates.len());
    assert_eq!(moved.objects.len(), asked.objects.len());
    assert_eq!(moved.bodies.len(), asked.bodies.len());
    for (got, want) in moved.objects.iter().zip(&asked.objects) {
        for (a, b) in got.sum.moment.iter().zip(want.sum.moment) {
            assert!((a - b).abs() <= 1e-9, "{a} vs {b}");
        }
        assert_eq!(got.bounds, want.bounds);
        assert_eq!(got.plate, want.plate);
    }
    for (got, want) in moved.bodies.iter().zip(&asked.bodies) {
        for (a, b) in got.sum.moment.iter().zip(want.sum.moment) {
            assert!((a - b).abs() <= 1e-9, "{a} vs {b}");
        }
        assert_eq!(got.bounds, want.bounds);
    }
}
