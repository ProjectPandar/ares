use std::{cell::Cell, rc::Rc};

use ares_core::plugin::{
    HookEdit, HookInput, PluginError, PluginOptions, PluginSliceSession, SlicingPipelineHook,
};
use ares_plugin_rust_starter::capability;

pub fn session(called: Rc<Cell<bool>>) -> PluginSliceSession {
    let mut capability = capability();
    capability.hook = Box::new(Witness(called, capability.hook));
    PluginSliceSession::new(vec![capability])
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
