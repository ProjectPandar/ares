//! Linear two-component runs from `ToolOrdering.cpp:2314–2399,2535–2579`.

use std::collections::VecDeque;

use super::LayerTools;

pub(super) struct LinearGradient {
    pub(super) start: f64,
    end: f64,
    run_lengths: VecDeque<usize>,
    index: usize,
}

impl LinearGradient {
    pub(super) fn new(range: &str) -> Self {
        let [start, end] = range
            .split_once(',')
            .and_then(|(start, end)| {
                Some([
                    start.trim().parse::<f32>().ok()?,
                    end.trim().parse::<f32>().ok()?,
                ])
            })
            .filter(|range| range.iter().all(|&value| value > 0.0 && value < 1.0))
            .map_or([0.1, 0.9], |range| range.map(f64::from));
        Self {
            start,
            end,
            run_lengths: VecDeque::new(),
            index: 0,
        }
    }

    pub(super) fn prepare_runs(&mut self, slot: usize, layers: &[LayerTools]) {
        self.run_lengths = layers[1..]
            .chunk_by(|a, b| a.extruders.contains(&slot) == b.extruders.contains(&slot))
            .filter(|run| run[0].extruders.contains(&slot))
            .map(<[LayerTools]>::len)
            .collect();
    }

    pub(super) fn next(&mut self, components: [usize; 2]) -> Result<f64, usize> {
        let length = self.run_lengths[0];
        let t = (2.0 * self.index as f64 + 1.0) / (2.0 * length as f64);
        let ratio = self.start + (self.end - self.start) * t;
        self.index += 1;
        if self.index == length {
            self.run_lengths.pop_front();
            self.index = 0;
            let dominant = usize::from(ratio < 0.5);
            if components[dominant] < components[1 - dominant] {
                return Err(components[dominant]);
            }
        }
        Ok(ratio)
    }
}
