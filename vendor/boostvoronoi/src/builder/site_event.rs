use super::Builder;
use crate::beach_line::{self as vb, BeachlineCursor};
use crate::diagram as vd;
use crate::site_event as vse;
#[cfg(feature = "console_debug")]
use crate::t;
use crate::{BvError, InputType, tln};
use std::rc::Rc;

impl<I: InputType> Builder<I> {
    fn pop_completed_endpoints(&mut self, site_event: &vse::SiteEvent<I>) -> Result<(), BvError> {
        while !self.end_points_.is_empty()
            // we checked with !is_empty(), unwrap is safe
            && self.end_points_.peek().unwrap().site() == site_event.point0()
        {
            // we checked with !is_empty(), unwrap is safe
            let b_it = self.end_points_.pop().unwrap();
            let mut b_it = BeachlineCursor::new_2(
                Rc::clone(&self.beach_line_.beach_line_),
                *b_it.beachline_index(),
            )?;
            #[cfg(feature = "console_debug")]
            {
                self.beach_line_.dbgpa_compat_(&self.circle_events_)?;
                t!("erasing beach_line:");
                self.beach_line_.dbgpa_compat_node_(
                    &b_it.get_k()?,
                    &b_it.get_v()?,
                    &self.circle_events_,
                )?;
            }
            b_it.remove_current()?;
            #[cfg(feature = "console_debug")]
            {
                self.beach_line_.dbgpa_compat_(&self.circle_events_)?;
            }
        }
        Ok(())
    }

    fn scan_segment_group(
        &self,
        site_event: &vse::SiteEvent<I>,
        mut last_index: vse::SiteEventIndexType,
    ) -> vse::SiteEventIndexType {
        let mut last = self.site_events_.get(last_index as usize);
        while (last_index as usize) < self.site_events_.len()
            && last.is_some()
            // we checked with is_some(), unwrap is safe
            && last.unwrap().is_segment()
            && last.unwrap().point0() == site_event.point0()
        {
            last_index += 1;
            last = self.site_events_.get(last_index as usize);
        }
        last_index
    }

    fn locate_site_event(
        &mut self,
        site_event_iterator_: vse::SiteEventIndexType,
    ) -> Result<(BeachlineCursor<I>, vse::SiteEventIndexType), BvError> {
        let site_event = *self
            .site_events_
            .get(site_event_iterator_ as usize)
            .ok_or_else(|| {
                BvError::InternalError(format!(
                    "Could not get a site event from list. {}{}",
                    file!(),
                    line!()
                ))
            })?;
        tln!("processing site:{}", site_event);

        let mut last_index = site_event_iterator_ + 1;
        if !site_event.is_segment() {
            self.pop_completed_endpoints(&site_event)?;
        } else {
            last_index = self.scan_segment_group(&site_event, last_index);
        }

        // Find the node in the binary search tree with left arc lying above the new site point.
        let new_key = vb::BeachLineNodeKey::<I>::new_1(site_event);
        tln!("\nbeach_line_.lower_bound key  : {:?} ", site_event);
        let right_it = self.beach_line_.lower_bound(new_key)?;
        #[cfg(feature = "console_debug")]
        {
            if right_it.is_ok()? {
                tln!("beach_line_.lower_bound found: {:?}: \n", right_it.get_k()?);
            } else {
                tln!("beach_line_.lower_bound found: Nothing (not an error)\n");
            }
        }
        Ok((right_it, last_index))
    }

    fn insert_site_into_beach_line(
        &mut self,
        mut site_event: vse::SiteEvent<I>,
        right_it: BeachlineCursor<I>,
        output: &mut vd::Diagram,
    ) -> Result<BeachlineCursor<I>, BvError> {
        // Do further processing depending on the above node position.
        // For any two neighboring nodes the second site of the first node
        // is the same as the first site of the second node.
        if !right_it.is_ok()? {
            // The above arc corresponds to the second arc of the last node.
            let left_it = self.beach_line_.last()?;
            let site_arc = *(left_it.get_k()?.right_site());
            let right_it_idx =
                self.insert_new_arc((site_arc, site_arc), site_event, right_it.current(), output)?;
            let next_right = self.beach_line_.get_pointer(right_it_idx)?;
            let key = left_it.get_k()?;
            self.activate_circle_event(
                *(key.left_site()),
                *(key.right_site()),
                site_event,
                right_it_idx,
            )?;
            return Ok(next_right);
        }

        if right_it.is_at_head()? {
            // The above arc corresponds to the first site of the first node.
            let site_arc = *right_it.get_k()?.left_site();
            let new_key_id =
                self.insert_new_arc((site_arc, site_arc), site_event, right_it.current(), output)?;
            let left_it = self.beach_line_.get_pointer(new_key_id)?;
            if site_event.is_segment() {
                let _ = site_event.inverse();
            }
            self.activate_circle_event(
                site_event,
                *(right_it.get_k()?.left_site()),
                *(right_it.get_k()?.right_site()),
                right_it.current_must_be_valid()?,
            )?;
            return Ok(left_it);
        }

        let key = right_it.get_k()?;
        let (site_arc2, site3) = (*key.left_site(), *key.right_site());
        self.deactivate_circle_event(&right_it)?;

        let mut left_it = right_it.clone();
        left_it.prev()?;
        let site_arc1 = *(left_it.get_k()?.right_site());
        let site1 = *(left_it.get_k()?.left_site());

        let new_node_it = self.insert_new_arc(
            (site_arc1, site_arc2),
            site_event,
            right_it.current(),
            output,
        )?;
        self.activate_circle_event(site1, site_arc1, site_event, new_node_it)?;
        if site_event.is_segment() {
            let _ = site_event.inverse();
        }
        self.activate_circle_event(
            site_event,
            site_arc2,
            site3,
            right_it.current_must_be_valid()?,
        )?;
        self.beach_line_.get_pointer(new_node_it)
    }

    pub(crate) fn process_site_event(
        &mut self,
        site_event_iterator_: &mut vse::SiteEventIndexType,
        output: &mut vd::Diagram,
    ) -> Result<(), BvError> {
        #[cfg(feature = "console_debug")]
        {
            if self.debug_site_counter_ >= 109 {
                print!("");
            }
            self.debug_site_counter_ += 1;
        }
        let (mut right_it, last_index) = self.locate_site_event(*site_event_iterator_)?;
        #[cfg(feature = "console_debug")]
        {
            let debug_range = 999999;
            if self.debug_circle_counter_ >= debug_range
                && self.debug_circle_counter_ <= debug_range + 2
            {
                self.beach_line_.dbgpa_compat_(&self.circle_events_)?;
            }
        }
        while *site_event_iterator_ != last_index {
            let site_event = self.site_events_[*site_event_iterator_ as usize];
            right_it = self.insert_site_into_beach_line(site_event, right_it, output)?;
            *site_event_iterator_ += 1;
        }
        Ok(())
    }
}
