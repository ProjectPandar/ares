// SPDX-License-Identifier:BSL-1.0

use super::{
    BeachLineIndex, BeachLineNodeKey, BeachLineTree, BeachLineValueHandle, BeachlineCursor,
};
use crate::{BvError, InputType};
use std::cell::RefCell;
use std::rc::Rc;

#[cold]
#[inline(never)]
fn cursor_index_error(msg: &'static str) -> BvError {
    BvError::IndexError(msg.to_owned())
}

impl<I: InputType> BeachlineCursor<I> {
    #[allow(dead_code)]
    pub(crate) fn new_1(list: Rc<RefCell<BeachLineTree<I>>>) -> Result<Self, BvError> {
        let head = list.borrow().first();
        Ok(Self {
            current: head,
            list,
        })
    }

    #[inline(always)]
    pub(crate) fn new_2(
        list: Rc<RefCell<BeachLineTree<I>>>,
        pos: BeachLineIndex,
    ) -> Result<Self, BvError> {
        Ok(Self {
            current: Some(pos),
            list,
        })
    }

    #[inline(always)]
    pub fn current(&self) -> Option<BeachLineIndex> {
        self.current
    }

    #[inline(always)]
    pub fn current_must_be_valid(&self) -> Result<BeachLineIndex, BvError> {
        self.current
            .ok_or_else(|| cursor_index_error("current_must_be_valid: was None"))
    }

    #[inline(always)]
    pub fn new_from_index(
        list: Rc<RefCell<BeachLineTree<I>>>,
        current: Option<BeachLineIndex>,
    ) -> Result<Self, BvError> {
        if current.is_some() {
            Ok(Self { current, list })
        } else {
            Err(cursor_index_error("new_from_index: was None"))
        }
    }

    #[inline(always)]
    pub fn get_k(&self) -> Result<BeachLineNodeKey<I>, BvError> {
        let Some(current) = self.current else {
            return Err(cursor_index_error("get_k: current was None"));
        };
        let list = self.list.borrow();
        list.get_k_at(current)
            .copied()
            .ok_or_else(|| cursor_index_error("get_k: missing node"))
    }

    #[inline(always)]
    pub fn get_v(&self) -> Result<BeachLineValueHandle<I>, BvError> {
        let Some(current) = self.current else {
            return Err(cursor_index_error("get_v: current was None"));
        };
        if !self.list.borrow().is_pos_valid(Some(current)) {
            return Err(cursor_index_error("get_v: invalid node"));
        }
        Ok(BeachLineValueHandle {
            list: Rc::clone(&self.list),
            index: current,
        })
    }

    #[allow(clippy::should_implement_trait)]
    #[inline(always)]
    pub fn next(&mut self) -> Result<(), BvError> {
        self.current = self.list.borrow().next_pos(self.current);
        Ok(())
    }

    #[inline(always)]
    pub fn prev(&mut self) -> Result<(), BvError> {
        self.current = self.list.borrow().prev_pos(self.current);
        Ok(())
    }

    #[allow(dead_code)]
    #[inline(always)]
    pub fn move_to_head(&mut self) -> Result<(), BvError> {
        self.current = self.list.borrow().first();
        Ok(())
    }

    #[allow(dead_code)]
    #[inline(always)]
    pub fn move_to_tail(&mut self) -> Result<(), BvError> {
        self.current = self.list.borrow().last();
        Ok(())
    }

    #[inline(always)]
    pub fn is_ok(&self) -> Result<bool, BvError> {
        Ok(self.list.borrow().is_pos_valid(self.current))
    }

    #[inline(always)]
    pub fn is_at_head(&self) -> Result<bool, BvError> {
        Ok(self.list.borrow().is_at_first(self.current))
    }

    #[allow(dead_code)]
    #[inline(always)]
    pub fn is_at_tail(&self) -> Result<bool, BvError> {
        Ok(self.list.borrow().is_at_last(self.current))
    }

    #[inline(always)]
    pub fn replace_key(&mut self, new_key: BeachLineNodeKey<I>) -> Result<BeachLineIndex, BvError> {
        let Some(current) = self.current else {
            return Err(cursor_index_error("replace_key: current was None"));
        };
        self.list
            .borrow_mut()
            .change_key_of_node(current, new_key)
            .ok_or_else(|| cursor_index_error("replace_key: invalid index"))
    }

    #[inline(always)]
    pub fn remove_current(&mut self) -> Result<(), BvError> {
        if self.current.is_some() {
            let _ = self.list.borrow_mut().remove_by_index(&mut self.current);
        }
        Ok(())
    }

    #[inline(always)]
    pub fn lower_bound(
        list: Rc<RefCell<BeachLineTree<I>>>,
        key: BeachLineNodeKey<I>,
    ) -> Result<Self, BvError> {
        let position = list.borrow().lower_bound(&key);
        Ok(Self {
            list,
            current: position,
        })
    }
}
