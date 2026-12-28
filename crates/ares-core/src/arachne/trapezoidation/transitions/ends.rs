use crate::arachne::skeletal::{EdgeId, TransitionEnd, TransitionMiddle};

use super::{SkeletalTrapezoidation, point_distance};

#[derive(Clone, Copy)]
struct TransitionEndSearch {
    start_position: i64,
    end_position: i64,
    transition_half_length: i64,
    start_rest: f64,
    end_rest: f64,
    lower_bead_count: i32,
}

#[derive(Clone, Copy)]
struct GoingDownSearch {
    traveled_distance: i64,
    maximum_distance: i64,
    lower_bead_count: i64,
}

impl SkeletalTrapezoidation<'_> {
    pub(super) fn generate_all_transition_ends(&mut self) {
        let edges = self.graph.active_edges().collect::<Vec<_>>();
        for edge in edges {
            let Some(storage_id) = self.graph.edge(edge).data.transitions() else {
                continue;
            };
            let len = self.transition_storage[storage_id.index()].len();
            if len == 0 {
                continue;
            }
            let from = self.graph.edge(edge).from.unwrap();
            let to = self.graph.edge(edge).to.unwrap();
            assert!(
                self.graph.node(from).data.distance_to_boundary
                    <= self.graph.node(to).data.distance_to_boundary
            );
            for idx in 0..len {
                let transition = self.transition_storage[storage_id.index()][idx];
                self.generate_transition_ends(edge, transition);
            }
        }
    }

    fn generate_transition_ends(&mut self, edge: EdgeId, middle: TransitionMiddle) {
        let from = self.graph.edge(edge).from.unwrap();
        let to = self.graph.edge(edge).to.unwrap();
        let edge_length = point_distance(self.graph.node(from).point, self.graph.node(to).point);
        let lower_bead_count = i64::from(middle.lower_bead_count);
        let transition_length = self.beading_strategy.transitioning_length(lower_bead_count);
        let anchor_f32 = self
            .beading_strategy
            .transition_anchor_pos(lower_bead_count);
        let anchor = f64::from(anchor_f32);

        // SkeletalTrapezoidation.cpp:1084 multiplies float * int64_t in float.
        let lower_half_length = (anchor_f32 * transition_length as f32) as i64;
        let twin = self.graph.edge(edge).twin.unwrap();
        self.generate_transition_end(
            twin,
            TransitionEndSearch {
                start_position: edge_length - middle.pos,
                end_position: edge_length - middle.pos + lower_half_length,
                transition_half_length: lower_half_length,
                start_rest: anchor,
                end_rest: 0.0,
                lower_bead_count: middle.lower_bead_count,
            },
        );

        let upper_half_length = ((1.0 - anchor) * transition_length as f64) as i64;
        self.generate_transition_end(
            edge,
            TransitionEndSearch {
                start_position: middle.pos,
                end_position: middle.pos + upper_half_length,
                transition_half_length: upper_half_length,
                start_rest: anchor,
                end_rest: 1.0,
                lower_bead_count: middle.lower_bead_count,
            },
        );
    }

    fn generate_transition_end(&mut self, edge: EdgeId, search: TransitionEndSearch) -> bool {
        let from = self.graph.edge(edge).from.unwrap();
        let to = self.graph.edge(edge).to.unwrap();
        let edge_length = point_distance(self.graph.node(from).point, self.graph.node(to).point);
        assert!(search.start_position <= edge_length);
        assert!(self.graph.edge(edge).data.is_central());

        if search.end_position > edge_length {
            return self.continue_transition_end(edge, edge_length, search);
        }

        let (upward_edge, position) = if self.graph.edge_is_upward(edge) {
            (edge, search.end_position)
        } else {
            (
                self.graph.edge(edge).twin.unwrap(),
                edge_length - search.end_position,
            )
        };
        let storage_id = self.ensure_transition_end_storage(upward_edge);
        let transition_end =
            TransitionEnd::new(position, search.lower_bead_count, search.end_rest == 0.0);
        let ends = &mut self.transition_end_storage[storage_id.index()];
        if ends.first().is_some_and(|first| position < first.pos) {
            ends.insert(0, transition_end);
        } else {
            ends.push(transition_end);
        }
        false
    }

    fn continue_transition_end(
        &mut self,
        edge: EdgeId,
        edge_length: i64,
        search: TransitionEndSearch,
    ) -> bool {
        // SkeletalTrapezoidation.cpp:1129 rounds `rest` to float before passing it recursively.
        let rest = (search.end_rest
            - (search.start_rest - search.end_rest) * (search.end_position - edge_length) as f64
                / (search.start_position - search.end_position) as f64) as f32;
        let rest_f64 = f64::from(rest);
        assert!(rest_f64 >= search.start_rest.min(search.end_rest));
        assert!(rest_f64 <= search.start_rest.max(search.end_rest));

        let central_edge_count = self.central_outgoing_edge_count(edge);
        let going_up = search.end_rest > search.start_rest;
        let stop = self.graph.edge(edge).twin.unwrap();
        let mut next = self.graph.edge(edge).next;
        let mut is_only_going_down = true;
        let mut has_recursed = false;
        while let Some(outgoing) = next {
            if outgoing == stop {
                break;
            }
            let twin = self.graph.edge(outgoing).twin.unwrap();
            next = self.graph.edge(twin).next;
            if !self.graph.edge(outgoing).data.is_central() {
                continue;
            }
            if central_edge_count > 1
                && going_up
                && self.is_going_down(
                    outgoing,
                    GoingDownSearch {
                        traveled_distance: 0,
                        maximum_distance: search.end_position - edge_length
                            + search.transition_half_length,
                        lower_bead_count: i64::from(search.lower_bead_count),
                    },
                )
            {
                continue;
            }
            is_only_going_down &= self.generate_transition_end(
                outgoing,
                TransitionEndSearch {
                    start_position: 0,
                    end_position: search.end_position - edge_length,
                    start_rest: rest_f64,
                    ..search
                },
            );
            has_recursed = true;
        }
        if search.end_rest <= search.start_rest || (has_recursed && !is_only_going_down) {
            let to = self.graph.edge(edge).to.unwrap();
            self.graph.node_mut(to).data.transition_ratio = rest;
            self.graph.node_mut(to).data.bead_count = i64::from(search.lower_bead_count);
        }
        is_only_going_down
    }

    fn central_outgoing_edge_count(&self, edge: EdgeId) -> usize {
        let stop = self.graph.edge(edge).twin.unwrap();
        let mut next = self.graph.edge(edge).next;
        let mut count = 0;
        while let Some(outgoing) = next {
            if outgoing == stop {
                break;
            }
            let twin = self.graph.edge(outgoing).twin.unwrap();
            next = self.graph.edge(twin).next;
            count += usize::from(self.graph.edge(outgoing).data.is_central());
        }
        count
    }

    fn is_going_down(&self, outgoing: EdgeId, search: GoingDownSearch) -> bool {
        let from = self.graph.edge(outgoing).from.unwrap();
        let to = self.graph.edge(outgoing).to.unwrap();
        if self.graph.node(to).data.distance_to_boundary == 0 {
            return true;
        }
        let is_upward = self.graph.node(to).data.distance_to_boundary
            >= self.graph.node(from).data.distance_to_boundary;
        let upward_edge = if is_upward {
            outgoing
        } else {
            self.graph.edge(outgoing).twin.unwrap()
        };
        if self.graph.node(to).data.bead_count > search.lower_bead_count + 1 {
            assert!(
                self.graph
                    .edge(upward_edge)
                    .data
                    .transitions()
                    .is_some_and(|id| !self.transition_storage[id.index()].is_empty())
            );
            return false;
        }

        let length = point_distance(self.graph.node(from).point, self.graph.node(to).point);
        if self.has_nearby_down_transition(upward_edge, is_upward, length, search) {
            return true;
        }
        if search.traveled_distance + length > search.maximum_distance {
            return false;
        }
        let to_data = &self.graph.node(to).data;
        if to_data.bead_count <= search.lower_bead_count
            && !(to_data.bead_count == search.lower_bead_count && to_data.transition_ratio > 0.0)
        {
            return true;
        }

        let stop = self.graph.edge(outgoing).twin.unwrap();
        let mut next = self.graph.edge(outgoing).next;
        let mut is_only_going_down = true;
        let mut has_recursed = false;
        while let Some(edge) = next {
            if edge == stop {
                break;
            }
            let twin = self.graph.edge(edge).twin.unwrap();
            next = self.graph.edge(twin).next;
            if !self.graph.edge(edge).data.is_central() {
                continue;
            }
            is_only_going_down &= self.is_going_down(
                edge,
                GoingDownSearch {
                    traveled_distance: search.traveled_distance + length,
                    ..search
                },
            );
            has_recursed = true;
        }
        has_recursed && is_only_going_down
    }

    fn has_nearby_down_transition(
        &self,
        upward_edge: EdgeId,
        is_upward: bool,
        edge_length: i64,
        search: GoingDownSearch,
    ) -> bool {
        let Some(storage_id) = self.graph.edge(upward_edge).data.transitions() else {
            return false;
        };
        let transition_mids = &self.transition_storage[storage_id.index()];
        let middle = if is_upward {
            transition_mids.first()
        } else {
            transition_mids.last()
        };
        let Some(middle) = middle else {
            return false;
        };
        let distance = if is_upward {
            middle.pos
        } else {
            edge_length - middle.pos
        };
        i64::from(middle.lower_bead_count) == search.lower_bead_count
            && distance + search.traveled_distance < search.maximum_distance
    }
}
