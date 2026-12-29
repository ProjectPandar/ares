# Extra internal bridge keeps solid infill beside its edge

## Upstream behavior

In `PrintObject::bridge_over_infill`, when an `stInternalSolid` surface
overlaps the bridging union, v2.5.5 computes the leftover after shrinking and
expanding and then grows the overlap by `2 * SCALED_EPSILON`. Remaining solid
pieces that touch this grown bridge by more than
`0.5 * offset_distance * 2. * SCALED_EPSILON` area are appended to the second
bridge polygons and unioned, instead of being dropped as holes
(`PrintObject.cpp:4244-4260` in v2.5.5).

## Ares correction

`crates/ares-core/src/project_slice/prepare_infill/bridge_over_infill/transaction/extra_bridge.rs`
passes the coordinate scale to the surface rewrite and applies the same
solid-contact test before emitting the second internal bridge surface.

## Witness

`tests/parity/extra-bridge-solid-edge/witness.3mf`: a 30 x 30 mm block with
ten 0.2 mm steps, `enable_extra_bridge_layer=apply_to_all`. Official 2.5.0
leaves holes along the bridge edge; 2.5.5 keeps the adjoining solid infill.
