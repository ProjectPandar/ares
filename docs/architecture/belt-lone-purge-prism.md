# Lone managed belt purge prism with support or role toolchanges

Source: OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).
Upstream paths are relative to `src/libslic3r/`. Rust paths are relative to
`crates/ares-core/src/project_slice/` unless stated otherwise.

## Public behavior and scope

A belt project whose only placement is the managed purge prism (belt
purge tower on, exactly one marked placement, more than one configured
filament slot) must slice — with automatic support enabled, and with a
region role drawing the second filament — and emit the same complete
G-code stream as Orca. The prism slices as an ordinary object: with no
toolchange anywhere upstream leaves it intact, and with role toolchanges
the purge planning absorbs them into the prism layers exactly as for
multi-placement projects.

The belt admission gate in `belt.rs` is a Rust shell with no upstream
counterpart: it refuses the lone-prism shape when support is enabled,
more than one filament is used, custom plate G-codes are present, or the
object carries a layer-height profile or layer-config ranges. This slice
deletes that clause for the measured shapes (support on; second filament
used by role).

## Upstream boundary

- `BeltPurge.cpp:109-123` (`_align_belt_purge_layers`): objects marked
  `belt_purge_tower_object` never serve as the reference grid; when every
  object is a prism the reference stays null and the function returns,
  leaving the prism on its own layers.
- `BeltPurge.cpp:143-183` (`_plan_belt_purge`): builds `ToolOrdering`,
  then scans every `LayerTools` for an extruder change; with none
  (`if (!any_change) return;`) planning stops and the prism slices
  untouched. Neither path carries a support, profile, custom-G-code, or
  slot-count condition.
- `Print.cpp:2304-2309` (validate): the only belt-purge validation error
  is more than one managed prism, already enforced in `belt.rs` before
  this gate.
- Support on the prism is ordinary per-`PrintObject` generation
  (`PrintObject.cpp:5095-5127`); the marker flag does not change the
  object's own slicing.

## Rust destination

- `belt.rs` (admission): delete the `lone_prism` refusal clause and its
  binding. `purge_with_models` (active purge with ordinary placements)
  and the per-object `materials` admission below stay as they are — the
  prism object still passes the same multi-filament admission as every
  other object when several slots are configured. No generation code
  changes: active purge planning for the prism is already ported and
 [already] byte-proven on multi-placement projects.

## Remaining conditions and deferred upstream paths

- Lone prism with custom plate G-codes, a layer-height profile, or
  layer-config ranges: admitted by the same deletion (no upstream
  condition), but not separately witnessed by this slice.
- The config-header serialization of per-filament string vectors on
  un-resaved inputs is a separate logged item and is not fixed here;
  witnesses are Native resaves.

## Verification

Native-compared parity tests in both reference modes: the stock
single-part fixture marked as the purge prism with two configured slots,
purge tower on, and automatic grid support (primary), and the same with
the inner-solid role on the second filament (secondary) — each requiring
complete ordered-stream match against Orca. The former refusal test for
the lone-prism role-change shape is converted to the same parity form.
The belt cohort runs in both modes against the base with no pass-to-fail
changes.
