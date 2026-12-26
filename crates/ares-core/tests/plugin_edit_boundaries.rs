use crate::plugin_project;

use ares_core::{
    ConfigOverrides, GenerationMetadata, SliceError, SlicerContext,
    plugin::{
        CapabilityReference, ExPolygon, HookEdit, HookInput, PerimeterCopy, PerimeterEdit,
        PluginCapability, PluginError, PluginOptions, PluginSliceSession, Point, Polygon,
        PreparedFillEdit, SliceEdit, SlicingPipelineHook, SlicingPipelineStep,
    },
    slice_project_plate,
};

struct FnHook<F>(F);

impl<F: FnMut(HookInput<'_>) -> HookEdit> SlicingPipelineHook for FnHook<F> {
    fn run(&mut self, input: HookInput<'_>, _: &PluginOptions) -> Result<HookEdit, PluginError> {
        Ok((self.0)(input))
    }
}

fn session(
    step: SlicingPipelineStep,
    run: impl FnMut(HookInput<'_>) -> HookEdit + 'static,
) -> PluginSliceSession {
    PluginSliceSession::new(vec![PluginCapability {
        reference: CapabilityReference {
            name: plugin_project::NAME.to_owned(),
            uuid: plugin_project::UUID.to_owned(),
            capability: plugin_project::CAPABILITY.to_owned(),
        },
        version: String::new(),
        options: Vec::new(),
        steps: vec![step],
        hook: Box::new(FnHook(run)),
    }])
}

async fn slice_result(session: &mut PluginSliceSession) -> Result<Vec<u8>, SliceError> {
    let project = plugin_project::cube_with_selection(true);
    slice_project_plate(
        &project,
        GenerationMetadata::default(),
        None,
        &ConfigOverrides::default(),
        SlicerContext::new(0).with_plugin_session(session),
    )
    .await
}

fn assert_invalid_edit(result: Result<Vec<u8>, SliceError>, expected_step: SlicingPipelineStep) {
    assert!(
        matches!(
            &result,
            Err(SliceError::Plugin {
                capability,
                step,
                error: PluginError::InvalidEdit(_),
            }) if capability == plugin_project::CAPABILITY && *step == expected_step
        ),
        "expected InvalidEdit at {expected_step:?}, got {result:?}"
    );
}

fn replace_first_slice(bad: ExPolygon) -> impl FnMut(HookInput<'_>) -> HookEdit + 'static {
    move |input| {
        let HookInput::Slice(slice) = input else {
            panic!("expected Slice input");
        };
        let target = &slice.regions[0];
        HookEdit::ReplaceSlices(vec![SliceEdit {
            layer: target.layer,
            region: target.region,
            polygons: vec![bad.clone()],
        }])
    }
}

#[tokio::test]
async fn slice_hook_rejects_empty_and_degenerate_polygons_without_panicking() {
    for bad in [
        ExPolygon::new(Polygon::new(Vec::new()), Vec::new()),
        ExPolygon::new(
            Polygon::new(vec![Point::new(0, 0), Point::new(1_000_000, 0)]),
            Vec::new(),
        ),
    ] {
        let mut session = session(SlicingPipelineStep::Slice, replace_first_slice(bad));
        assert_invalid_edit(slice_result(&mut session).await, SlicingPipelineStep::Slice);
    }
}

#[tokio::test]
async fn slice_hook_rejects_duplicate_slots_and_reports_slice_variant_error() {
    let mut dup_session = session(SlicingPipelineStep::Slice, |input| {
        let HookInput::Slice(slice) = input else {
            panic!("expected Slice input");
        };
        let target = &slice.regions[0];
        HookEdit::ReplaceSlices(vec![
            SliceEdit {
                layer: target.layer,
                region: target.region,
                polygons: Vec::new(),
            },
            SliceEdit {
                layer: target.layer,
                region: target.region,
                polygons: Vec::new(),
            },
        ])
    });
    assert_invalid_edit(
        slice_result(&mut dup_session).await,
        SlicingPipelineStep::Slice,
    );

    let mut wrong_session = session(SlicingPipelineStep::Slice, |_| {
        HookEdit::ReplaceGCode(Vec::new())
    });
    let err = slice_result(&mut wrong_session).await.unwrap_err();
    assert!(
        matches!(
            err,
            SliceError::Plugin {
                step: SlicingPipelineStep::Slice,
                error: PluginError::InvalidEdit(msg),
                ..
            } if msg.contains("slice") && !msg.contains("prepared fill")
        ),
        "unexpected wrong-variant error at Slice: {err:?}"
    );
}

#[tokio::test]
async fn prepare_infill_hook_rejects_duplicate_slots_and_reports_fill_variant_error() {
    let mut dup_session = session(SlicingPipelineStep::PrepareInfill, |input| {
        let HookInput::PrepareInfill(fill) = input else {
            panic!("expected PrepareInfill input");
        };
        let target = &fill.regions[0];
        HookEdit::ReplacePreparedFill(vec![
            PreparedFillEdit {
                layer: target.layer,
                region: target.region,
                surfaces: Vec::new(),
            },
            PreparedFillEdit {
                layer: target.layer,
                region: target.region,
                surfaces: Vec::new(),
            },
        ])
    });
    assert_invalid_edit(
        slice_result(&mut dup_session).await,
        SlicingPipelineStep::PrepareInfill,
    );

    let mut wrong_session = session(SlicingPipelineStep::PrepareInfill, |_| {
        HookEdit::ReplaceGCode(Vec::new())
    });
    let err = slice_result(&mut wrong_session).await.unwrap_err();
    assert!(
        matches!(
            err,
            SliceError::Plugin {
                step: SlicingPipelineStep::PrepareInfill,
                error: PluginError::InvalidEdit(msg),
                ..
            } if msg.contains("prepare-infill") && !msg.contains("slice edit")
        ),
        "unexpected wrong-variant error at PrepareInfill: {err:?}"
    );
}

fn perimeter_edit_z(bad_z: f64, as_copy: bool) -> impl FnMut(HookInput<'_>) -> HookEdit + 'static {
    move |input| {
        let HookInput::Perimeters(perimeters) = input else {
            panic!("expected Perimeters input");
        };
        let (z, duplicate) = if as_copy {
            (
                None,
                Some(PerimeterCopy {
                    z: Some(bad_z),
                    height: None,
                    flow_multiplier: None,
                    order: 0,
                }),
            )
        } else {
            (Some(bad_z), None)
        };
        HookEdit::ReplacePerimeters(vec![PerimeterEdit {
            id: perimeters.paths[0].id,
            z,
            height: None,
            flow_multiplier: None,
            order: None,
            duplicate,
        }])
    }
}

#[tokio::test]
async fn perimeter_hook_rejects_nonpositive_z_on_edit_and_copy() {
    for bad_z in [0.0, -5.0] {
        for as_copy in [false, true] {
            let mut s = session(
                SlicingPipelineStep::Perimeters,
                perimeter_edit_z(bad_z, as_copy),
            );
            assert_invalid_edit(slice_result(&mut s).await, SlicingPipelineStep::Perimeters);
        }
    }
}
