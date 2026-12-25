//! Two-component gradient runs from `ToolOrdering.cpp:2314–2460,2535–2579`.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use super::LayerTools;
use crate::options::mixed_gradient::parse_curve;

mod curve;
use curve::Curve;

pub(super) struct Gradient {
    start: f64,
    end: f64,
    curve: Option<Curve>,
    run_lengths: VecDeque<usize>,
    index: usize,
    object_ratios: BTreeMap<usize, Vec<(usize, f64)>>,
}

pub(super) fn parse_start(range: &str) -> f64 {
    parse_range(range)[0]
}

fn parse_range(range: &str) -> [f64; 2] {
    range
        .split_once(',')
        .and_then(|(start, end)| {
            Some([
                start.trim().parse::<f32>().ok()?,
                end.trim().parse::<f32>().ok()?,
            ])
        })
        .filter(|range| range.iter().all(|&value| value > 0.0 && value < 1.0))
        .map_or([0.1, 0.9], |range| range.map(f64::from))
}

impl Gradient {
    pub(super) fn new(range: &str, curve: &str) -> Option<Self> {
        let [start, end] = parse_range(range);
        let curve = if curve.is_empty() {
            None
        } else {
            Curve::new(parse_curve(curve)?)
        };
        Some(Self {
            start,
            end,
            curve,
            run_lengths: VecDeque::new(),
            index: 0,
            object_ratios: BTreeMap::new(),
        })
    }

    pub(super) fn prepare_runs(
        &mut self,
        slot: usize,
        layers: &[LayerTools],
        relevant: &BTreeSet<usize>,
    ) {
        let present = layers
            .iter()
            .enumerate()
            .skip(1)
            .filter_map(|(index, layer)| layer.extruders.contains(&slot).then_some(index))
            .collect::<Vec<_>>();
        self.run_lengths = runs(&present, relevant).map(<[usize]>::len).collect();
    }

    pub(super) fn prepare_object(
        &mut self,
        object: usize,
        present: &[usize],
        relevant: &BTreeSet<usize>,
    ) {
        let present = &present[present.partition_point(|&index| index == 0)..];
        for run in runs(present, relevant) {
            for (index, &layer) in run.iter().enumerate() {
                let ratio = self.ratio(index, run.len());
                self.object_ratios
                    .entry(layer)
                    .or_default()
                    .push((object, ratio));
            }
        }
    }

    pub(super) fn take_object_ratios(&mut self, layer: usize) -> Vec<(usize, f64)> {
        self.object_ratios.remove(&layer).unwrap_or_default()
    }

    pub(super) fn ratio(&self, index: usize, length: usize) -> f64 {
        let t = (2.0 * index as f64 + 1.0) / (2.0 * length as f64);
        match &self.curve {
            Some(curve) => curve.sample(t),
            None => self.start + (self.end - self.start) * t,
        }
    }

    pub(super) fn next(&mut self, components: [usize; 2], collapse: bool) -> Result<f64, usize> {
        let length = self.run_lengths[0];
        let ratio = self.ratio(self.index, length);
        self.index += 1;
        if self.index == length {
            self.run_lengths.pop_front();
            self.index = 0;
            let dominant = usize::from(ratio < 0.5);
            if collapse && components[dominant] < components[1 - dominant] {
                return Err(components[dominant]);
            }
        }
        Ok(ratio)
    }
}

pub(super) fn runs<'a>(
    present: &'a [usize],
    relevant: &'a BTreeSet<usize>,
) -> impl Iterator<Item = &'a [usize]> {
    present.chunk_by(|&previous, &current| relevant.range(previous + 1..current).next().is_none())
}
