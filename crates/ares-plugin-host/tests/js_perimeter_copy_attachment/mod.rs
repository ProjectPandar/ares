use std::{cell::Cell, rc::Rc};

use ares_core::plugin::{
    HookEdit, HookInput, PluginCapability, PluginError, PluginOptions, PluginSliceSession,
    SlicingPipelineHook,
};
use ares_plugin_host::load_js_plugin;

const RUNNER: &[u8] =
    include_bytes!("../../../../tools/gcode-js-runner/assets/ares-gcode-js-runner.wasm");

const SOURCE: &str = r#"
const nominalZ = [0.2, 0.4, 0.6, 0.8, 1.0, 1.2, 1.4, 1.6, 1.8, 2.0];

function perimeters(input) {
  const outsideFixture = () =>
    new Error("JavaScript copy edits received paths outside the prism fixture");
  if (input.object !== 0 || input.paths.length !== nominalZ.length * 2) {
    throw outsideFixture();
  }
  const edits = [];
  for (let layer = 0; layer < nominalZ.length; layer += 1) {
    const [inner, outer] = input.paths.slice(layer * 2, layer * 2 + 2);
    const matches = (path, role, insetIndex, order) =>
      path !== undefined &&
      path.layer === layer &&
      path.region === 0 &&
      path.role === role &&
      path.insetIndex === insetIndex &&
      path.order === order &&
      Math.abs(path.z - nominalZ[layer]) <= 1e-6 &&
      Math.abs(path.height - 0.2) <= 1e-6;
    if (
      !matches(inner, "Perimeter", 1, 0) ||
      !matches(outer, "ExternalPerimeter", 0, 1)
    ) {
      throw outsideFixture();
    }
    if (layer === 0) continue;
    edits.push({
      id: outer.id,
      height: 0.1,
      duplicate: { z: nominalZ[layer] - 0.1, height: 0.1, order: 0 },
    });
  }
  return edits;
}
"#;

const DECLARATION: &[u8] = br#"{
  "reference": {
    "name": "Subdivided Outer Walls",
    "uuid": "2dd39170-935c-4675-85f5-55e45f278af4",
    "capability": "subdivided-outer-walls"
  },
  "version": "0.0.0",
  "step": "perimeters",
  "options": []
}"#;

pub fn session(called: Rc<Cell<bool>>) -> PluginSliceSession {
    let mut capability = capability();
    capability.hook = Box::new(Witness(called, capability.hook));
    PluginSliceSession::new(vec![capability])
}

fn capability() -> PluginCapability {
    load_js_plugin(RUNNER, SOURCE, DECLARATION)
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
