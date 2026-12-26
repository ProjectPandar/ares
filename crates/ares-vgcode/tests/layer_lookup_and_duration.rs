//! Upstream parity tests for:
//! - `Layers::get_layer_id_at` (`Layers.cpp:74-78`)
//! - `PathVertex::layer_duration` in `ViewerImpl::load` (`ViewerImpl.cpp:1182-1185`)
//! - Consecutive `layer_id` renumbering in `LibVGCodeWrapper::convert`
//!   (`LibVGCodeWrapper.cpp:259-277`)

#[cfg(feature = "ares-core-convert")]
use ares_core::{
    ExtrusionRole,
    gcode_processor::{EMoveType, GCodeProcessorResult, MoveVertex},
};
#[cfg(feature = "ares-core-convert")]
use ares_vgcode::convert::{ProcessorConversion, from_processor_result};
use ares_vgcode::{
    GCodeExtrusionRole, GCodeInputData, Layers, MarkerTime, MoveType, PathVertex, TimeMode,
    ViewType, ViewerImpl,
};

#[test]
fn layer_id_at_matches_upstream_upper_bound_on_ascending_z() {
    let mut layers = Layers::default();
    assert_eq!(layers.get_layer_id_at(0.0), 0);

    for (layer_id, z) in [0.2_f32, 0.4, 0.6, 0.8].into_iter().enumerate() {
        let vertex = PathVertex {
            move_type: MoveType::Extrude,
            role: GCodeExtrusionRole::Perimeter,
            layer_id: layer_id as u32,
            position: [0.0, 0.0, z],
            ..Default::default()
        };
        layers.update(&vertex, layer_id as u32);
    }

    assert_eq!(layers.get_layer_id_at(0.1), 0);
    assert_eq!(layers.get_layer_id_at(0.2), 1);
    assert_eq!(layers.get_layer_id_at(0.3), 1);
    assert_eq!(layers.get_layer_id_at(0.4), 2);
    assert_eq!(layers.get_layer_id_at(0.5), 2);
    assert_eq!(layers.get_layer_id_at(0.6), 3);
    assert_eq!(layers.get_layer_id_at(0.79), 3);
    assert_eq!(layers.get_layer_id_at(0.8), 4);
    assert_eq!(layers.get_layer_id_at(1.5), 4);
}

#[test]
fn load_populates_per_vertex_layer_duration_from_accumulated_layer_times() {
    let mut viewer = ViewerImpl::default();
    viewer.load(GCodeInputData {
        vertices: vec![
            PathVertex {
                move_type: MoveType::Extrude,
                role: GCodeExtrusionRole::Perimeter,
                layer_id: 0,
                position: [0.0, 0.0, 0.2],
                times: [1.5, 2.5],
                ..Default::default()
            },
            PathVertex {
                move_type: MoveType::Extrude,
                role: GCodeExtrusionRole::Perimeter,
                layer_id: 0,
                position: [1.0, 0.0, 0.2],
                times: [3.5, 4.5],
                ..Default::default()
            },
            PathVertex {
                move_type: MoveType::Extrude,
                role: GCodeExtrusionRole::Perimeter,
                layer_id: 1,
                position: [2.0, 0.0, 0.4],
                times: [6.0, 9.0],
                ..Default::default()
            },
        ],
        ..Default::default()
    });

    let durations: Vec<f32> = viewer.vertices().iter().map(|v| v.layer_duration).collect();
    assert_eq!(durations, vec![5.0, 5.0, 6.0]);
    assert_eq!(viewer.get_time_mode(), TimeMode::Normal);

    viewer.set_view_type(ViewType::LayerTimeLinear);
    viewer.colors();
    assert_eq!(
        viewer
            .get_color_range(ViewType::LayerTimeLinear)
            .unwrap()
            .get_range(),
        [5.0, 6.0]
    );

    // ViewerImpl.cpp:1556-1564: set_time_mode refreshes layer_duration and invalidates colors.
    viewer.set_time_mode(TimeMode::Stealth);
    assert_eq!(viewer.get_time_mode(), TimeMode::Stealth);
    let stealth_durations: Vec<f32> = viewer.vertices().iter().map(|v| v.layer_duration).collect();
    assert_eq!(stealth_durations, vec![7.0, 7.0, 9.0]);
    viewer.colors();
    assert_eq!(
        viewer
            .get_color_range(ViewType::LayerTimeLinear)
            .unwrap()
            .get_range(),
        [7.0, 9.0]
    );
}

#[cfg(feature = "ares-core-convert")]
#[test]
fn convert_renumbers_non_consecutive_layer_ids_for_single_and_chunked_paths() {
    let extrude = |layer_id, x, z, time| MoveVertex {
        move_type: EMoveType::Extrude,
        extrusion_role: ExtrusionRole::Perimeter,
        layer_id,
        position: [x, 0.0, z],
        time,
        ..Default::default()
    };
    let result = GCodeProcessorResult {
        moves: vec![
            MoveVertex::default(),
            extrude(2, 1.0, 0.2, 1.0),
            extrude(5, 2.0, 0.4, 2.0),
            extrude(5, 3.0, 0.4, 3.0),
            extrude(9, 4.0, 0.6, 4.0),
        ]
        .into(),
        ..Default::default()
    };

    let data = from_processor_result(&result);
    let ids: Vec<u32> = data.vertices.iter().map(|v| v.layer_id).collect();
    // Move 1 starts a path (phantom + vertex), moves 2..=4 continue the same extrusion path.
    assert_eq!(ids, vec![0, 0, 1, 1, 2]);

    // Chunked conversion across single-move slices must produce identical layer ids.
    let mut chunked = ProcessorConversion::new(&result);
    for chunk in result.moves.chunks() {
        for m in chunk {
            chunked.extend(std::slice::from_ref(m));
        }
    }
    let chunked_data = chunked.finish();
    assert_eq!(chunked_data.vertices, data.vertices);

    // Loading renumbered vertices into ViewerImpl must build all 3 distinct layers cleanly.
    let mut viewer = ViewerImpl::default();
    viewer.load(data);
    assert_eq!(viewer.layers().count(), 3);
    assert_eq!(viewer.layers().get_zs(), vec![0.2, 0.4, 0.6]);
    assert_eq!(
        viewer
            .vertices()
            .iter()
            .map(|v| v.layer_duration)
            .collect::<Vec<_>>(),
        vec![1.0, 1.0, 5.0, 5.0, 4.0]
    );
}

#[test]
fn layers_update_and_load_handle_nonzero_starting_layer_id_without_panicking() {
    let mut layers = Layers::default();
    let v0 = PathVertex {
        move_type: MoveType::Extrude,
        role: GCodeExtrusionRole::Perimeter,
        layer_id: 5,
        position: [0.0, 0.0, 0.2],
        times: [2.0, 0.0],
        ..Default::default()
    };
    let v1 = PathVertex {
        move_type: MoveType::Extrude,
        role: GCodeExtrusionRole::Perimeter,
        layer_id: 5,
        position: [5.0, 0.0, 0.2],
        times: [3.0, 0.0],
        ..Default::default()
    };
    layers.update(&v0, 0);
    layers.update(&v1, 1);
    assert_eq!(layers.count(), 1);
    assert_eq!(layers.get_zs(), vec![0.2]);
    assert_eq!(layers.get_layer_time(TimeMode::Normal, 0), 5.0);

    let mut viewer = ViewerImpl::default();
    viewer.load(GCodeInputData {
        vertices: vec![v0, v1],
        ..Default::default()
    });
    assert_eq!(viewer.get_layers_count(), 1);
    assert_eq!(viewer.colors().len(), 2);

    // Also verify starting at layer_id = 1 does not trap via assert_eq!
    let mut one_based = ViewerImpl::default();
    one_based.load(GCodeInputData {
        vertices: vec![PathVertex {
            move_type: MoveType::Extrude,
            role: GCodeExtrusionRole::Perimeter,
            layer_id: 1,
            position: [0.0, 0.0, 0.2],
            times: [1.0, 0.0],
            ..Default::default()
        }],
        ..Default::default()
    });
    assert_eq!(one_based.get_layers_count(), 1);
    assert_eq!(one_based.colors().len(), 1);
}

#[test]
fn get_marker_time_returns_zero_when_empty_or_out_of_bounds() {
    let mut viewer = ViewerImpl::default();
    let zero = MarkerTime {
        elapsed_seconds: 0.0,
        vertex_seconds: 0.0,
    };
    assert_eq!(viewer.get_marker_time(0), zero);

    viewer.load(GCodeInputData {
        vertices: vec![PathVertex {
            move_type: MoveType::Extrude,
            role: GCodeExtrusionRole::Perimeter,
            layer_id: 0,
            position: [0.0, 0.0, 0.2],
            times: [2.5, 0.0],
            ..Default::default()
        }],
        ..Default::default()
    });
    assert_eq!(
        viewer.get_marker_time(0),
        MarkerTime {
            elapsed_seconds: 2.5,
            vertex_seconds: 2.5,
        }
    );
    assert_eq!(viewer.get_marker_time(1), zero);
    assert_eq!(viewer.get_marker_time(usize::MAX), zero);
}
