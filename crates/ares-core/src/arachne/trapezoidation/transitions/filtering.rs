use crate::arachne::skeletal::EdgeId;

use super::{NearbyTransitionSearch, SkeletalTrapezoidation, TransitionMidRef, point_distance};

impl SkeletalTrapezoidation<'_> {
    pub(super) fn filter_transition_mids(&mut self) {
        let edges = self.graph.active_edges().collect::<Vec<_>>();
        for edge in edges {
            let Some(storage_id) = self.graph.edge(edge).data.transitions() else {
                continue;
            };
            let transitions = &self.transition_storage[storage_id.index()];
            if transitions.is_empty() {
                continue;
            }
            assert!(
                transitions.first().unwrap().lower_bead_count
                    <= transitions.last().unwrap().lower_bead_count
            );
            let back = *transitions.last().unwrap();
            let from = self.graph.edge(edge).from.unwrap();
            let to = self.graph.edge(edge).to.unwrap();
            assert!(
                self.graph.node(from).data.distance_to_boundary
                    <= self.graph.node(to).data.distance_to_boundary
            );
            let edge_length =
                point_distance(self.graph.node(from).point, self.graph.node(to).point);

            let references = self.dissolve_nearby_transitions(
                edge,
                edge_length - back.pos,
                NearbyTransitionSearch {
                    origin: back,
                    maximum_distance: self.config.transition_filter_dist,
                    going_up: true,
                },
            );
            let mut dissolve_back = !references.is_empty();
            if dissolve_back {
                self.dissolve_bead_count_region(
                    edge,
                    i64::from(back.lower_bead_count) + 1,
                    i64::from(back.lower_bead_count),
                );
            }
            self.erase_transition_refs(references);
            let upper_half_length =
                (1.0 - f64::from(
                    self.beading_strategy
                        .transition_anchor_pos(i64::from(back.lower_bead_count)),
                )) * self
                    .beading_strategy
                    .transitioning_length(i64::from(back.lower_bead_count))
                    as f64;
            dissolve_back |= self.filter_end_of_central_transition(
                edge,
                edge_length - back.pos,
                upper_half_length as i64,
                i64::from(back.lower_bead_count),
            );
            if dissolve_back {
                self.transition_storage[storage_id.index()].pop();
            }
            if self.transition_storage[storage_id.index()].is_empty() {
                continue;
            }

            let front = self.transition_storage[storage_id.index()][0];
            let twin = self.graph.edge(edge).twin.unwrap();
            let references = self.dissolve_nearby_transitions(
                twin,
                front.pos,
                NearbyTransitionSearch {
                    origin: front,
                    maximum_distance: self.config.transition_filter_dist,
                    going_up: false,
                },
            );
            let mut dissolve_front = !references.is_empty();
            if dissolve_front {
                self.dissolve_bead_count_region(
                    twin,
                    i64::from(front.lower_bead_count),
                    i64::from(front.lower_bead_count) + 1,
                );
            }
            self.erase_transition_refs(references);
            // SkeletalTrapezoidation.cpp:926 multiplies float * coord_t in float.
            let lower_half_length = self
                .beading_strategy
                .transition_anchor_pos(i64::from(front.lower_bead_count))
                * self
                    .beading_strategy
                    .transitioning_length(i64::from(front.lower_bead_count))
                    as f32;
            dissolve_front |= self.filter_end_of_central_transition(
                twin,
                front.pos,
                lower_half_length as i64,
                i64::from(front.lower_bead_count) + 1,
            );
            if dissolve_front {
                self.transition_storage[storage_id.index()].remove(0);
            }
        }
    }

    fn erase_transition_refs(&mut self, mut references: Vec<TransitionMidRef>) {
        references.sort_unstable_by_key(|reference| (reference.edge.0, reference.index));
        references.dedup();
        for reference in references.into_iter().rev() {
            let id = self.graph.edge(reference.edge).data.transitions().unwrap();
            self.transition_storage[id.index()].remove(reference.index);
        }
    }

    #[expect(
        clippy::excessive_nesting,
        reason = "the source requires every central branch to reach a compatible transition"
    )]
    pub(super) fn dissolve_nearby_transitions(
        &self,
        edge_to_start: EdgeId,
        traveled_distance: i64,
        search: NearbyTransitionSearch,
    ) -> Vec<TransitionMidRef> {
        if traveled_distance > search.maximum_distance {
            return Vec::new();
        }

        let stop = self.graph.edge(edge_to_start).twin.unwrap();
        let mut next = self.graph.edge(edge_to_start).next;
        let mut discovered = Vec::new();
        let mut should_dissolve = true;
        while let Some(edge) = next {
            if edge == stop {
                break;
            }
            let twin = self.graph.edge(edge).twin.unwrap();
            next = self.graph.edge(twin).next;
            if !self.graph.edge(edge).data.is_central() {
                continue;
            }

            let from = self.graph.edge(edge).from.unwrap();
            let to = self.graph.edge(edge).to.unwrap();
            let edge_length =
                point_distance(self.graph.node(from).point, self.graph.node(to).point);
            let is_aligned = self.graph.edge_is_upward(edge);
            let aligned = if is_aligned { edge } else { twin };
            let width_deviation = (search.origin.feature_radius
                - self.graph.node(from).data.distance_to_boundary)
                .abs()
                * 2;
            let dissolve_result_is_odd =
                (search.origin.lower_bead_count % 2 != 0) == search.going_up;
            let line_width_deviation = if dissolve_result_is_odd {
                width_deviation
            } else {
                width_deviation / 2
            };
            if line_width_deviation > self.config.allowed_filter_deviation {
                should_dissolve = false;
            }

            let mut seen_on_edge = false;
            if should_dissolve && let Some(storage_id) = self.graph.edge(aligned).data.transitions()
            {
                let transitions = &self.transition_storage[storage_id.index()];
                for (index, transition) in transitions.iter().enumerate() {
                    let position = if is_aligned {
                        transition.pos
                    } else {
                        edge_length - transition.pos
                    };
                    if traveled_distance + position < search.maximum_distance
                        && transition.lower_bead_count == search.origin.lower_bead_count
                    {
                        if traveled_distance + position
                            < self
                                .beading_strategy
                                .transitioning_length(i64::from(transition.lower_bead_count))
                        {
                            assert!(
                                search.going_up != is_aligned || transition.lower_bead_count == 0
                            );
                        }
                        discovered.push(TransitionMidRef {
                            edge: aligned,
                            index,
                        });
                        seen_on_edge = true;
                    }
                }
            }
            if should_dissolve && !seen_on_edge {
                let nested =
                    self.dissolve_nearby_transitions(edge, traveled_distance + edge_length, search);
                if nested.is_empty() {
                    return Vec::new();
                }
                discovered.extend(nested);
            }
        }

        if should_dissolve {
            discovered
        } else {
            Vec::new()
        }
    }

    pub(super) fn dissolve_bead_count_region(
        &mut self,
        edge_to_start: EdgeId,
        source_bead_count: i64,
        replacement_bead_count: i64,
    ) {
        let to = self.graph.edge(edge_to_start).to.unwrap();
        if self.graph.node(to).data.bead_count != source_bead_count {
            return;
        }
        self.graph.node_mut(to).data.bead_count = replacement_bead_count;

        let stop = self.graph.edge(edge_to_start).twin.unwrap();
        let mut next = self.graph.edge(edge_to_start).next;
        while let Some(edge) = next {
            if edge == stop {
                break;
            }
            let twin = self.graph.edge(edge).twin.unwrap();
            next = self.graph.edge(twin).next;
            if self.graph.edge(edge).data.is_central() {
                self.dissolve_bead_count_region(edge, source_bead_count, replacement_bead_count);
            }
        }
    }
    pub(super) fn filter_end_of_central_transition(
        &mut self,
        edge_to_start: EdgeId,
        traveled_distance: i64,
        maximum_distance: i64,
        replacement_bead_count: i64,
    ) -> bool {
        if traveled_distance > maximum_distance {
            return false;
        }

        let stop = self.graph.edge(edge_to_start).twin.unwrap();
        let mut next = self.graph.edge(edge_to_start).next;
        let mut is_end_of_central = true;
        let mut should_replace = false;
        while let Some(edge) = next {
            if edge == stop {
                break;
            }
            let twin = self.graph.edge(edge).twin.unwrap();
            next = self.graph.edge(twin).next;
            if !self.graph.edge(edge).data.is_central() {
                continue;
            }
            let from = self.graph.edge(edge).from.unwrap();
            let to = self.graph.edge(edge).to.unwrap();
            let length = point_distance(self.graph.node(from).point, self.graph.node(to).point);
            should_replace |= self.filter_end_of_central_transition(
                edge,
                traveled_distance + length,
                maximum_distance,
                replacement_bead_count,
            );
            is_end_of_central = false;
        }
        if is_end_of_central && traveled_distance < maximum_distance {
            should_replace = true;
        }
        if should_replace {
            let to = self.graph.edge(edge_to_start).to.unwrap();
            self.graph.node_mut(to).data.bead_count = replacement_bead_count;
        }
        should_replace
    }
}
