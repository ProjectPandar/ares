//! `TreeSupport3D.cpp::merge_influence_areas_leaves/two_sets`.

use std::mem;

use super::super::super::model_volumes::{LoopItem, Volumes};
use super::super::{TreeSettings, layer_growth::SupportElementMerging, pair_merge::merge_two};
use crate::geometry::CoordinateScale;

/// One leaf bucket of `TreeSupport3D.cpp:2454`.
/// Stores `(i, j, end)` so a cache miss inside `merge_two` leaves both nodes untouched
/// and the serial replay resumes at that exact pair.
pub(super) struct LeafMerge<'a> {
    config: &'a TreeSettings,
    layer: usize,
    scale: CoordinateScale,
    nodes: &'a mut [SupportElementMerging],
    i: usize,
    j: usize,
    pub(super) end: usize,
}

impl<'a> LeafMerge<'a> {
    pub(super) fn new(
        config: &'a TreeSettings,
        (layer, scale): (usize, CoordinateScale),
        nodes: &'a mut [SupportElementMerging],
    ) -> Self {
        let end = nodes.len();
        Self {
            config,
            layer,
            scale,
            nodes,
            i: 0,
            j: 1,
            end,
        }
    }

    fn merge_next<V: Volumes>(&mut self, volumes: &mut V) -> Result<bool, V::Error> {
        while self.j != self.end {
            let (before, after) = self.nodes.split_at_mut(self.j);
            if !merge_two(
                volumes,
                self.config,
                self.layer,
                (&mut before[self.i], &mut after[0]),
                self.scale,
            )? {
                self.j += 1;
                continue;
            }
            self.end -= 1;
            if self.j != self.end {
                move_node(self.nodes, self.j, self.end);
            }
            return Ok(true);
        }
        Ok(false)
    }
}

impl LoopItem for LeafMerge<'_> {
    fn run<V: Volumes>(&mut self, volumes: &mut V) -> Result<(), V::Error> {
        while self.i + 1 < self.end {
            if !self.merge_next(volumes)? {
                self.i += 1;
            }
            self.j = self.i + 1;
        }
        Ok(())
    }
}

/// One bucket pair of `TreeSupport3D.cpp:2466`.
/// Stores `(src, dst, merged, dst_end, src_begin)` so a cache miss inside `merge_two`
/// leaves both nodes untouched and the serial replay resumes at that exact pair.
pub(super) struct SetMerge<'a> {
    config: &'a TreeSettings,
    layer: usize,
    scale: CoordinateScale,
    nodes: &'a mut [SupportElementMerging],
    pub(super) dst_end: usize,
    src_begin: usize,
    src_end: usize,
    src: usize,
    dst: usize,
    merged: Option<usize>,
}

impl<'a> SetMerge<'a> {
    pub(super) fn new(
        config: &'a TreeSettings,
        (layer, scale): (usize, CoordinateScale),
        nodes: &'a mut [SupportElementMerging],
        (dst_end, src_begin): (usize, usize),
    ) -> Self {
        let src_end = nodes.len();
        Self {
            config,
            layer,
            scale,
            nodes,
            dst_end,
            src_begin,
            src_end,
            src: src_begin,
            dst: 0,
            merged: None,
        }
    }

    fn merge_source<V: Volumes>(&mut self, volumes: &mut V) -> Result<(), V::Error> {
        while self.dst != self.dst_end {
            let (before, after) = self.nodes.split_at_mut(self.src);
            if !merge_two(
                volumes,
                self.config,
                self.layer,
                (&mut before[self.dst], &mut after[0]),
                self.scale,
            )? {
                self.dst += 1;
                continue;
            }
            self.merged = Some(self.dst);
            self.dst += 1;
            if self.src != self.src_begin {
                move_node(self.nodes, self.src, self.src_begin);
            }
            self.src_begin += 1;
            break;
        }
        Ok(())
    }

    fn merge_remaining<V: Volumes>(
        &mut self,
        volumes: &mut V,
        merged_index: usize,
    ) -> Result<(), V::Error> {
        while self.dst != self.dst_end {
            let (before, after) = self.nodes.split_at_mut(self.dst);
            if !merge_two(
                volumes,
                self.config,
                self.layer,
                (&mut before[merged_index], &mut after[0]),
                self.scale,
            )? {
                self.dst += 1;
                continue;
            }
            self.dst_end -= 1;
            if self.dst != self.dst_end {
                move_node(self.nodes, self.dst, self.dst_end);
            }
        }
        Ok(())
    }
}

impl LoopItem for SetMerge<'_> {
    fn run<V: Volumes>(&mut self, volumes: &mut V) -> Result<(), V::Error> {
        while self.src < self.src_end {
            if self.merged.is_none() {
                self.merge_source(volumes)?;
            }
            if let Some(merged_index) = self.merged {
                self.merge_remaining(volumes, merged_index)?;
            }
            self.src += 1;
            self.dst = 0;
            self.merged = None;
        }
        debug_assert!(self.dst_end <= self.src_begin);
        if self.dst_end == self.src_begin {
            self.dst_end = self.src_end;
        } else {
            while self.src_begin != self.src_end {
                move_node(self.nodes, self.dst_end, self.src_begin);
                self.dst_end += 1;
                self.src_begin += 1;
            }
        }
        Ok(())
    }
}

fn move_node(nodes: &mut [SupportElementMerging], dst: usize, src: usize) {
    let source = &mut nodes[src];
    let moved = SupportElementMerging {
        state: source.state,
        parents: mem::take(&mut source.parents),
        areas: mem::take(&mut source.areas),
        bbox: source.bbox,
    };
    nodes[dst] = moved;
}
