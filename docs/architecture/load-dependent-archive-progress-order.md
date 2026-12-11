# Archive member order and progress records with upstream nondeterministic emission

OrcaSlicer 2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) writes per-object archive
members in `tbb::parallel_for` and appends each finished zip under a mutex
(`src/libslic3r/Format/bbs_3mf.cpp:7472`), so `3D/Objects/*.model` member order is
completion order, not object order. Plate G-code members are appended the same way
(`bbs_3mf.cpp:9026`), so their zip order is completion order too. Its CLI progress pipe is a single-slot mailbox:
`set_plate_info` (`src/OrcaSlicer.cpp:300`) resets plate index/percent without clearing
the message, `thread_proc` (`:342`) emits whatever state is current, and `update`
(`:370`) keeps only the newest percent. The final-state reset at `:7296` after the
100% "Slicing finished" update (`:7241`) can therefore emit a stale finished record
with `plate_index` 0 and `plate_percent` 0 once the plate has already finished.

The sliced-archive comparator already treats the contiguous `3D/Objects/*.model` span
as unordered (sort before pairwise comparison); the selection case applies the same rule
to both spans and keeps every other member position strict. The saved-project pipe comparison keeps
its ordered-subsequence assertion, excluding only that stale finished record class
(finished already seen for the run, then index 0 / percent 0). No other progress or
archive comparison is relaxed, and Ares output stays deterministic.
