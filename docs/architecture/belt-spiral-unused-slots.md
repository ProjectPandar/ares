# Belt spiral vase with unused configured filament slots

Source: OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).
Upstream paths are relative to `src/libslic3r/`. Rust paths are relative to
`crates/ares-core/src/project_slice/` unless stated otherwise.

## Public behavior and scope

A belt project in spiral vase mode with one printable copy, one used
filament slot, material in a single compatible region, and two or more
configured filament slots must slice through the CLI and emit the same
complete G-code stream as Orca. Only the unused configured slots are new:
single-slot belt vase generation, the active-brim diagnostic, and the
applied-copy diagnostic already match Orca byte-identically at base.

The belt admission gate in `belt.rs` rejects spiral mode whenever the
configured logical filament count differs from one. That count is the
printer filament inventory, not material use: the measured projects use
exactly one slot, and the remaining configured slots emit no tool.

## Upstream boundary

- `Print.cpp:2324-2347` (`Print::validate` spiral checks): multiple
  applied copies under by-layer sequencing, a mixed virtual filament,
  and incompatible material regions are rejected; the configured slot
  inventory is not consulted, and one selected slot prints normally.
- `Print.cpp:2156-2160` in the same validation: an active belt brim in
  spiral mode returns its diagnostic before the copy checks. That
  ordering is already ported and stays.
- `PrintConfig.cpp:12555-12582`: spiral mode with enabled support is a
  configuration diagnostic upstream, so the support arm of the belt
  gate stays in place.
- GUI reachability: spiral vase mode is exposed in the process special
  mode section, adding filaments is an ordinary sidebar action, and
  selecting an object's filament is an ordinary object action. A
  single-material vase project carrying a spare configured filament is
  therefore a state the GUI saves.

## Rust destination

- `belt.rs` (spiral admission): remove the configured-slot-count term
  from the spiral refusal, keeping the enabled-support term and the
  brim validation order unchanged. No generation code changes: spiral
  slicing, the applied-copy count validation
  (`print/validate::validate_spiral_copies`), and the multi-filament
  admission all keep their current behavior, so mixed-material and
  multiple-copy projects still refuse exactly as upstream validates.

## Remaining conditions and deferred upstream paths

- Spiral vase with enabled support: upstream configuration rejection;
  the belt support arm remains.
- Spiral vase with two used materials, mixed filaments, or multiple
  applied copies: upstream validation diagnostics remain, in their
  current order relative to the brim check.
- Objects with support annotations reaching the spiral gate through the
  annotated exemption: unchanged by this slice.
