use super::super::{
    GenerationMetadata, SliceError,
    footprint::FirstLayerBounds,
    motion,
    pipeline::{PipelineSink, Stage1Msg},
    tool_ordering::ToolOrdering,
};
use super::{entry_builder::EntryBuilder, preamble, schedule::LayerToPrint, tower};
use crate::{
    geometry::ExPolygon,
    project_slice::{
        perimeters::classic::traversal::PreparedPostClassicTraversal,
        support_material::InstalledSupportLayer,
    },
};

pub(super) struct Preamble<'a, 'b, 'c> {
    pub(super) startup: &'a mut Vec<u8>,
    pub(super) sink: &'a mut PipelineSink<'b>,
    pub(super) state: &'a mut motion::EmitState,
    pub(super) traversal: &'a PreparedPostClassicTraversal,
    pub(super) metadata: GenerationMetadata,
    pub(super) first_layer_bounds: Option<FirstLayerBounds>,
    pub(super) entries: &'a [LayerToPrint],
    pub(super) entry_builder: &'a mut EntryBuilder<'c>,
    pub(super) support_layers: &'a [Vec<InstalledSupportLayer>],
    pub(super) chunk_slices: &'a std::rc::Rc<[ExPolygon]>,
    pub(super) chunk_perimeter_spacing: f32,
    pub(super) print_ordering: &'a ToolOrdering,
    pub(super) cooling_layer_index: usize,
    pub(super) first_group: &'a mut bool,
}

pub(super) fn emit(p: Preamble<'_, '_, '_>) -> Result<(), SliceError> {
    if !*p.first_group {
        return Ok(());
    }
    let Preamble {
        startup,
        sink,
        state,
        traversal,
        metadata,
        first_layer_bounds,
        entries,
        entry_builder,
        support_layers,
        chunk_slices,
        chunk_perimeter_spacing,
        print_ordering,
        cooling_layer_index,
        first_group,
    } = p;
    preamble::emit(startup, state, traversal, metadata, first_layer_bounds)?;
    sink.send(Stage1Msg::Direct {
        bytes: std::mem::take(startup),
        filter_fan: false,
    });
    // `GCode.cpp:4753-4780,4806,5220-5238`: initial tower Z travel and Type 2
    // priming write directly before `process_layers`, outside `FanMover`.
    let mut tower_init = Vec::new();
    tower::emit(
        &mut tower_init,
        state,
        tower::Event::Initialize,
        tower::Input {
            context: super::super::timelapse::Context {
                traversal,
                tool_ordering: print_ordering,
                metadata,
                first_layer_bounds,
                layer: super::super::timelapse::TimelapseLayer {
                    index: 0,
                    z: 0.0,
                    max_z: 0.0,
                },
            },
            entry: &entries[0],
            builder: &mut *entry_builder,
            support: entries[0]
                .support_layer
                .map(|index| &support_layers[entries[0].object_index][index]),
            chunk_slices: &chunk_slices,
            spacing: chunk_perimeter_spacing,
        },
    )?;
    if !tower_init.is_empty() {
        sink.send(Stage1Msg::Direct {
            bytes: tower_init,
            filter_fan: false,
        });
    }
    sink.send(Stage1Msg::BeginFanWindow);
    *first_group = false;
    motion::tool_selection::enter_config_layer(state, traversal, cooling_layer_index);
    Ok(())
}
