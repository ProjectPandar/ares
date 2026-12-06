# Planar Cut with an ordered list of Plugs

Ares base: `47809adf1836837140a6cf9bd9ef96848074241c`. OrcaSlicer pin:
`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

## Orca boundary

- `src/slic3r/GUI/Gizmos/GLGizmoCut.cpp:3880–3904,3995–4010` appends each manual connector
  to the object's `CutConnectors` vector. `:3479–3499` shifts each Plug half its depth
  along the cut normal. `:4104–4126` appends one negative volume per entry in list order,
  numbers the volumes `Connector-1` onward for a fresh cut, and adds the list length to
  `connectors_cnt`.
- `src/libslic3r/CutUtils.cpp:316–365` clones the retained objects and dispatches each
  connector volume in source order. `:100–136` copies each Plug to the upper object as a
  negative volume and the lower object as a model part. `:28–57` grows and offsets only
  the upper copy for tolerance and overlap. `:404–408` appends separate pins only for
  Dowels; a Plug list does not add objects beyond the two retained halves.
- `GLGizmoCut.cpp:3521–3538` updates the cut checksum by the number of additional result
  objects, not by the number of Plugs. `src/libslic3r/Format/bbs_3mf.cpp:7883–7944`
  writes the identity on each cut object and emits one record per connector volume in
  volume order. `:2725–2778,2317–2334` reads and restores those ordinal bindings.

## Ares contract

Accept a nonempty ordered list of Plugs for one horizontal cut through a single solid
volume and one instance. All Plugs share one supported shape/style pair; each has its
own bed-space center, dimensions and tolerances. Keep both halves with the existing
horizontal Plug placement. Split the source solid once. On each half, keep the solid
first and append one volume per input Plug in the same order, with distinct volume IDs
and names. Each upper volume is a toleranced hole; its corresponding lower volume is a
peg with the authored dimensions. Preserve the existing standalone Plug, Dowel, Snap,
and connector-free requests.

Save and reopen the two halves as one complete Plug family. `Metadata/cut_information.xml`
uses one-based object ordinals and zero-based volume ordinals: both halves carry a shared
nonzero cut ID, `check_sum=2`, and `connectors_cnt=N`. Each half has Plug records for
volume ordinals `1` through `N`, with type `0` and the tolerances for that ordinal. An
ordinal's record must agree between halves; different ordinals need not have the same
tolerances. Reopen restores the typed volumes, ordered bindings and identity. Resaving a
complete Ares- or Orca-authored family preserves that identity and those records. Save
must not mutate the live scene. The existing refusal of unsupported cut information remains.

## Rust, WASM and TypeScript destinations

- `crates/ares-core/src/plater/cut.rs`: add a `PlaterSession::cut_with_plugs` entry that
  takes an ordered slice of the existing `CutPlug` type and checks nonemptiness, a shared
  shape/style and each Plug's dimensions before changing the scene. The singular Plug
  uses the same materialization path. The `CutPlug`, `CutPlugShape` and `CutPlugStyle`
  public types do not need new variants.
- `crates/ares-core/src/project/domain/cut.rs`: keep the one-solid/one-instance input
  guard and the requirement that both halves be nonempty. Pass the ordered list through
  the connector output path and install a shared identity using the actual Plug count.
  `crates/ares-core/src/project/domain/cut/one_sided.rs` extends the current single-volume
  append to Orca's per-volume dispatch, reusing the existing Plug mesh and transforms.
- `crates/ares-core/src/project/cut_information.rs`: replace the singleton Plug count and
  ordinal checks with complete two-member validation for ordered Plug records. Read and
  write all bound records, preserving count, checksum and tolerances through the existing
  project load and scene export paths. The Dowel family checks remain unchanged.
- `crates/ares-wasm/src/plater/transform.rs`: add a `plugs` options field and dispatch for
  a horizontal cut, mutually exclusive with the other Cut options. The exported WASM
  function continues to receive a JSON options string. In
  `web/packages/ares-wasm-js/src/protocol.ts`, extend `CutWithConnector` with a `plugs`
  list of `CutPlug` entries. `CutArgs` and `PlaterEdit` carry that option through the
  existing call and serialization, with no new public connector type.

Defer mixed connector kinds, multiple Dowels, multiple Snaps, differing shape or style
within a Plug list, tilted cuts with connectors, interactive connector authoring, and
editing or re-cutting a saved family.

## Public checks

Use the stock-profile synthetic `tests/parity/planar-cut/cut-frustum.3mf` at bed Z 5 mm.
Place two zero-spin Square/Prism Plugs at `[136.75, 135]` and `[133.75, 138]`, both with
radius and depth 1.5 mm, radial tolerance 0.25 mm, and height tolerance 0.5 mm. Keep the
first Plug alone as a control. On the base, the two-Plug Native cut produces three
volumes per half but Ares rejects the `plugs` request without changing the scene.

Compare the live ordered meshes, transforms, volume types and plate membership to the
pinned Orca cut. Save, compare the archive subtypes and cut-record relationships, reopen,
and resave to check the preserved identity and ordered records. For each isolated half,
compare the exact ordered plate 1 G-code against official and seeded Orca with the existing
G-code normalization. Include the single-Plug control and keep the existing Cut cases intact.
