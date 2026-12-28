# Normal support shared fills across two copies

`GCode::extrude_support` (`GCode.cpp:9011-9086`) chains only a local
role-filtered list of the shared support fill collection, keeping the
collection's entity order and orientations for the next print-object copy.
The same contract applies to `normal(auto)` snug support as to painted organic
tree support: only the second copy exposes an order difference when the shared
list is mutated in place.

`tree_dome` with `support_type=normal(auto)`, `support_style=snug`, two
identical copies and `seam_position=aligned_back` (`c0265`, also when painted
support/fuzzy facets are removed) previously permuted the second copy's support
and support-interface paths with identical geometry. The shared-fill fix in
`gcode_emit/motion/support.rs` now chains a local copy for every support type,
so both copies match Native; `GCode.cpp:9011-9086` is the source boundary and
no support-interface geometry change is required.
