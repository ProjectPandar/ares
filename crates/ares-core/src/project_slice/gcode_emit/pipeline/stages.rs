//! Stage 2 (cooling + fan mover) and Stage 3 (output accumulation + streaming
//! `GCodeProcessor` pass 1) workers for [`super`].

use super::super::cooling::CoolingState;
use super::super::fan_mover::FanMover;
use super::super::processor::{PrecomputedPass1, ProcessorConfig, StreamEstimate};
use super::Stage1Msg;
use crate::SliceError;

pub(super) enum Stage2Msg {
    Bytes(Vec<u8>),
    FanEnd,
}

pub(super) struct Stage2 {
    pub(super) cooling: CoolingState,
    fan_mover: Option<FanMover>,
    in_fan_window: bool,
    pending_fan: Vec<u8>,
    pub(super) error: Option<SliceError>,
}

impl Stage2 {
    pub(super) fn new(cooling: CoolingState, fan_mover: Option<FanMover>) -> Self {
        Self {
            cooling,
            fan_mover,
            in_fan_window: false,
            pending_fan: Vec::new(),
            error: None,
        }
    }

    pub(super) fn handle(&mut self, msg: Stage1Msg, emit: &mut impl FnMut(Stage2Msg)) {
        if self.error.is_some() {
            return;
        }
        match msg {
            Stage1Msg::Direct { bytes, filter_fan } => self.handle_direct(bytes, filter_fan, emit),
            Stage1Msg::BeginFanWindow => self.in_fan_window = true,
            Stage1Msg::EndFanWindow => {
                if self.fan_mover.is_some() && self.in_fan_window {
                    self.flush_fan_buffer(emit);
                }
                self.in_fan_window = false;
                emit(Stage2Msg::FanEnd);
            }
            Stage1Msg::Layer {
                raw,
                layer_index,
                flush,
                extrusion_tools,
            } => {
                let mut cooled = Vec::new();
                if let Err(error) = self.cooling.process_layer_raw(
                    raw,
                    (layer_index, flush),
                    &extrusion_tools,
                    &mut cooled,
                ) {
                    self.error = Some(error);
                    return;
                }
                self.emit_cooled_flush(cooled, emit);
            }
            Stage1Msg::EmptyLayer {
                layer_index,
                last_layer,
            } => {
                let mut cooled = Vec::new();
                if let Err(error) = self
                    .cooling
                    .empty_layer(&mut cooled, layer_index, last_layer)
                {
                    self.error = Some(error);
                    return;
                }
                self.emit_cooled_flush(cooled, emit);
            }
            Stage1Msg::ResetForObject(reset) => self.cooling.reset_for_object_state(reset),
            Stage1Msg::FinishCooling { flush_fan } => {
                let mut cooled = Vec::new();
                if let Err(error) = self.cooling.finish(&mut cooled) {
                    self.error = Some(error);
                    return;
                }
                if flush_fan {
                    self.emit_cooled_flush(cooled, emit);
                } else {
                    self.handle_direct(cooled, true, emit);
                }
            }
        }
    }

    fn handle_direct(
        &mut self,
        bytes: Vec<u8>,
        filter_fan: bool,
        emit: &mut impl FnMut(Stage2Msg),
    ) {
        if self.fan_mover.is_some() && self.in_fan_window {
            if filter_fan {
                self.pending_fan.extend_from_slice(&bytes);
                return;
            }
            self.flush_fan_buffer(emit);
        }
        if !bytes.is_empty() {
            emit(Stage2Msg::Bytes(bytes));
        }
    }

    fn emit_cooled_flush(&mut self, cooled: Vec<u8>, emit: &mut impl FnMut(Stage2Msg)) {
        if cooled.is_empty() {
            return;
        }
        if self.fan_mover.is_some() && self.in_fan_window {
            self.pending_fan.extend_from_slice(&cooled);
            self.flush_fan_buffer(emit);
        } else {
            emit(Stage2Msg::Bytes(cooled));
        }
    }

    fn flush_fan_buffer(&mut self, emit: &mut impl FnMut(Stage2Msg)) {
        let Some(mover) = self.fan_mover.as_mut() else {
            return;
        };
        let pending = std::mem::take(&mut self.pending_fan);
        let text = std::str::from_utf8(&pending).expect("generated G-code is UTF-8");
        let mut fanned = Vec::with_capacity(pending.len());
        mover.process_gcode_into(text, true, &mut fanned);
        if !fanned.is_empty() {
            emit(Stage2Msg::Bytes(fanned));
        }
    }
}

pub(super) struct Stage3<'a> {
    output: Vec<u8>,
    fan_end: usize,
    stream: Option<StreamEstimate<'a>>,
}

impl<'a> Stage3<'a> {
    pub(super) fn new(capacity: usize, processor: Option<(&'a ProcessorConfig<'a>, f64)>) -> Self {
        Self {
            output: Vec::with_capacity(capacity),
            fan_end: 0,
            stream: processor.map(|(config, load_time)| StreamEstimate::new(load_time, config)),
        }
    }

    pub(super) fn handle(&mut self, msg: Stage2Msg) {
        match msg {
            Stage2Msg::Bytes(bytes) => {
                if let Some(stream) = self.stream.as_mut() {
                    stream.push_bytes(&bytes);
                }
                self.output.extend_from_slice(&bytes);
            }
            Stage2Msg::FanEnd => self.fan_end = self.output.len(),
        }
    }

    pub(super) fn finish(self) -> (Vec<u8>, usize, Option<PrecomputedPass1<'a>>) {
        (
            self.output,
            self.fan_end,
            self.stream.and_then(StreamEstimate::finish),
        )
    }
}
