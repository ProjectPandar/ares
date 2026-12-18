// SPDX-License-Identifier:BSL-1.0

use super::{BeachLine, BeachLineIndex, BeachLineNodeKey, BeachLineValueHandle};
use crate::{BvError, InputType, t, tln};
use std::rc::Rc;

impl<I: InputType> BeachLine<I> {
    #[allow(dead_code)]
    pub(crate) fn debug_cmp_all(&self, key: BeachLineNodeKey<I>) {
        use crate::predicate::node_comparison_predicate;
        for (i, (k, _)) in self.beach_line_.borrow().iter().rev().enumerate() {
            t!("#{}:", i);
            let _rv = node_comparison_predicate::node_comparison::<I>(k, &key);
        }
    }

    #[allow(dead_code)]
    pub(crate) fn debug_print_all(&self) -> Result<(), BvError> {
        tln!();
        tln!("beach_line.len()={}", self.beach_line_.borrow().len());
        for (i, (node_key, node_data)) in self.beach_line_.borrow().iter().rev().enumerate() {
            t!(
                "beach_line{} L:{:?},R:{:?}",
                i,
                &node_key.left_site(),
                &node_key.right_site()
            );
            if let Some(data) = node_data.get() {
                if let Some(circle_event) = data.circle_event_ {
                    t!(" -> CircleEvent:{}", circle_event);
                } else {
                    t!(" -> CircleEvent:-");
                }
                t!(", edge:{:?}", data.edge_);
            } else {
                t!(" temporary bisector");
            }
            tln!();
        }
        tln!();
        Ok(())
    }

    pub(crate) fn dbgpa_compat_(
        &self,
        ce: &crate::circle_event::CircleEventQueue,
    ) -> Result<(), BvError> {
        tln!("-----beach_line----{}", self.beach_line_.borrow().len());
        let mut cursor = self.beach_line_.borrow().first();
        let mut i = 0usize;
        while let Some(idx) = cursor {
            let key = *self.beach_line_.borrow().get_k_at(idx).unwrap();
            let handle = BeachLineValueHandle {
                list: Rc::clone(&self.beach_line_),
                index: idx,
            };
            t!("#{}:", i);
            self.dbgpa_compat_node_(&key, &handle, ce)?;
            cursor = self.beach_line_.borrow().next_pos(Some(idx));
            i += 1;
        }
        tln!();
        Ok(())
    }

    pub(crate) fn dbgp_all_cmp(&self) {
        let borrow = self.beach_line_.borrow();
        let mut it1 = borrow.iter().enumerate();
        for it2_v in borrow.iter().enumerate().skip(1) {
            let it1_v = it1.next().unwrap();
            let key1 = it1_v.1.0;
            let key2 = it2_v.1.0;
            t!(
                "key(#{}).partial_cmp(key(#{})) == {:?}",
                it1_v.0,
                it2_v.0,
                key1.partial_cmp(key2).unwrap()
            );
            tln!(
                "\tkey(#{}).partial_cmp(key(#{})) == {:?}",
                it2_v.0,
                it1_v.0,
                key2.partial_cmp(key1).unwrap()
            );
        }
    }

    pub(crate) fn dbgpa_compat_node_(
        &self,
        node_key: &BeachLineNodeKey<I>,
        node_data: &BeachLineValueHandle<I>,
        ce: &crate::circle_event::CircleEventQueue,
    ) -> Result<(), BvError> {
        t!(
            "L:{:?},R:{:?}",
            &node_key.left_site(),
            &node_key.right_site(),
        );
        if let Some(data) = node_data.get() {
            if let Some(circle_event) = data.circle_event_ {
                if ce.is_active(circle_event) {
                    t!(" -> CircleEvent: ");
                    ce.dbg_ce(circle_event);
                } else {
                    t!(" -> CircleEvent=-");
                }
            } else {
                t!(" -> CircleEvent=-");
            }
            t!(",e={:?}", data.edge_);
        } else {
            t!(" Temporary bisector");
        }
        tln!();
        Ok(())
    }
}

#[allow(dead_code)]
#[inline(always)]
pub(crate) fn debug_print_bli_id(value: Option<BeachLineIndex>) -> String {
    if let Some(value) = value {
        value.to_string()
    } else {
        String::from("-")
    }
}
