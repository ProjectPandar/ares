//! Two half-height outer passes for the sample's ten-layer Classic prism.

use ares_core::{
    ExtrusionRole,
    plugin::{
        CapabilityReference, HookEdit, HookInput, PerimeterCopy, PerimeterEdit, PerimeterPath,
        PluginCapability, PluginError, PluginOptions, SlicingPipelineHook, SlicingPipelineStep,
    },
};

const NOMINAL_Z: [f64; 10] = [0.2, 0.4, 0.6, 0.8, 1.0, 1.2, 1.4, 1.6, 1.8, 2.0];
const HALF_HEIGHT: f64 = 0.1;

/// Capability for the sample prism. The caller supplies the vertical geometry,
/// Classic settings and single collection of closed walls.
#[must_use]
pub fn capability() -> PluginCapability {
    PluginCapability {
        reference: CapabilityReference {
            name: "Subdivided Outer Walls".to_owned(),
            uuid: "2dd39170-935c-4675-85f5-55e45f278af4".to_owned(),
            capability: "subdivided-outer-walls".to_owned(),
        },
        version: "0.0.0".to_owned(),
        options: Vec::new(),
        steps: vec![SlicingPipelineStep::Perimeters],
        hook: Box::new(SubdividedOuterWalls),
    }
}

struct SubdividedOuterWalls;

impl SlicingPipelineHook for SubdividedOuterWalls {
    fn run(&mut self, input: HookInput<'_>, _: &PluginOptions) -> Result<HookEdit, PluginError> {
        let HookInput::Perimeters(input) = input else {
            return Err(PluginError::InvalidEdit("sample requires typed perimeters"));
        };
        if input.object != 0 || input.paths.len() != 2 * NOMINAL_Z.len() {
            return Err(outside_prism());
        }
        let mut edits = Vec::with_capacity(NOMINAL_Z.len() - 1);
        for (layer, ([inner, outer], z)) in input
            .paths
            .as_chunks::<2>()
            .0
            .iter()
            .zip(NOMINAL_Z)
            .enumerate()
        {
            if !matches_layer(inner, layer, z)
                || !matches_layer(outer, layer, z)
                || (inner.role, inner.inset_index, inner.order)
                    != (ExtrusionRole::Perimeter, Some(1), 0)
                || (outer.role, outer.inset_index, outer.order)
                    != (ExtrusionRole::ExternalPerimeter, Some(0), 1)
            {
                return Err(outside_prism());
            }
            if layer == 0 {
                continue;
            }
            edits.push(PerimeterEdit {
                id: outer.id,
                z: None,
                height: Some(HALF_HEIGHT as f32),
                flow_multiplier: None,
                order: None,
                duplicate: Some(PerimeterCopy {
                    z: Some(z - HALF_HEIGHT),
                    height: Some(HALF_HEIGHT as f32),
                    flow_multiplier: None,
                    order: 0,
                }),
            });
        }
        Ok(HookEdit::ReplacePerimeters(edits))
    }
}

fn matches_layer(path: &PerimeterPath, layer: usize, z: f64) -> bool {
    path.region == 0
        && path.layer == layer
        && (path.z - z).abs() <= 1e-6
        && (f64::from(path.height) - 2.0 * HALF_HEIGHT).abs() <= 1e-6
}

fn outside_prism() -> PluginError {
    PluginError::Execution(
        "subdivided outer walls requires the sample prism wall layout".to_owned(),
    )
}
