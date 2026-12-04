//! Explicitly attached staggered walls for the sample's five-layer Arachne prism.

use ares_core::plugin::{
    CapabilityReference, HookEdit, HookInput, PerimeterEdit, PerimeterPath, PluginCapability,
    PluginError, PluginOptions, SlicingPipelineHook, SlicingPipelineStep,
};

const NOMINAL_Z: [f64; 5] = [0.2, 0.4, 0.6, 0.8, 1.0];
const RAISED_Z: [Option<f64>; 5] = [Some(0.3), Some(0.5), Some(0.7), None, Some(1.1)];
const FLOW: [Option<f64>; 5] = [None, Some(1.5), None, Some(0.5), None];
const WALLS: usize = 3;

type Collection<'a> = [Option<&'a PerimeterPath>; WALLS];

/// Capability for the sample prism only. Its caller owns the geometry, settings,
/// and single-collection precondition; this hook cannot establish them from paths.
#[must_use]
pub fn capability() -> PluginCapability {
    PluginCapability {
        reference: CapabilityReference {
            name: "Staggered Perimeters".to_owned(),
            uuid: "1db38ec2-6271-4af3-8e47-a2799a13c64e".to_owned(),
            capability: "staggered-perimeters".to_owned(),
        },
        version: "0.0.0".to_owned(),
        options: Vec::new(),
        steps: vec![SlicingPipelineStep::Perimeters],
        hook: Box::new(StaggeredPerimeters),
    }
}

struct StaggeredPerimeters;

impl SlicingPipelineHook for StaggeredPerimeters {
    fn run(&mut self, input: HookInput<'_>, _: &PluginOptions) -> Result<HookEdit, PluginError> {
        let HookInput::Perimeters(input) = input else {
            return Err(PluginError::InvalidEdit("sample requires typed perimeters"));
        };
        if input.object != 0 {
            return Err(outside_fixture());
        }
        let collections = fixture_collections(input.paths)?;
        let edits = input
            .paths
            .iter()
            .filter(|path| path.inset_index == Some(1))
            .map(|path| {
                let first_path =
                    collections[path.layer][path.order].expect("validated wall entity");
                let z = RAISED_Z[path.layer];
                let flow = FLOW[path.layer];
                // The existing Z-contoured writer scales volume by effective bead
                // height. Cancel that factor to control the emitted planar flow.
                let flow_multiplier = z.map_or(flow, |raised| {
                    let height = f64::from(path.height);
                    Some(flow.unwrap_or(1.0) * height / (height + (raised - path.z)))
                });
                PerimeterEdit {
                    id: path.id,
                    z,
                    height: None,
                    flow_multiplier,
                    // The single odd wall moves after both even walls as one entity.
                    order: (path.id == first_path.id && path.order != WALLS - 1)
                        .then_some(WALLS - 1),
                    duplicate: false,
                }
            })
            .collect();
        Ok(HookEdit::ReplacePerimeters(edits))
    }
}

fn fixture_collections(paths: &[PerimeterPath]) -> Result<[Collection<'_>; 5], PluginError> {
    let mut collections: [Collection<'_>; 5] = [[None; WALLS]; NOMINAL_Z.len()];
    for path in paths {
        let Some(layer) = collections.get_mut(path.layer) else {
            return Err(outside_fixture());
        };
        let Some(entity) = layer.get_mut(path.order) else {
            return Err(outside_fixture());
        };
        if path.region != 0
            || !(0.0..=1e-6).contains(&(path.z - NOMINAL_Z[path.layer]).abs())
            || entity.is_some_and(|first| path.inset_index != first.inset_index)
        {
            return Err(outside_fixture());
        }
        entity.get_or_insert(path);
    }
    for layer in collections {
        let mut insets = layer.map(|wall| wall.and_then(|path| path.inset_index));
        insets.sort_unstable();
        if insets != [Some(0), Some(1), Some(2)] {
            return Err(outside_fixture());
        }
    }
    Ok(collections)
}

fn outside_fixture() -> PluginError {
    PluginError::Execution(
        "staggered perimeter sample received paths outside its prism fixture".to_owned(),
    )
}
