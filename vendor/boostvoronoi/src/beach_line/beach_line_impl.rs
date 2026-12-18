// SPDX-License-Identifier:BSL-1.0

use super::{
    BeachLine, BeachLineIndex, BeachLineNodeData, BeachLineNodeKey, BeachLineValueHandle,
    BeachlineCursor,
};
#[cfg(feature = "console_debug")]
use crate::t;
use crate::{BvError, InputType};
use std::cell::Cell;
use std::rc::Rc;

impl<I: InputType> BeachLineValueHandle<I> {
    #[inline(always)]
    pub fn get(&self) -> Option<BeachLineNodeData> {
        self.list.borrow().get_v_at(self.index).and_then(Cell::get)
    }

    #[inline(always)]
    pub fn set(&self, val: Option<BeachLineNodeData>) {
        if let Some(cell) = self.list.borrow().get_v_at(self.index) {
            cell.set(val);
        }
    }

    #[inline(always)]
    pub fn replace(&self, val: Option<BeachLineNodeData>) -> Option<BeachLineNodeData> {
        self.list
            .borrow()
            .get_v_at(self.index)
            .and_then(|cell| cell.replace(val))
    }
}

impl<I: InputType> BeachLine<I> {
    #[cfg(feature = "console_debug")]
    #[inline(always)]
    pub(crate) fn len(&self) -> usize {
        self.beach_line_.borrow().len()
    }

    #[inline(always)]
    pub(crate) fn is_empty(&self) -> bool {
        self.beach_line_.borrow().is_empty()
    }

    #[inline(always)]
    pub(crate) fn get_pointer(
        &self,
        new_key_id: BeachLineIndex,
    ) -> Result<BeachlineCursor<I>, BvError> {
        BeachlineCursor::new_from_index(Rc::clone(&self.beach_line_), Some(new_key_id))
    }

    #[inline(always)]
    pub(crate) fn last(&self) -> Result<BeachlineCursor<I>, BvError> {
        let last = self.beach_line_.borrow().last();
        BeachlineCursor::new_from_index(Rc::clone(&self.beach_line_), last)
    }

    #[inline(always)]
    pub(crate) fn last_position(&self) -> Option<BeachLineIndex> {
        self.beach_line_.borrow().last()
    }

    #[cfg(not(feature = "console_debug"))]
    #[inline]
    pub(crate) fn insert(
        &mut self,
        position: Option<BeachLineIndex>,
        key: BeachLineNodeKey<I>,
        data: Option<BeachLineNodeData>,
    ) -> Result<(BeachLineNodeKey<I>, BeachLineIndex), BvError> {
        let cell = Cell::new(data);
        let node_index = if let Some(position) = position {
            self.beach_line_
                .borrow_mut()
                .insert_with_hint(key, cell, position)
        } else {
            self.beach_line_.borrow_mut().insert(key, cell)
        };
        Ok((key, node_index))
    }

    #[cfg(feature = "console_debug")]
    pub(crate) fn insert(
        &mut self,
        position: Option<BeachLineIndex>,
        key: BeachLineNodeKey<I>,
        data: BeachLineNodeData,
        _ce: &crate::circle_event::CircleEventQueue,
    ) -> Result<(BeachLineNodeKey<I>, BeachLineIndex), BvError> {
        let cell = Cell::new(Some(data));
        let node_index = if let Some(position) = position {
            let rv = self
                .beach_line_
                .borrow_mut()
                .insert_with_hint(key, cell, position);
            t!("inserted beach_line_1:");
            rv
        } else {
            let rv = self.beach_line_.borrow_mut().insert(key, cell);
            t!("inserted beach_line_2:");
            rv
        };
        let handle = BeachLineValueHandle {
            list: Rc::clone(&self.beach_line_),
            index: node_index,
        };
        self.dbgpa_compat_node_(&key, &handle, _ce)?;
        Ok((key, node_index))
    }

    #[cfg(not(feature = "console_debug"))]
    #[inline]
    pub(crate) fn insert_2(
        &mut self,
        key: BeachLineNodeKey<I>,
    ) -> Result<(BeachLineNodeKey<I>, BeachLineIndex), BvError> {
        let node_index = self.beach_line_.borrow_mut().insert(key, Cell::new(None));
        Ok((key, node_index))
    }

    #[cfg(feature = "console_debug")]
    pub(crate) fn insert_2(
        &mut self,
        key: BeachLineNodeKey<I>,
        _ce: &crate::circle_event::CircleEventQueue,
    ) -> Result<(BeachLineNodeKey<I>, BeachLineIndex), BvError> {
        let node_index = self.beach_line_.borrow_mut().insert(key, Cell::new(None));
        t!("inserted beach_line_2:");
        let handle = BeachLineValueHandle {
            list: Rc::clone(&self.beach_line_),
            index: node_index,
        };
        let _ = self.dbgpa_compat_node_(&key, &handle, _ce);
        Ok((key, node_index))
    }

    #[inline(always)]
    pub fn clear(&mut self) {
        self.beach_line_.borrow_mut().clear();
    }

    #[inline]
    pub(crate) fn get_node(
        &self,
        beachline_index: &BeachLineIndex,
    ) -> Result<(BeachLineNodeKey<I>, BeachLineValueHandle<I>), BvError> {
        let key = {
            let bl = self.beach_line_.borrow();
            let Some(k) = bl.get_k_at(*beachline_index) else {
                return Err(missing_node_error(*beachline_index));
            };
            *k
        };
        Ok((
            key,
            BeachLineValueHandle {
                list: Rc::clone(&self.beach_line_),
                index: *beachline_index,
            },
        ))
    }

    #[inline(always)]
    pub(crate) fn lower_bound(
        &self,
        key: BeachLineNodeKey<I>,
    ) -> Result<BeachlineCursor<I>, BvError> {
        BeachlineCursor::lower_bound(Rc::clone(&self.beach_line_), key)
    }
}

#[cold]
#[inline(never)]
fn missing_node_error(index: BeachLineIndex) -> BvError {
    BvError::InternalError(format!(
        "Tried to retrieve a beach line node that doesn't exist. Id:{index}"
    ))
}

impl<I: InputType> BeachLineNodeKey<I> {
    #[inline(always)]
    pub fn new_1(new_site: crate::site_event::SiteEvent<I>) -> Self {
        Self {
            left_site_: new_site,
            right_site_: new_site,
        }
    }

    #[inline(always)]
    pub fn new_2(
        left_site: crate::site_event::SiteEvent<I>,
        right_site: crate::site_event::SiteEvent<I>,
    ) -> Self {
        Self {
            left_site_: left_site,
            right_site_: right_site,
        }
    }

    #[inline(always)]
    pub(crate) fn left_site(&self) -> &crate::site_event::SiteEvent<I> {
        &self.left_site_
    }

    #[inline(always)]
    pub(crate) fn right_site(&self) -> &crate::site_event::SiteEvent<I> {
        &self.right_site_
    }

    #[inline(always)]
    pub(crate) fn set_right_site(&mut self, site: &crate::site_event::SiteEvent<I>) {
        self.right_site_ = *site;
    }
}

impl BeachLineNodeData {
    #[inline(always)]
    pub fn new_1(new_edge: crate::diagram::EdgeIndex) -> Self {
        Self {
            circle_event_: None,
            edge_: new_edge,
        }
    }

    #[inline(always)]
    pub fn get_circle_event_id(&self) -> Option<crate::circle_event::CircleEventIndex> {
        self.circle_event_
    }

    #[inline(always)]
    pub(crate) fn set_circle_event_id(
        &mut self,
        circle_event: Option<crate::circle_event::CircleEventIndex>,
    ) {
        self.circle_event_ = circle_event;
    }

    #[inline(always)]
    pub(crate) fn edge_id(&self) -> crate::diagram::EdgeIndex {
        self.edge_
    }

    #[inline(always)]
    pub(crate) fn set_edge_id(&mut self, new_edge: crate::diagram::EdgeIndex) {
        self.edge_ = new_edge;
    }
}
