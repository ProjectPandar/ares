// SPDX-License-Identifier:BSL-1.0

// Boost.Polygon library detail/voronoi_structures.hpp header file

//          Copyright Andrii Sydorchuk 2010-2012.
// Distributed under the Boost Software License, Version 1.0.
//    (See accompanying file LICENSE_1_0.txt or copy at
//          http://www.boost.org/LICENSE_1_0.txt)

use super::{CircleEvent, CircleEventIndex};
#[cfg(feature = "console_debug")]
use crate::tln;
use crate::{BvError, GrowingVob, VobU32};

pub(crate) struct CircleEventQueue {
    /// Heap entries stored inline. Inactive entries stay in the heap until popped.
    ce_by_order_: Vec<CircleEvent>,
    #[cfg(any(debug_assertions, feature = "console_debug"))]
    ce_by_id_: rustc_hash::FxHashMap<u32, CircleEvent>,
    c_list_next_free_index_: CircleEventIndex,
    inactive_circle_ids_: VobU32, // Circle events turned inactive
}

impl Default for CircleEventQueue {
    fn default() -> CircleEventQueue {
        Self {
            ce_by_order_: Vec::new(),
            #[cfg(any(debug_assertions, feature = "console_debug"))]
            ce_by_id_: rustc_hash::FxHashMap::default(),
            c_list_next_free_index_: CircleEventIndex(0),
            inactive_circle_ids_: VobU32::fill(128),
        }
    }
}

impl CircleEventQueue {
    #[inline]
    pub(crate) fn is_empty(&self) -> bool {
        self.ce_by_order_.is_empty()
    }

    #[inline(always)]
    pub(crate) fn peek(&self) -> Option<&CircleEvent> {
        self.ce_by_order_.first()
    }

    #[cfg(feature = "ce_corruption_check")]
    pub(crate) fn ce_corruption_check(&self) {
        if self.ce_by_order_.len() >= 2 {
            let first_ce = &self.ce_by_order_[0];
            let second_ce = &self.ce_by_order_[self.better_child(1)];

            if !first_ce.precedes(second_ce) {
                println!("*************************************************");
                println!("topmost CE does not strictly precede its best child.");
                println!("topmost CE :{:?}", first_ce);
                println!("best child CE :{:?}", second_ce);
            }
        }
    }

    fn sift_up(&mut self, mut position: usize) {
        while position > 0 {
            let parent = (position - 1) / 2;
            if !self.ce_by_order_[position].precedes(&self.ce_by_order_[parent]) {
                break;
            }
            self.ce_by_order_.swap(parent, position);
            position = parent;
        }
    }

    fn better_child(&self, left: usize) -> usize {
        let right = left + 1;
        if right < self.ce_by_order_.len()
            && !self.ce_by_order_[left].precedes(&self.ce_by_order_[right])
        {
            right
        } else {
            left
        }
    }

    fn pop_first(&mut self) -> Option<CircleEvent> {
        if self.is_empty() {
            return None;
        }
        let first = self.ce_by_order_.swap_remove(0);
        // libstdc++ __adjust_heap promotes children to the bottom (right on ties)
        // before sifting the saved tail up. Stopping early on equality changes future pops.
        let mut position = 0;
        while position < self.ce_by_order_.len() / 2 {
            let child = self.better_child(2 * position + 1);
            self.ce_by_order_.swap(position, child);
            position = child;
        }
        self.sift_up(position);
        Some(first)
    }

    pub(crate) fn pop_inactive_at_top(&mut self) -> Result<(), BvError> {
        while !self.is_empty() {
            if let Some(peek) = self.peek() {
                if let Some(peek) = peek.get_index() {
                    //dbg!(peek);
                    if !self.is_active(peek) {
                        self.pop_and_destroy()?;
                        continue;
                    }
                } else {
                    return Err(BvError::InternalError(format!(
                        "Circle event had no id {}:{}",
                        file!(),
                        line!()
                    )));
                }
            }
            break;
        }
        #[cfg(debug_assertions)]
        if self.ce_by_id_.len() != self.ce_by_order_.len() {
            return Err(BvError::InternalError(format!(
                "The two circle event lists should always be of the same size. {}:{}",
                file!(),
                line!()
            )));
        }
        Ok(())
    }

    /// Was named pop in C++, but it was never used to actually get the item, only to destroy it
    pub(crate) fn pop_and_destroy(&mut self) -> Result<(), BvError> {
        if let Some(circle) = self.pop_first() {
            if let Some(circle_id) = circle.index_ {
                #[cfg(any(debug_assertions, feature = "console_debug"))]
                {
                    let _ = self.ce_by_id_.remove(&circle_id.0);
                }
                self.inactive_circle_ids_.set_grow(circle_id.usize(), true);
            } else {
                return Err(BvError::InternalError(format!(
                    "circle event lists corruption, circle event id {:?} not found {}:{}",
                    circle.index_,
                    file!(),
                    line!()
                )));
            }
        }
        #[cfg(debug_assertions)]
        if self.ce_by_id_.len() != self.ce_by_order_.len() {
            return Err(BvError::InternalError(format!(
                "The two circle event lists should always be of the same size. {}:{}",
                file!(),
                line!()
            )));
        }
        Ok(())
    }

    #[allow(dead_code)]
    pub(crate) fn clear(&mut self) {
        self.ce_by_order_.clear();
        #[cfg(any(debug_assertions, feature = "console_debug"))]
        self.ce_by_id_.clear();
        self.inactive_circle_ids_ = {
            let mut cids = VobU32::fill(512);
            cids.resize(512, false);
            cids
        }
    }

    /// Take ownership of the circle event,
    /// Update index
    /// return the `CircleEventIndex` of the inserted element
    pub(crate) fn associate_and_push(&mut self, mut ce: CircleEvent) -> CircleEventIndex {
        let circle_event_id = self.c_list_next_free_index_;
        // set the correct index on the circle event
        ce.set_index(circle_event_id);
        #[cfg(any(debug_assertions, feature = "console_debug"))]
        {
            let _ = self.ce_by_id_.insert(circle_event_id.0, ce.clone());
        }

        self.ce_by_order_.push(ce);
        self.sift_up(self.ce_by_order_.len() - 1);
        self.c_list_next_free_index_.increment();
        circle_event_id
    }

    #[inline(always)]
    pub(crate) fn is_active(&self, circle_event_id: CircleEventIndex) -> bool {
        !self.inactive_circle_ids_.get_f(circle_event_id.usize())
    }

    pub(crate) fn deactivate(&mut self, circle_event_id: Option<CircleEventIndex>) {
        #[cfg(not(feature = "console_debug"))]
        if let Some(circle_event_id) = circle_event_id {
            self.inactive_circle_ids_
                .set_grow(circle_event_id.usize(), true);
        }
        #[cfg(feature = "console_debug")]
        if let Some(circle_event_id) = circle_event_id {
            if !self.inactive_circle_ids_.get_f(circle_event_id.usize()) {
                if self.ce_by_id_.contains_key(&circle_event_id.0) {
                    tln!("deactivate {:?}", self.ce_by_id_[&circle_event_id.0]);
                } else {
                    tln!("circle {} not present", circle_event_id);
                }
                self.inactive_circle_ids_
                    .set_grow(circle_event_id.usize(), true);
            }
        }
    }

    pub(crate) fn top(&self) -> Result<Option<&CircleEvent>, BvError> {
        let c = self.peek();
        if let Some(cc) = c {
            let id = cc.index_.unwrap();
            if !self.is_active(id) {
                return Err(BvError::InternalError(format!(
                    "Tried to use an inactive circle event {}, {}:{}",
                    id.0,
                    file!(),
                    line!()
                )));
            }
        }
        Ok(c)
    }

    #[cfg(feature = "console_debug")]
    pub(crate) fn dbg_ce(&self, cei: CircleEventIndex) {
        if let Some(ce) = self.ce_by_id_.get(&cei.0) {
            print!("{:?}", ce);
        } else {
            print!("{}: not found", cei);
        }
    }

    /// Returns the number of circle events (both active and inactive)
    /// Only used by test code.
    #[allow(dead_code)]
    #[cfg(any(test, feature = "console_debug"))]
    pub(crate) fn len(&self) -> usize {
        self.ce_by_order_.len()
    }
}
