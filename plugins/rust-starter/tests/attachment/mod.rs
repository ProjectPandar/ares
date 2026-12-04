use std::{cell::Cell, rc::Rc};

use ares_core::plugin::{
    CapabilityReference, HookEdit, HookInput, PluginCapability, PluginError, PluginOption,
    PluginOptionKind, PluginOptionScope, PluginOptions, PluginSliceSession, SlicingPipelineHook,
    SlicingPipelineStep,
};

use crate::fixture;

pub fn session(called: Rc<Cell<bool>>) -> PluginSliceSession {
    let mut capability = capability();
    capability.hook = Box::new(Witness(called, capability.hook));
    PluginSliceSession::new(vec![capability])
}

fn capability() -> PluginCapability {
    PluginCapability {
        reference: CapabilityReference {
            name: fixture::NAME.to_owned(),
            uuid: fixture::UUID.to_owned(),
            capability: fixture::CAPABILITY.to_owned(),
        },
        version: "0.0.0".to_owned(),
        options: vec![PluginOption {
            key: "tag".to_owned(),
            scope: PluginOptionScope::Print,
            label: "Tag".to_owned(),
            tooltip: "Number appended to the export as a comment".to_owned(),
            kind: PluginOptionKind::Integer {
                default: 1,
                range: Some(1..=9),
            },
        }],
        steps: vec![SlicingPipelineStep::GCodePostProcess],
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
        let HookInput::GCodePostProcess(bytes) = input else {
            panic!("the starter must receive the final G-code");
        };
        assert!(!self.0.replace(true), "the callback runs once per plate");
        assert!(
            !bytes.is_empty(),
            "the callback receives the completed export"
        );
        self.1.run(HookInput::GCodePostProcess(bytes), options)
    }
}
