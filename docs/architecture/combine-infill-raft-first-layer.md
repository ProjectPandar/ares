# Infill combination with a raft first object layer

## Upstream behavior

`PrintObject::combine_infill` skips layers with `layer->id() == 0`, then
appends a pending combination to `combine[layer_idx - 1]` when the layer
height crosses the combination limit (`PrintObject.cpp:5049-5054` in v2.5.5).
With a raft the first object layer can sit at a nonzero vector index while
already exceeding the limit; v2.5.5 guards the write with `layer_idx > 0`
instead of writing before the vector.

## Ares correction

`crates/ares-core/src/project_slice/prepare_infill/combine_infill/process.rs`
only records `output[index - 1] = count` when `index > 0`; it still resets
the combination height and count for the next layer.

## Witness

`tests/parity/combine-infill-raft/witness.3mf`: a 20 mm cube with two raft
layers, 0.25 mm layers, `infill_combination=1` and a 50% nozzle combination
limit. Official 2.5.0 aborts with `free(): invalid size`; 2.5.5 slices.
