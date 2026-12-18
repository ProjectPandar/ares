// SPDX-License-Identifier:BSL-1.0

// Boost.Polygon library detail/voronoi_structures.hpp header file
//
//          Copyright Andrii Sydorchuk 2010-2012.
// Distributed under the Boost Software License, Version 1.0.
//    (See accompanying file LICENSE_1_0.txt or copy at
//          http://www.boost.org/LICENSE_1_0.txt)
//
// Ported from C++ boost 1.76.0 to Rust in 2020/2021, 2025 by Eadf (github.com/eadf)

//! The data structures needed for the beachline.

use crate::InputType;
use crate::circle_event::CircleEventIndex;
use crate::prelude::*;
use crate::site_event as vse;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

mod beach_line_impl;
mod cursor;
#[cfg(feature = "console_debug")]
mod debug;
mod rbtree;
mod trait_impl;

pub(crate) type BeachLineIndex = rbtree::Index;
pub(crate) type BeachLineCell = Cell<Option<BeachLineNodeData>>;
pub(crate) type BeachLineTree<I> = rbtree::RbTree<BeachLineNodeKey<I>, BeachLineCell>;

/// Lightweight handle to a node's inline `Cell<Option<BeachLineNodeData>>` inside
/// `RbTree` (eliminating per-arc `Rc<Cell<...>>` heap allocations).
#[derive(Clone)]
pub struct BeachLineValueHandle<I: InputType> {
    pub(crate) list: Rc<RefCell<BeachLineTree<I>>>,
    pub(crate) index: BeachLineIndex,
}

/// Container for `BeachLineNodeKey` and inline `BeachLineNodeData`.
pub struct BeachLine<I: InputType> {
    pub(crate) beach_line_: Rc<RefCell<BeachLineTree<I>>>,
}

/// Represents a bisector node made by two arcs that correspond to the left
/// and right sites.
#[derive(Copy, Clone)]
pub struct BeachLineNodeKey<I: InputType> {
    pub(crate) left_site_: vse::SiteEvent<I>,
    pub(crate) right_site_: vse::SiteEvent<I>,
}

/// Represents edge data structure from the Voronoi output associated with a
/// beach line bisector.
#[derive(Copy, Clone)]
pub struct BeachLineNodeData {
    pub(crate) circle_event_: Option<CircleEventIndex>,
    pub(crate) edge_: EdgeIndex,
}

/// Bidirectional cursor over `BeachLine` emulating a C++ `std::map::iterator`.
#[derive(Clone)]
pub(crate) struct BeachlineCursor<I: InputType> {
    pub(crate) current: Option<BeachLineIndex>,
    pub(crate) list: Rc<RefCell<BeachLineTree<I>>>,
}

#[cfg(test)]
mod tests {
    mod common;
    mod test1;
    mod test2;
    mod test3;
}
