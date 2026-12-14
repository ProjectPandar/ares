use std::{cell::Cell, rc::Rc};

use ares_core::plugin::{
    HookEdit, HookInput, PluginCapability, PluginError, PluginOptions, PluginSliceSession,
    SlicingPipelineHook,
};
use ares_plugin_host::load_js_plugin;

const RUNNER: &[u8] =
    include_bytes!("../../../../tools/gcode-js-runner/assets/ares-gcode-js-runner.wasm");

pub fn session(called: Rc<Cell<bool>>) -> PluginSliceSession {
    let mut capability = capability();
    capability.hook = Box::new(Witness(called, capability.hook));
    PluginSliceSession::new(vec![capability])
}

fn capability() -> PluginCapability {
    load_js_plugin(
        RUNNER,
        include_str!("../../../../plugins/subdivided-outer-walls/subdivided.js"),
        include_bytes!("../../../../plugins/subdivided-outer-walls/declaration.json"),
    )
    .expect("the installed runner admits the JavaScript capability")
}

struct Witness(Rc<Cell<bool>>, Box<dyn SlicingPipelineHook>);

impl SlicingPipelineHook for Witness {
    fn run(
        &mut self,
        input: HookInput<'_>,
        options: &PluginOptions,
    ) -> Result<HookEdit, PluginError> {
        assert!(!self.0.replace(true), "the fixture dispatches once");
        self.1.run(input, options)
    }
}
