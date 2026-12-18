# ARD-0118: Omit the tree support overhang detection wall-clock cutoff

Upstream `Support/TreeSupport.cpp:989-994` stops cantilever and sharp-tail
detection once `detect_overhangs` has run for more than 30 seconds:
`duration > 30 || overhangs_all_layers[layer_nr].size() > 100` clears
`config_detect_sharp_tails` and `config_remove_small_overhangs` and skips the
rest of the layer. Pre-PR Ares ported that cutoff in
`project_slice/support_material/tree/overhangs/first_pass.rs` (`web_time::Instant`
elapsed threaded into `detect_layer`). This change removes the elapsed-time
half and retains the deterministic `raw_overhangs.len() > 100` limit.

The wall-clock branch is a deliberate deviation. Complete G-code must not
depend on elapsed wall-clock time or machine load; a run that crosses 30
seconds would produce different support geometry on different machines or
schedules, contradicting the reproducible-inputs boundary in
[ARD-0095](ard-0095-reproducible-generation-inputs.md). The parallel first
pass computes layers independently, then applies their results in layer order;
removing the time branch makes that decision depend only on the per-layer
overhang count.

Sharp tails computed after the flag is cleared cannot change the output.
`detect_layer_readonly` computes `floating_sharp_tails` through `&self` with no
RNG or shared mutation, and `detect_first_pass` consumes the results in layer
order: it extends `layer.sharp_tails`/`sharp_tail_heights` and sets
`has_sharp_tails` only while `detect_sharp_tails` remains true. Once a layer
reports `raw_overhangs.len() > 100`, the flag and `remove_small_overhangs` are
cleared and every later result's `sharp_tails` is discarded; `propagate_sharp_tails`
and the final overhang consumers therefore see the same state as if those
later layers had not computed sharp tails. The only difference is unused work.

This ARD records a new deviation; no earlier record covered the tree-support
cutoff.
