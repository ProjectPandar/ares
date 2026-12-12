# Belt by-object sequence with a second configured but unused filament slot

## Decision

Admit a belt plate in by-object sequence when exactly one filament is used,
regardless of how many filament slots are configured. Replace the
configured-count condition in the sequential admission check with a
used-filament condition. Every other condition of that check stays in place.

## OrcaSlicer boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`):

- `src/libslic3r/Print.cpp:2238-2250`, `Print::validate`: by-object
  sequence is validated for smooth timelapse, clumping detection, and
  sequential-print clearance. No condition counts configured filament
  slots.
- `src/libslic3r/PrintApply.cpp:1956-1959`: a belt printer forces each
  instance into its own `PrintObject`, so by-object scheduling visits each
  copy with its own layer heights before tool ordering runs.

## Ares boundary

`crates/ares-core/src/project_slice/belt/sequential_admission.rs`
(`admits`) currently requires `logical_filament_count == 1` for by-object
belt plates. The resolved usage already computes
`supported_used_filaments` in
`crates/ares-core/src/project/effective_config/usage.rs`, and the lone
belt purge prism clause at `belt.rs` nearby already keys on
`supported_used_filaments.len() == 1`. Use that same predicate here: one
used filament admits, whether the used slot is the first or a later
configured slot, and whether one or several slots are configured.

The remaining conditions of `admits` are unchanged: no marked purge
object, spiral mode off, no custom plate G-codes, no object support, and
no object belt brim.

## Witnesses

Each witness is an in-test edit followed by a Native `--export-3mf`
resave of the edited archive; Native and Ares then slice the identical
resaved bytes and the complete ordered G-code is compared after removing
only the generator banner.

- Copies across the belt (`across.3mf`) with two configured slots and
  by-object sequence: only the first slot is used.
- The stock IdeaFormer copies fixture with two configured slots and
  by-object sequence: only the first slot is used. Resaving the edited
  archive through Native first keeps this witness on the same footing.
- The across copies with the sole object's extruder set to the second
  slot: only the second slot is used.

## Scope and deferred behavior

Included: by-object belt plates with more than one configured slot and
exactly one used filament, with no support and no belt brim on any object.

Deferred:

- By-object plates where two objects use different filaments. Native
  emits a toolchange with filament end and start G-code at the object
  boundary; sequential belt emission does not yet perform that per-object
  toolchange, so this shape stays refused by the used-count condition
  (two used filaments).
- By-object plates with support on an object. Support generation in
  by-object order belongs with the support admission work.
- By-object plates with a belt brim. Brim layer ordering in by-object
  sequence belongs with the brim admission work.
- Marked purge objects, spiral mode, and custom plate G-codes in
  by-object sequence keep their existing conditions.

## Verification sequence

1. Commit this specification.
2. Add the parity witnesses above and run them in both parity lanes;
   they fail with the instances refusal before the change.
3. Apply the used-count condition.
4. Run the focused belt placement and sequential cases in both lanes,
   formatting, clippy, and the remaining static checks.
