# Planar Cut with two ordered Dowels

Ares base: `26319f9258d3b8363cfefb00c0af9b4f2ff9aec0`. OrcaSlicer pin:
`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

## Orca boundary

- `src/slic3r/GUI/Gizmos/GLGizmoCut.cpp:3880–3904` appends each manual connector to the
  ordered `CutConnectors` vector. `:3479–3499` doubles a prismatic Dowel's per-side height
  and counts each pin; `:4070–4126` chooses the square-prism mesh and adds one named
  negative volume per connector in input order, incrementing `connectors_cnt` by the
  list length. `:3612–3637` keeps both halves, sets `CreateDowels`, and invokes the plane cut.
- `src/libslic3r/CutUtils.cpp:316–367` splits the solid and dispatches each connector in
  volume order. `:100–109,137–165` clones the untoleranced solid pin, applies tolerance to
  the tool, and clips the tool past each cut face before appending a negative volume to
  **both** halves. `:28–55` keeps each Dowel tool centered on the plane while applying
  tolerance. `:404–408` appends the pins after both halves in connector order.
- `src/libslic3r/ObjectID.hpp:147–161` initializes a fresh cut with checksum 1 and connector
  count 0. `GLGizmoCut.cpp:3521–3538` adds the number of additional result objects to the
  checksum, counting each standalone pin. Two Dowels therefore produce `check_sum=4` and
  `connectors_cnt=2`: the number of result objects is not the number of connectors.
- `src/libslic3r/Format/bbs_3mf.cpp:7883–7915` writes the shared cut identity and connector
  records in object and volume order. It addresses each object by a one-based ordinal and
  each connector volume by a zero-based ordinal, not by its mesh resource ID.
  `:2746–2772,2317–2334` reads and attaches those records; `src/libslic3r/Model.hpp:262–267`
  defines Dowel as connector type `1`.

## Ares contract

Extend the existing `plugs` list option with a separate `dowels` list of exactly two
`CutDowel` entries. Both are the existing manual, zero-spin square prismatic Dowel kind;
centers, dimensions and tolerances are individual. The caller supplies valid placements
within the solid as for a single Dowel. The list is exclusive with the singular `dowel`,
other connector options, tilted frames, keep and placement overrides, and `keepAsParts`.
A list of the wrong length, an invalid entry, or conflicting options must be rejected
without changing the scene. The singular `dowel` option remains the one-Dowel entry.

For a horizontal cut through one solid volume and one instance, retain both nonempty
halves and reuse the existing upper Place on Cut, lower Keep Orientation and per-solid
bed drop. Split the source solid once. Keep the result order upper, lower, first pin,
second pin. Each half has the solid followed by two distinct negative volumes in input
order (`Connector-1_A`, `Connector-2_A` above; `Connector-1_B`, `Connector-2_B` below).
Each pin is a separate object with one solid volume named for its connector and uses
its authored dimensions, not the toleranced tool dimensions. All results remain on the
source plate. Negative tools are not baked into solid triangles.

The four objects share a nonzero cut ID, `check_sum=4`, and `connectors_cnt=2`. Each
half has type `1` records at volume ordinals `[1, 2]`; each pin has one type `1` record
at volume ordinal `[0]`. The two holes and pin for a connector carry that connector's
radius and height tolerances; records for different connectors may differ. Save, reopen
and resave preserve the shared identity and ordered records for a complete Ares- or
Orca-authored family. Saving must not mutate the live scene. Preserve the single-Dowel
family contract and existing handling of unsupported cut information.

## Rust, WASM and TypeScript destinations

- `crates/ares-core/src/plater/cut.rs`: expose `PlaterSession::cut_with_dowels` with the
  ordered `CutDowel` slice and validate the pair before applying the edit. Route the
  Dowel list through the existing connector output branch in `project/domain/cut.rs`.
- `crates/ares-core/src/project/domain/cut/dowel.rs`: extend the single-Dowel materializer
  to the pinned per-connector loop, reusing the existing pin mesh, hole clipping,
  transforms and volume kinds. Install one shared identity using the connector and
  resulting object counts.
- `crates/ares-core/src/project/cut_information.rs`: extend Dowel family validation from
  one binding per member to the ordered per-half bindings and corresponding pin records.
  Use the existing scene export and project load paths for the complete family; no new
  metadata API or sliced-archive support is needed.
- `crates/ares-wasm/src/plater/transform.rs`: deserialize and dispatch `dowels` through
  the existing horizontal Cut options JSON. In `web/packages/ares-wasm-js/src/protocol.ts`,
  add the mutually exclusive `dowels` list alongside `plugs`; `CutArgs` and `PlaterEdit`
  carry it through the existing worker call and edit serialization.

Defer mixed connector kinds, Snap lists, Dowel lists longer than two, other Dowel shapes
or styles, interactive placement and overlap checks, alternate or tilted cuts, and edits
or re-cut of a saved family.

## Public checks

Use a stock-profile synthetic cube, 12 mm per side, at bed Z 5 mm. Place two square
prismatic Dowels at `[136.75, 135]` and `[133.75, 138]`, both with 1.5 mm radius and
per-side depth and 0.25/0.5 mm radius/height tolerances. Use the first Dowel alone as the
singular control. On the base, the pinned Orca plane cut emits four ordered objects
but Ares rejects the `dowels` field without changing the scene.

Through public `PlaterSession`, compare live meshes, transforms, volume names and kinds,
object order, and plate membership against the pinned Orca live results. Inspect raw
saved part subtypes and connector records, then reopen and resave; compare reopened
mesh placement against Orca readback rather than live local coordinates. Exercise the
record-to-pin association with distinct per-connector tolerances. Slice each isolated
member through the public session and compare exact ordered plate 1 G-code against
both official and seeded Orca with the existing normalization. The complete overlapping
assembly is an archive comparison, not a whole-plate G-code comparison. Also check
invalid list length and conflicting options are non-mutating; keep the existing Cut cases
and single-Dowel control passing.
