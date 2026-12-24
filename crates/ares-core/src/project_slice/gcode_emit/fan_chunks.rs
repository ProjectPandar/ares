//! FanMover layer chunks, excluding direct sequential writes (`GCode.cpp:4668–4702`).

use super::fan_mover::FanMover;
use std::ops::Range;

pub(super) struct LayerChunks {
    pub(super) start: usize,
    pub(super) end: usize,
    direct: Vec<Range<usize>>,
    flushes: Vec<usize>,
}

impl LayerChunks {
    pub(super) fn new(start: usize) -> Self {
        Self {
            start,
            end: start,
            direct: Vec::new(),
            flushes: Vec::new(),
        }
    }

    pub(super) fn record_direct(&mut self, span: Range<usize>, filtering: bool) {
        if filtering {
            self.direct.push(span);
        }
    }

    pub(super) fn record_flush(&mut self, end: usize) {
        if end > self.flushes.last().copied().unwrap_or(self.start) {
            self.flushes.push(end);
        }
    }

    pub(super) fn process_into(&self, mover: &mut FanMover, gcode: &[u8], out: &mut Vec<u8>) {
        let mut start = self.start;
        for span in &self.direct {
            self.process_span(mover, gcode, start..span.start, out);
            out.extend_from_slice(&gcode[span.clone()]);
            start = span.end;
        }
        self.process_span(mover, gcode, start..self.end, out);
    }

    /// Processes each cooling-buffer flush stream through the FanMover as one
    /// chunk (`GCode.cpp:5220-5235`, `CoolingBuffer.cpp:340-357`).
    fn process_span(
        &self,
        mover: &mut FanMover,
        gcode: &[u8],
        range: Range<usize>,
        out: &mut Vec<u8>,
    ) {
        let start = range.start;
        let end = range.end;
        let mut cursor = start;
        for &boundary in self
            .flushes
            .iter()
            .filter(|&&boundary| boundary > start && boundary < end)
        {
            let text =
                std::str::from_utf8(&gcode[cursor..boundary]).expect("generated G-code is UTF-8");
            mover.process_gcode_into(text, true, out);
            cursor = boundary;
        }
        let text = std::str::from_utf8(&gcode[cursor..end]).expect("generated G-code is UTF-8");
        mover.process_gcode_into(text, true, out);
    }
}
