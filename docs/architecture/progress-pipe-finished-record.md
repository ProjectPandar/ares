# Progress pipe finished record: one shared stale-reset equivalence

This slice ports the comparison behavior of OrcaSlicer v2.5.0 at
`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19` for the CLI progress pipe.
Source paths below are relative to the upstream `src/` tree. The change
is harness-only: no production code changes.

## Upstream boundary

On Linux the CLI progress pipe is drained by a background thread from a
single-slot mailbox (`OrcaSlicer.cpp:274`, `cli_callback_mgr_t`).
`update()` (`:370`) overwrites the slot and signals; the writer thread
(`thread_proc`, `:342`) snapshots the shared fields in `notify()`
(`:312`) whenever it wakes, so records can be coalesced away and field
values are read at wake time, not at update time.
`set_plate_info()` (`:300`) resets the plate index and percent to zero
without clearing the pending message.

Per plate, slicing ends with a `Slicing finished` update
(`:7241-7242`), followed by a plate reset — the next plate's
`set_plate_info(index+1, …)` (`:7064`) or, after the last plate,
`set_plate_info(0, …)` (`:7298`) — and finally the
`All done, Success` update (`:8114`). If the writer thread wakes after
a reset but before the next update overwrites the slot, it emits the
finished message with the reset fields (`plate_index` 0,
`plate_percent` 0) and the unchanged `total_percent`. Both emissions —
`(plate, 100)` and `(0, 0)` at the same total — are legal Native
output for the same event; the `All done` record is deterministic
`(0, 100, 100)` because its update overwrites message and percent
atomically after the final reset. Ares writes progress records
synchronously (`crates/ares-cli/src/progress_pipe.rs`), so it always
emits the `(plate, 100)` form before resetting.

## Witness status

There is no failing-first witness: the stale emission depends on
writer-thread scheduling inside a short window and cannot be forced.
The captured witness is a full official-lane `orca_parity` run (787
tests in parallel) in which the empty-layers pipe case failed with
`missing ordered record {"message":"Slicing finished","plate_count":1,"plate_index":0,"plate_percent":0,"total_percent":93}`,
while the same test passes alone and the Ares stream in the same
artifact directory carries the `(1, 100, 93)` form. The fix therefore
lands directly, with the affected pipe cases as the cohort: repeated
runs in both lanes must pass, and the Ares side must still strictly
emit `(plate_count, 100)` for its finished records.

## Fix

One shared equivalence in the fifo harness module
(`crates/ares-cli/tests/orca_parity/fifo_case.rs`): a Native record
matches an Ares candidate when they are exactly equal, or when the
Native record is a finished record at reset fields (`plate_index` 0,
`plate_percent` 0) and the candidate is the finished record for a real
plate (`plate_percent` 100, `plate_index` at least 1) with the same
`plate_count` and `total_percent`. The belt fifo copy of this predicate
is deleted; the empty-layers pipe case, the saved-project pipe sibling
cases, and the direct-STL progress pipe case all use the shared
predicate in their ordered-subsequence checks. Message, plate count,
and total percent must still match exactly, so a stale record with a
wrong total still fails.
