mod fixture;
mod walls;

use std::{cell::Cell, rc::Rc};

use ares_core::{
    SlicerContext,
    plugin::{
        HookEdit, HookInput, PluginError, PluginOptions, PluginSliceSession, SlicingPipelineHook,
    },
};

struct SampleWitness(Rc<Cell<bool>>, Box<dyn SlicingPipelineHook>);

impl SlicingPipelineHook for SampleWitness {
    fn run(
        &mut self,
        input: HookInput<'_>,
        options: &PluginOptions,
    ) -> Result<HookEdit, PluginError> {
        let HookInput::Perimeters(perimeters) = input else {
            panic!("the fixture must reach the typed Perimeters callback");
        };
        assert!(
            !self.0.replace(true),
            "fixture has exactly one source object"
        );
        assert_eq!(perimeters.object, 0);
        for (layer, z) in fixture::NOMINAL_Z.into_iter().enumerate() {
            let insets = perimeters
                .paths
                .iter()
                .filter(|path| path.layer == layer)
                .map(|path| {
                    assert!((path.z - z).abs() < 1e-6);
                    path.inset_index
                        .expect("fixture walls have inset provenance")
                })
                .collect::<std::collections::BTreeSet<_>>();
            assert_eq!(
                insets.into_iter().collect::<Vec<_>>(),
                [0, 1, 2],
                "layer {layer}"
            );
        }
        self.1.run(HookInput::Perimeters(perimeters), options)
    }
}

fn attached(called: Rc<Cell<bool>>) -> PluginSliceSession {
    let mut capability = ares_sample_staggered_perimeters::capability();
    capability.hook = Box::new(SampleWitness(called, capability.hook));
    PluginSliceSession::new(vec![capability])
}

#[tokio::test]
async fn staggered_walls_keep_nominal_layers() {
    let clean_project = fixture::project(false);
    let selected_project = fixture::project(true);
    let clean = fixture::export(&clean_project, SlicerContext::new(0)).await;
    let fired = Rc::new(Cell::new(false));
    let mut session = attached(Rc::clone(&fired));
    let selected = fixture::export(
        &selected_project,
        SlicerContext::new(0).with_plugin_session(&mut session),
    )
    .await;
    fixture::retain("selected.3mf", &selected_project);
    fixture::retain("selected.gcode", &selected);
    assert!(
        fired.get(),
        "selected sample never reached the perimeter callback"
    );
    walls::verify(&clean, &selected);
}

#[tokio::test]
async fn no_plugin_keeps_complete_export_bytes() {
    let project = fixture::project(false);
    let unattached = fixture::export(&project, SlicerContext::new(0)).await;
    let fired = Rc::new(Cell::new(false));
    let mut session = attached(Rc::clone(&fired));
    let unselected = fixture::export(
        &project,
        SlicerContext::new(0).with_plugin_session(&mut session),
    )
    .await;
    fixture::retain("unattached.3mf", &project);
    fixture::retain("unattached.gcode", &unattached);
    fixture::retain("unselected.gcode", &unselected);
    assert!(!fired.get(), "unselected capability must not run");
    assert!(
        unattached == unselected,
        "unselected session changed the complete export"
    );
}
