use std::{cell::Cell, rc::Rc};

use ares_core::{
    ExtrusionRole,
    plugin::{
        CapabilityReference, HookEdit, HookInput, PluginCapability, PluginError, PluginOptions,
        PluginSliceSession, SlicingPipelineHook, SlicingPipelineStep,
    },
};

use crate::fixture;

pub fn session(called: Rc<Cell<bool>>) -> PluginSliceSession {
    let mut plugin = capability();
    plugin.hook = Box::new(Witness(called, plugin.hook));
    PluginSliceSession::new(vec![plugin])
}

fn capability() -> PluginCapability {
    PluginCapability {
        reference: CapabilityReference {
            name: fixture::NAME.to_owned(),
            uuid: fixture::UUID.to_owned(),
            capability: fixture::CAPABILITY.to_owned(),
        },
        version: "0.0.0".to_owned(),
        options: Vec::new(),
        steps: vec![SlicingPipelineStep::Perimeters],
        hook: Box::new(Unchanged),
    }
}

struct Unchanged;

impl SlicingPipelineHook for Unchanged {
    fn run(&mut self, _: HookInput<'_>, _: &PluginOptions) -> Result<HookEdit, PluginError> {
        Ok(HookEdit::Unchanged)
    }
}

struct Witness(Rc<Cell<bool>>, Box<dyn SlicingPipelineHook>);

impl SlicingPipelineHook for Witness {
    fn run(
        &mut self,
        input: HookInput<'_>,
        options: &PluginOptions,
    ) -> Result<HookEdit, PluginError> {
        let HookInput::Perimeters(perimeters) = input else {
            panic!("the prism must reach the public Perimeters callback");
        };
        assert!(!self.0.replace(true), "the prism has one source object");
        assert_eq!(perimeters.object, 0);
        for (layer, z) in fixture::NOMINAL_Z.into_iter().enumerate() {
            let mut walls = perimeters.paths.iter().filter(|path| path.layer == layer);
            for (order, inset, role) in [
                (0, 1, ExtrusionRole::Perimeter),
                (1, 0, ExtrusionRole::ExternalPerimeter),
            ] {
                let path = walls.next().expect("both fixture walls are present");
                assert_eq!(
                    (path.region, path.order, path.inset_index, path.role),
                    (0, order, Some(inset), role)
                );
                assert!((path.z - z).abs() < 1e-6);
                assert!((path.height - 0.2).abs() < 1e-6);
            }
            assert!(
                walls.next().is_none(),
                "the fixture has two paths per layer"
            );
        }
        self.1.run(HookInput::Perimeters(perimeters), options)
    }
}
