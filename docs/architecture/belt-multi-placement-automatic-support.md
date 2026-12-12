# Automatic normal support on multiple belt placements with several slots

Source: OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).
Upstream paths are relative to `src/libslic3r/`. Rust paths are relative to
`crates/ares-core/src/project_slice/` unless stated otherwise.

## Public behavior and scope

A belt project with more than one placement, more than one configured
filament slot, and automatic normal support (`normal(auto)`) enabled must
slice through the CLI and emit the same complete G-code stream as Orca.
The witnesses are a stock two-placement belt project re-saved through
Orca with two configured slots, in the grid style (primary) and the
default style (secondary); both carry support extrusion in the reference
output. Manual normal support on multiple placements with several slots
already slices; this slice extends the same placement freedom to the
automatic generator.

The belt support gate in `belt.rs` is a Rust admission shell with no
upstream counterpart: its multi-placement term admits `NormalAuto` only
with exactly one configured slot. This slice drops that slot-count term
for the measured shape only.

## Upstream boundary

- `PrintObject.cpp:5095-5127`: normal support generation dispatches per
  `PrintObject` through `PrintObjectSupportMaterial::generate`, with no
  placement-count or slot-count condition.
- `PrintApply.cpp:1956-1959`: a belt printer forces each instance into its
  own `PrintObject`, so each placement generates support independently,
  exactly as the already-admitted manual shapes do.
- GUI reachability: two placements and two configured filaments with
  automatic support are ordinary settings; the second slot need not even
  be used by the object for the shape to arise.

## Rust destination

- `belt.rs` (support gate): the multi-placement term gains a
  `NormalAuto` arm that admits any style and any slot count, split out of
  the one-slot arm shared with the tree styles. The style term and the
  painted-support term stay as they are — in particular
  `painted_support::admits` keeps its placement restrictions (automatic
  grid with painted facets requires all placements with distinct XY
  copies), so painted shapes gain admission only where that gate already
  admits them. No generation code changes: per-placement automatic
  support generation is already ported and proven on the one-slot and
  manual shapes.

## Remaining conditions and deferred upstream paths

- Tree support on multiple placements keeps its existing slot and layout
  terms; only the automatic normal generator is extended here.
- Painted-facet multi-placement shapes at several slots are admitted only
  through the unchanged painted gate; no separate painted witness is
  added by this slice.

## Verification

Native-compared parity tests on the two re-saved stock fixtures in both
reference modes (grid and default styles, two placements, two configured
slots), each requiring complete ordered-stream match against Orca with
support extrusion present in the reference output. The belt cohort runs
in both modes against the base with no pass-to-fail changes.
