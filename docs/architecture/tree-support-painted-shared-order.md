# Shared support fills stay immutable across instance emission

`GCode::extrude_support` (`GCode.cpp:9011-9086`) receives the shared
`ExtrusionEntityCollection &support_fills` by const reference, filters its
entities by role into a local `std::vector<const ExtrusionEntity*>`, chains
that local list from the current nozzle position, and clones reversed paths
into a call-local `reversed` vector. The shared collection's order and
orientations are unchanged, so a second instance of the same print object
chains the original entity list from its own start position.

Ares `project_slice/gcode_emit/motion/support.rs` moved the shared
`support_fills` vector out of the layer, chained it in place, and wrote the
reordered/reversed vector back through a cross-instance reversal ledger. The
first instance matched, but the second instance then chained an already
reordered list instead of the original one. With painted support enforcers and
painted fuzzy regions (`fixed_scarf`, two copies, `support_type=tree(auto)`,
`support_style=organic`), this permuted the support and support-interface
paths of the second instance while keeping their geometry unchanged.

Support emission must operate on a local ordered copy of the role-filtered
entities and leave the layer's shared `support_fills` untouched.
