mod gcode;

use std::{cell::Cell, rc::Rc};

use ares_core::{
    ConfigOverrides, ExtrusionRole, GenerationMetadata, SliceError, SlicerContext,
    plugin::{
        CapabilityReference, HookEdit, HookInput, PerimeterCopy, PerimeterEdit, PerimeterPath,
        PluginCapability, PluginError, PluginOptions, PluginSliceSession, SlicingPipelineHook,
        SlicingPipelineStep,
    },
    slice_project_plate_processed,
};
use serde_json::json;

use super::plugin_project;

const STEP: SlicingPipelineStep = SlicingPipelineStep::Perimeters;
const LAYER: usize = 1;
const INNER: ExtrusionRole = ExtrusionRole::Perimeter;
const OUTER: ExtrusionRole = ExtrusionRole::ExternalPerimeter;
const HALF_HEIGHT_RATIO: f64 = 0.526;

fn fixture(selection: &[&str]) -> Vec<u8> {
    plugin_project::cube_with_settings(|settings| {
        for (key, value) in [
            ("wall_generator", "classic"),
            ("wall_loops", "2"),
            ("wall_sequence", "inner wall/outer wall"),
            ("layer_height", "0.2"),
            ("initial_layer_print_height", "0.2"),
            ("outer_wall_line_width", "0.45"),
            ("inner_wall_line_width", "0.45"),
            ("seam_position", "aligned"),
            ("elefant_foot_compensation", "0"),
            ("only_one_wall_first_layer", "0"),
            ("only_one_wall_top", "0"),
            ("detect_overhang_wall", "0"),
            ("enable_overhang_speed", "0"),
            ("top_shell_layers", "0"),
            ("bottom_shell_layers", "0"),
            ("sparse_infill_density", "0%"),
            ("enable_support", "0"),
            ("raft_layers", "0"),
            ("spiral_mode", "0"),
            ("zaa_enabled", "0"),
            ("enable_arc_fitting", "0"),
            ("use_relative_e_distances", "1"),
            ("machine_start_gcode", "G90\nM83"),
            ("machine_end_gcode", ""),
            ("z_offset", "0"),
        ] {
            settings[key] = json!(value);
        }
        settings["slicing_pipeline_plugin"] = json!(selection);
        settings["plugins"] = json!(
            selection
                .iter()
                .map(|capability| format!(
                    "{};{};{capability}",
                    plugin_project::NAME,
                    plugin_project::UUID
                ))
                .collect::<Vec<_>>()
        );
        settings["print_plugin_config_overrides"] = json!("[]");
    })
}

struct Hook<F>(F);

impl<F: FnMut(&[PerimeterPath]) -> HookEdit> SlicingPipelineHook for Hook<F> {
    fn run(&mut self, input: HookInput<'_>, _: &PluginOptions) -> Result<HookEdit, PluginError> {
        let HookInput::Perimeters(input) = input else {
            panic!("selected plugin must receive typed perimeters");
        };
        assert_eq!(input.object, 0);
        Ok((self.0)(input.paths))
    }
}

fn capability(
    name: &str,
    run: impl FnMut(&[PerimeterPath]) -> HookEdit + 'static,
) -> PluginCapability {
    PluginCapability {
        reference: CapabilityReference {
            name: plugin_project::NAME.to_owned(),
            uuid: plugin_project::UUID.to_owned(),
            capability: name.to_owned(),
        },
        version: String::new(),
        options: Vec::new(),
        steps: vec![STEP],
        hook: Box::new(Hook(run)),
    }
}

fn wall(paths: &[PerimeterPath], role: ExtrusionRole, order: usize) -> &PerimeterPath {
    paths
        .iter()
        .find(|path| path.layer == LAYER && path.role == role && path.order == order)
        .unwrap_or_else(|| panic!("fixture is missing {role:?} at order {order}"))
}

async fn export(project: &[u8], context: SlicerContext<'_>) -> Result<Vec<u8>, SliceError> {
    slice_project_plate_processed(
        project,
        GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0),
        None,
        &ConfigOverrides::default(),
        context,
    )
    .await
    .map(|output| output.gcode)
}

async fn paired(case: &str, capabilities: Vec<PluginCapability>) -> (gcode::Export, gcode::Export) {
    let names = capabilities
        .iter()
        .map(|capability| capability.reference.capability.as_str())
        .collect::<Vec<_>>();
    let project = fixture(&names);
    let base = export(&project, SlicerContext::new(0)).await.unwrap();
    let mut session = PluginSliceSession::new(capabilities);
    let edited = export(
        &project,
        SlicerContext::new(0).with_plugin_session(&mut session),
    )
    .await
    .expect("the edited fixture must slice successfully");
    gcode::retain(case, "project.3mf", &project);
    gcode::retain(case, "unattached.gcode", &base);
    gcode::retain(case, "selected.gcode", &edited);
    let (base, edited) = (gcode::parse(&base), gcode::parse(&edited));
    gcode::retain(
        case,
        "wall-passes.txt",
        format!("{base:#?}\n{edited:#?}\n").as_bytes(),
    );
    assert_eq!(
        base.layer_z,
        (1..=10)
            .map(|index| f64::from(index) / 5.0)
            .collect::<Vec<_>>(),
        "fixture nominal layer schedule"
    );
    assert_eq!(
        edited.layer_z, base.layer_z,
        "nominal layer schedule changed"
    );
    assert_eq!(base.order(LAYER), [(INNER, 0.4), (OUTER, 0.4)]);
    for (index, (before, after)) in base.layers.iter().zip(&edited.layers).enumerate() {
        if index != LAYER {
            assert_eq!(
                edited.order(index),
                base.order(index),
                "unmodified walls on layer {}",
                index + 1
            );
            for (before, after) in before.iter().zip(after) {
                after.assert_unmodified(before);
            }
        }
    }
    (base, edited)
}

#[tokio::test]
async fn later_capability_places_an_outer_wall_copy_before_the_inner_wall() {
    let calls = Rc::new(Cell::new(0));
    let (first, second) = (Rc::clone(&calls), Rc::clone(&calls));
    let (base, edited) = paired(
        "copy-address",
        vec![
            capability("copy-outer-wall", move |paths| {
                first.set(first.get() + 1);
                HookEdit::ReplacePerimeters(vec![PerimeterEdit {
                    id: wall(paths, OUTER, 1).id,
                    z: None,
                    height: Some(0.1),
                    flow_multiplier: None,
                    order: None,
                    duplicate: Some(PerimeterCopy {
                        z: None,
                        height: Some(0.1),
                        flow_multiplier: None,
                        order: 2,
                    }),
                }])
            }),
            capability("lower-copied-wall", move |paths| {
                second.set(second.get() + 1);
                let Some(copy) = paths
                    .iter()
                    .find(|path| path.layer == LAYER && path.role == OUTER && path.order == 2)
                else {
                    return HookEdit::Unchanged;
                };
                HookEdit::ReplacePerimeters(vec![PerimeterEdit {
                    id: copy.id,
                    z: Some(0.3),
                    height: None,
                    flow_multiplier: None,
                    order: Some(0),
                    duplicate: None,
                }])
            }),
        ],
    )
    .await;
    assert_eq!(calls.get(), 2, "both selected capabilities ran");
    assert_eq!(
        edited.order(LAYER),
        [(OUTER, 0.3), (INNER, 0.4), (OUTER, 0.4)],
        "the later capability must place the copy before the inner wall without moving the original"
    );
    let [lower, inner, upper] = edited.layers[LAYER].as_slice() else {
        unreachable!("the wall pass order is asserted above");
    };
    let outer = &base.layers[LAYER][1];
    inner.assert_unmodified(&base.layers[LAYER][0]);
    for pass in [lower, upper] {
        pass.assert_outline(outer);
        pass.assert_height(0.1);
        pass.assert_flow_ratio(outer, HALF_HEIGHT_RATIO, "half-height wall pass");
    }
}

#[tokio::test]
async fn lowering_a_half_height_wall_preserves_ordinary_planar_flow() {
    let (base, edited) = paired(
        "planar-flow",
        vec![capability("lower-half-height-wall", |paths| {
            HookEdit::ReplacePerimeters(vec![PerimeterEdit {
                id: wall(paths, OUTER, 1).id,
                z: Some(0.3),
                height: Some(0.1),
                flow_multiplier: None,
                order: None,
                duplicate: None,
            }])
        })],
    )
    .await;
    let outer = &base.layers[LAYER][1];
    let pass = edited.layers[LAYER].iter().find(|pass| pass.role == OUTER);
    let ratio = pass.map_or(0.0, |wall| wall.flow_ratio(outer));
    assert!(
        (ratio - HALF_HEIGHT_RATIO).abs() < 0.01,
        "lowered half-height wall must retain ordinary planar extrusion: expected ratio {HALF_HEIGHT_RATIO}, got {ratio}"
    );
    assert_eq!(edited.order(LAYER), [(INNER, 0.4), (OUTER, 0.3)]);
    let pass = pass.expect("a positive-flow outer wall was asserted above");
    pass.assert_outline(outer);
    pass.assert_height(0.1);
    edited.layers[LAYER][0].assert_unmodified(&base.layers[LAYER][0]);
}

#[tokio::test]
async fn copy_flow_multiplier_does_not_change_the_original_wall_flow() {
    let (base, edited) = paired(
        "copy-flow",
        vec![capability("copy-outer-wall-at-reduced-flow", |paths| {
            HookEdit::ReplacePerimeters(vec![PerimeterEdit {
                id: wall(paths, OUTER, 1).id,
                z: None,
                height: None,
                flow_multiplier: None,
                order: None,
                duplicate: Some(PerimeterCopy {
                    z: None,
                    height: None,
                    flow_multiplier: Some(0.7),
                    order: 0,
                }),
            }])
        })],
    )
    .await;
    assert_eq!(
        edited.order(LAYER),
        [(OUTER, 0.4), (INNER, 0.4), (OUTER, 0.4)]
    );
    let [copy, inner, original] = edited.layers[LAYER].as_slice() else {
        unreachable!("the wall pass order is asserted above");
    };
    let outer = &base.layers[LAYER][1];
    copy.assert_flow_ratio(outer, 0.7, "reduced-flow copy");
    original.assert_flow_ratio(outer, 1.0, "copy must not change original wall flow");
    inner.assert_unmodified(&base.layers[LAYER][0]);
    for pass in [copy, original] {
        pass.assert_outline(outer);
        pass.assert_height(0.2);
    }
}

#[tokio::test]
async fn conflicting_copy_position_reports_an_invalid_perimeter_edit() {
    let name = "conflicting-wall-position";
    let project = fixture(&[name]);
    let mut session = PluginSliceSession::new(vec![capability(name, |paths| {
        HookEdit::ReplacePerimeters(vec![
            PerimeterEdit {
                id: wall(paths, OUTER, 1).id,
                z: None,
                height: None,
                flow_multiplier: None,
                order: None,
                duplicate: Some(PerimeterCopy {
                    z: None,
                    height: None,
                    flow_multiplier: None,
                    order: 0,
                }),
            },
            PerimeterEdit {
                id: wall(paths, INNER, 0).id,
                z: None,
                height: None,
                flow_multiplier: None,
                order: Some(0),
                duplicate: None,
            },
        ])
    })]);
    let outcome = export(
        &project,
        SlicerContext::new(0).with_plugin_session(&mut session),
    )
    .await;
    gcode::retain("copy-position", "project.3mf", &project);
    if let Ok(bytes) = &outcome {
        gcode::retain("copy-position", "selected.gcode", bytes);
    }
    let error = outcome.err();
    assert!(
        matches!(
            error,
            Some(SliceError::Plugin {
                ref capability,
                step: STEP,
                error: PluginError::InvalidEdit(_),
            }) if capability == name
        ),
        "conflicting perimeter positions must be rejected with a typed invalid edit; got {error:?}"
    );
}
