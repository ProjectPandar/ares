//! Bounded 3-stage G-code export pipeline (`GCode.cpp:5159–5252`, `:5257–5350`).
//!
//! Stage 1 (caller thread) generates raw layer chunks using `EmitState` and
//! `SlicerContext`. Stage 2 runs `PressureEqualizer`, `CoolingState`, and
//! `FanMover` in strict FIFO order. Stage 3 appends finalized chunks to the
//! output buffer while incrementally feeding `StreamEstimate` (`GCodeProcessor`
//! pass 1). Bounded channels (`PIPELINE_TOKENS = 12`) match upstream's
//! `tbb::parallel_pipeline(12, ...)`. On `wasm32`, single-thread runs, or
//! diagnostic runs, all three stages execute inline on the caller thread.

mod stages;

#[cfg(all(feature = "parallel", not(target_arch = "wasm32")))]
use stages::Stage2Msg;
use stages::{Stage2, Stage3};

use super::cooling::{CoolingState, ResetToolState};
use super::fan_mover::FanMover;
use super::hybrid::HybridLookups;
use super::processor::{PrecomputedPass1, ProcessorConfig};
use crate::SliceError;

#[cfg(all(feature = "parallel", not(target_arch = "wasm32")))]
const PIPELINE_TOKENS: usize = 12;

pub(super) enum Stage1Msg {
    Direct {
        bytes: Vec<u8>,
        filter_fan: bool,
    },
    BeginFanWindow,
    EndFanWindow,
    Layer {
        raw: Vec<u8>,
        layer_index: usize,
        flush: bool,
        extrusion_tools: Vec<usize>,
    },
    EmptyLayer {
        layer_index: usize,
        last_layer: bool,
    },
    ResetForObject(ResetToolState),
    FinishCooling {
        flush_fan: bool,
    },
}

pub(super) struct PipelineConfig<'a> {
    pub(super) cooling: CoolingState,
    pub(super) fan_mover: Option<FanMover>,
    pub(super) output_capacity: usize,
    pub(super) processor: Option<(&'a ProcessorConfig<'a>, f64)>,
    pub(super) inline_only: bool,
}

pub(super) struct PipelineOutput<'a> {
    pub(super) output: Vec<u8>,
    pub(super) fan_end: usize,
    pub(super) hybrid: HybridLookups,
    pub(super) precomputed: Option<PrecomputedPass1<'a>>,
}

pub(super) struct PipelineSink<'s>(&'s mut dyn FnMut(Stage1Msg));

impl PipelineSink<'_> {
    pub(super) fn send(&mut self, msg: Stage1Msg) {
        (self.0)(msg);
    }
}

pub(super) fn run<'a, R, F>(
    config: PipelineConfig<'a>,
    producer: F,
) -> Result<(R, PipelineOutput<'a>), SliceError>
where
    F: FnOnce(&mut PipelineSink<'_>) -> Result<R, SliceError>,
{
    let mut stage2 = Stage2::new(config.cooling, config.fan_mover);
    let mut stage3 = Stage3::new(config.output_capacity, config.processor);
    #[cfg(all(feature = "parallel", not(target_arch = "wasm32")))]
    if !config.inline_only && rayon::current_num_threads() > 1 {
        return run_threaded(stage2, stage3, producer);
    }
    let _ = config.inline_only;
    let produced = {
        let mut send = |msg| stage2.handle(msg, &mut |out| stage3.handle(out));
        let mut sink = PipelineSink(&mut send);
        producer(&mut sink)?
    };
    if let Some(error) = stage2.error.take() {
        return Err(error);
    }
    let (output, fan_end, precomputed) = stage3.finish();
    Ok((
        produced,
        PipelineOutput {
            output,
            fan_end,
            hybrid: stage2.cooling.hybrid,
            precomputed,
        },
    ))
}

#[cfg(all(feature = "parallel", not(target_arch = "wasm32")))]
fn run_stage2(
    mut stage2: Stage2,
    rx1: std::sync::mpsc::Receiver<Stage1Msg>,
    tx2: std::sync::mpsc::SyncSender<Stage2Msg>,
) -> (HybridLookups, Option<SliceError>) {
    let mut forward = |out: Stage2Msg| {
        let _ = tx2.send(out);
    };
    for msg in rx1 {
        stage2.handle(msg, &mut forward);
    }
    drop(tx2);
    (stage2.cooling.hybrid, stage2.error)
}

#[cfg(all(feature = "parallel", not(target_arch = "wasm32")))]
fn run_threaded<'a, R, F>(
    stage2: Stage2,
    mut stage3: Stage3<'a>,
    producer: F,
) -> Result<(R, PipelineOutput<'a>), SliceError>
where
    F: FnOnce(&mut PipelineSink<'_>) -> Result<R, SliceError>,
{
    let (tx1, rx1) = std::sync::mpsc::sync_channel::<Stage1Msg>(PIPELINE_TOKENS);
    let (tx2, rx2) = std::sync::mpsc::sync_channel::<Stage2Msg>(PIPELINE_TOKENS);
    std::thread::scope(|scope| {
        let h2 = scope.spawn(move || run_stage2(stage2, rx1, tx2));
        let h3 = scope.spawn(move || {
            for msg in rx2 {
                stage3.handle(msg);
            }
            stage3.finish()
        });
        let produced = {
            let mut send = |msg| tx1.send(msg).expect("export pipeline worker stopped early");
            let mut sink = PipelineSink(&mut send);
            producer(&mut sink)
        };
        drop(tx1);
        let (hybrid, cooling_error) = h2.join().expect("export cooling worker panicked");
        let (output, fan_end, precomputed) = h3.join().expect("export processor worker panicked");
        if let Some(error) = cooling_error {
            return Err(error);
        }
        Ok((
            produced?,
            PipelineOutput {
                output,
                fan_end,
                hybrid,
                precomputed,
            },
        ))
    })
}
