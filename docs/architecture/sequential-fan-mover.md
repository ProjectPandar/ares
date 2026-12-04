# Keep sequential object transitions outside FanMover

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`)
writes the transition to the next sequential object directly to the
export stream. It includes the inter-object toolchange or retract, origin
travel and restart setup (`src/libslic3r/GCode.cpp:4668–4702`). Then it
starts the incoming object's layer pipeline (`:4713–4716`). FanMover runs
on the layer pipeline output (`:5316–5342`) and keeps its state across
objects. The direct-write block bypasses that filter.

The custom toolchange renderer wraps its output in
`;_FAN_MOVER_SKIP_START` and `;_FAN_MOVER_SKIP_END` when fan speedup or
kickstart is active (`GCode.cpp:1093–1100,11344–11364`). FanMover consumes
those markers when it receives them (`src/libslic3r/GCode/FanMover.cpp:453–457`).
Consequently, the markers survive around the direct-write toolchange but
are consumed around a toolchange emitted inside the layer pipeline.

In Ares, record the between-object span at its emission site. Flush the
preceding layer through FanMover, copy the direct-write span as emitted,
and resume filtering with the same mover state on the next layer. Apply
the existing fan processing and fan-line ownership rules within each
filtered span. The existing cooling, pressure advance and travel paths
retain their respective behavior.

The public J1 witness has two separated one-layer slabs, one per head,
with sequential printing, the tower disabled, fan speedup at 0.3 s and a
comment-only timelapse template. The startup marker pair and the pair
surrounding the between-object toolchange both appear. Fan timing off
omits the pairs, by-layer printing retains only the startup pair, and a
100% initial travel speed still retains both pairs in sequential printing.
Compare complete ordered Native, API and CLI G-code with only the generator
banner normalized.
