# Lateral sparse infill anchoring for internal bridges

## Verification basis

The tracked fixtures
`tests/parity/concentric-ironing-order/project.3mf` and
`tests/parity/wall-generator-arachne/x1c-wall-generator-arachne.3mf`
pass the strict whole-G-code comparison in both lanes when the
input is Native-written. Each case rewrites only the saved
`sparse_infill_pattern` value in
`Metadata/project_settings.config`, exports that archive with
Native `--export-3mf` (`OrcaSlicer.cpp:6423-6425`, `:8081`), and
slices the exported archive, so every config member is the one
Native writes. With `lateral-lattice` or `lateral-honeycomb`
the comparison diverges at the first island carrying an
internal bridge surface over the lateral sparse infill (Z16.6
on the concentric-ironing fixture, Z17.0 on the arachne
fixture): the island's internal-solid lines are offset by about
0.1 mm and its feature order starts with sparse infill or
internal bridge where Native starts with internal solid infill.
The crosshatch control on the same inputs is byte-equal, as are
both lateral patterns on fixtures without such an island.

## Upstream producer

- `PrintObject.cpp:789` runs `bridge_over_infill()`
  (definition `:3088-4274`), which turns surfaces lying over
  sparse infill into internal bridges anchored on sparse lines
  generated for anchoring.
- `Fill.cpp:1561-1690`
  (`Layer::generate_sparse_infill_polylines_for_anchoring`)
  dispatches the pattern's own Fill object
  (`Fill::new_from_type`, `:1609`), with anchoring params at
  `:1646-1668` (density, `dont_adjust=false`, anchor lengths,
  resolution, lateral lattice angles, infill overhang angle,
  multiline, extrusion role) and the per-expolygon bounding
  box at `:1672-1674`.
- `Fill.cpp:1315` (`infill_body`) selects a separated body box
  only for per-model plane-path surfaces, `separated_infills`,
  or octree patterns; octree patterns are adaptive/support
  cubic only (`PrintConfig.hpp:175`). Lateral patterns with
  `separated_infills=0` therefore anchor with the object
  bounding box, whose center is the fill reference point
  (`FillBase.cpp:421-437`).
- `FillRectilinear.cpp:3550-3566`
  (`FillLateralLattice::fill_surface`) generates two pi/2
  sweeps shifted by `tan(angle) * z`, then reverses every
  polyline on odd `layer_id`. `:3652-3711`
  (`FillLateralHoneycomb::fill_surface`) generates the
  single/double inverted-Y families by vertical thirds with
  per-family density rescaling, then applies the same
  odd-layer reversal.
- `Fill.cpp:1175-1176`: bridges are processed first in the
  mutual clipping of surface fills, so a differing anchored
  bridge surface shifts the later surfaces on the same island.

## Ares boundary

- `crates/ares-core/src/project_slice/prepare_infill/bridge_over_infill/sparse_anchoring/arms_tail.rs`
  lateral arms generate anchoring lines through the generic
  multiline fill with the sweeps and density rescaling above,
  but never apply the odd-layer reversal. The emit path
  (`project_slice/fill_entities/lateral_lattice.rs`,
  `lateral_honeycomb.rs`) does reverse on odd layers, which is
  why emitted sparse lines already match Native.
- The reference point already matches: anchoring and emit both
  take the object bounding box center unless
  `separated_infills` selects a body box, mirroring
  `Fill.cpp:1672-1674`.

## Port

Reverse each generated anchoring polyline in both lateral
arms when the anchoring layer index is odd, mirroring
`FillLateralLattice::fill_surface` and
`FillLateralHoneycomb::fill_surface`. The anchoring layer
index has the same parity as the upstream relative layer id
(`Fill.cpp:1612`, layer id minus first layer id). No other
anchoring parameter changes: overlap stays 0, sweeps, density
rescaling and the separated body-box selection already match
the upstream calls above. Emit-path generation is unchanged.

## Witness

Tests in
`crates/ares-cli/tests/orca_parity/runner/lateral_bridge_anchoring.rs`
cover, on Native-resaved inputs with whole-G-code comparison
in both lanes: lateral-lattice and lateral-honeycomb on the
concentric-ironing fixture, both patterns on the arachne
fixture, and a crosshatch control on the concentric-ironing
fixture.

## Deferred

- `separated_infills=1` lateral anchoring keeps its existing
  body-box selection; only the reversal is added here.
- Multiline `>= 2` overlapped-line removal ordering
  (`FillRectilinear.cpp:2968`): the witnesses use multiline=1;
  re-measure the multiline=2 case after this port.
