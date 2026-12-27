//! `GCode.cpp`: apron bands, coincident brim and the orphan layer sweep.

use super::super::timelapse::Context;
use super::{
    entry::EntryGeometry, entry_builder::EntryBuilder, instances::Instance, motion,
    schedule::LayerToPrint,
};
use crate::{
    SliceError,
    geometry::Point,
    project_slice::belt::brim::{Band, BeltBrimPlan},
};

pub(super) struct Chunk<'a> {
    aprons: Vec<(usize, usize, &'a Band)>,
    coincident: Vec<Coincident<'a>>,
    pure_apron: bool,
}

struct Coincident<'a> {
    object: usize,
    layer: usize,
    tool: usize,
    band: Option<&'a Band>,
    taken: bool,
}

impl<'a> Chunk<'a> {
    pub(super) fn new(brims: &'a [Option<BeltBrimPlan>], entries: &[LayerToPrint]) -> Self {
        let mut aprons = Vec::new();
        let mut coincident = Vec::new();
        for entry in entries {
            let object = entry.object_index;
            let Some(Some(plan)) = brims.get(object) else {
                continue;
            };
            if let Some(index) = entry.belt_prologue {
                aprons.push((object, plan.filament, &plan.prologue[index]));
            }
            let Some(layer) = entry.object_layer else {
                continue;
            };
            let band = &plan.by_layer[layer];
            coincident.push(Coincident {
                object,
                layer,
                tool: plan.filament,
                band: (!band.paths.is_empty()).then_some(band),
                taken: false,
            });
        }
        // Native indexes the chunk by print object, independently of visit order.
        aprons.sort_unstable_by_key(|&(object, _, _)| object);
        coincident.sort_unstable_by_key(|entry| entry.object);
        let pure_apron = !aprons.is_empty()
            && entries
                .iter()
                .all(|entry| entry.object_layer.is_none() && entry.support_layer.is_none());
        Self {
            aprons,
            coincident,
            pure_apron,
        }
    }

    pub(super) fn apron_boundary(&self) -> Option<&'a Band> {
        self.pure_apron.then(|| self.aprons[0].2)
    }

    pub(super) fn take_coincident(
        &mut self,
        object: usize,
        tool: usize,
        first_pass_visit: bool,
    ) -> Option<&'a Band> {
        if !first_pass_visit {
            return None;
        }
        let entry = self
            .coincident
            .iter_mut()
            .find(|entry| entry.object == object && entry.tool == tool && !entry.taken)?;
        entry.taken = true;
        entry.band
    }

    pub(super) fn emit_aprons(
        &self,
        output: &mut Vec<u8>,
        state: &mut motion::EmitState,
        (tool, context): (usize, Context<'_>),
        instances: &[Vec<Instance>],
    ) -> Result<(), SliceError> {
        let origin = state.origin;
        for &(object, filament, band) in &self.aprons {
            if tool == filament {
                state.apply_object_config(context.traversal, object);
                emit(
                    output,
                    state,
                    band,
                    context,
                    (instances[object][0].shift, None, object),
                )?;
            }
        }
        if !self.pure_apron && !self.aprons.is_empty() {
            motion::set_projected_origin(state, origin);
        }
        Ok(())
    }

    pub(super) fn emit_pure_aprons(
        &self,
        output: &mut Vec<u8>,
        state: &mut motion::EmitState,
        (context, instances): (Context<'_>, &[Vec<Instance>]),
        tools: &[usize],
    ) -> Result<(), SliceError> {
        for &tool in tools {
            select(output, state, tool, context)?;
            self.emit_aprons(output, state, (tool, context), instances)?;
        }
        Ok(())
    }

    pub(super) fn sweep(
        self,
        output: &mut Vec<u8>,
        state: &mut motion::EmitState,
        (context, instances): (Context<'_>, &[Vec<Instance>]),
        (builder, spacing): (&mut EntryBuilder<'_>, f64),
    ) -> Result<(), SliceError> {
        let origin = state.origin;
        let mut emitted = false;
        for entry in self.coincident {
            if entry.taken {
                continue;
            }
            select(output, state, entry.tool, context)?;
            if let Some(band) = entry.band {
                emitted = true;
                emit_coincident(
                    output,
                    state,
                    context,
                    band,
                    (
                        instances[entry.object][0].shift,
                        [entry.object, entry.layer],
                        &builder.geometry(entry.object, entry.layer, spacing),
                    ),
                )?;
            }
        }
        if emitted {
            motion::set_projected_origin(state, origin);
        }
        Ok(())
    }
}

fn select(
    output: &mut Vec<u8>,
    state: &mut motion::EmitState,
    filament: usize,
    context: Context<'_>,
) -> Result<(), SliceError> {
    if !state.extruder_selected || state.extruders.active_id() != filament {
        super::super::tool_transition::emit(output, state, filament, context)?;
    }
    Ok(())
}

pub(super) fn emit_coincident(
    output: &mut Vec<u8>,
    state: &mut motion::EmitState,
    context: Context<'_>,
    band: &Band,
    (shift, index, geometry): (Point, [usize; 2], &EntryGeometry<'_>),
) -> Result<(), SliceError> {
    emit_coincident_with_layer(
        output,
        state,
        context,
        band,
        (shift, index[0], Some((index, geometry))),
    )
}

type ActiveLayer<'a> = Option<([usize; 2], &'a EntryGeometry<'a>)>;

struct EmitTarget<'a> {
    shift: Point,
    layer: ActiveLayer<'a>,
    object: usize,
    is_apron: bool,
}

pub(super) fn emit_coincident_with_layer(
    output: &mut Vec<u8>,
    state: &mut motion::EmitState,
    context: Context<'_>,
    band: &Band,
    (shift, object, active_layer): (Point, usize, ActiveLayer<'_>),
) -> Result<(), SliceError> {
    state.apply_object_config(context.traversal, object);
    emit_with_layer(
        output,
        state,
        band,
        context,
        EmitTarget {
            shift,
            layer: active_layer,
            object,
            is_apron: false,
        },
    )
}

impl<'a> Chunk<'a> {
    pub(super) fn emit_layer_aprons(
        &self,
        output: &mut Vec<u8>,
        state: &mut motion::EmitState,
        (tool, context): (usize, Context<'_>),
        (instances, active_layer, builder, spacing): (
            &[Vec<Instance>],
            Option<[usize; 2]>,
            &mut EntryBuilder<'_>,
            f64,
        ),
    ) -> Result<(), SliceError> {
        let origin = state.origin;
        let active =
            active_layer.map(|index| (index, builder.geometry(index[0], index[1], spacing)));
        for &(object, filament, band) in &self.aprons {
            if tool == filament {
                state.apply_object_config(context.traversal, object);
                emit_with_layer(
                    output,
                    state,
                    band,
                    context,
                    EmitTarget {
                        shift: instances[object][0].shift,
                        layer: active.as_ref().map(|(index, geometry)| (*index, geometry)),
                        object,
                        is_apron: self.pure_apron,
                    },
                )?;
            }
        }
        if !self.pure_apron && !self.aprons.is_empty() {
            motion::set_projected_origin(state, origin);
        }
        Ok(())
    }
}

fn emit(
    output: &mut Vec<u8>,
    state: &mut motion::EmitState,
    band: &Band,
    timelapse_context: Context<'_>,
    (shift, layer, object): (Point, ActiveLayer<'_>, usize),
) -> Result<(), SliceError> {
    emit_with_layer(
        output,
        state,
        band,
        timelapse_context,
        EmitTarget {
            shift,
            layer,
            object,
            is_apron: layer.is_none(),
        },
    )
}

fn emit_with_layer(
    output: &mut Vec<u8>,
    state: &mut motion::EmitState,
    band: &Band,
    timelapse_context: Context<'_>,
    EmitTarget {
        shift,
        layer,
        object,
        is_apron,
    }: EmitTarget<'_>,
) -> Result<(), SliceError> {
    let scale = timelapse_context.traversal.scale;
    // `process_layer` installs its representative layer before the brim visit;
    // `process_belt_brim_layer` leaves `m_layer` null for the apron.
    let geometry = layer.map_or(
        motion::LayerGeometry {
            timelapse_context,
            nearest_seam_penalties: None,
            staggered_inner: false,
            internal_surfaces: &[],
            support_islands: None,
            scale,
            previous_curled: &[],
            previous_layer_boundary: None,
            avoid_crossing: motion::AvoidCrossingGeometry {
                layer_slices: &[],
                perimeter_spacing: 0.0,
                external_perimeter_width: 0.0,
                top_surfaces: &[],
                chunk_slices: &[],
                chunk_perimeter_spacing: 0.0,
            },
        },
        |([object, index], geometry)| geometry.view(timelapse_context, object, index, false),
    );
    motion::set_origin(state, (scale.unscale(shift.x()), scale.unscale(shift.y())));
    let apron = std::mem::replace(&mut state.belt_apron, is_apron);
    let bands = std::mem::replace(
        &mut state.belt_bands,
        super::boundary::belt::bands(timelapse_context.traversal, object, band.print_z),
    );
    let result = motion::emit_belt_brim(output, &band.paths, geometry, state);
    state.belt_bands = bands;
    state.belt_apron = apron;
    result
}
