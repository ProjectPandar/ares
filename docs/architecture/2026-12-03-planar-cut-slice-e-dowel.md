# Planar Cut Slice E: one manual prismatic dowel

Port the live planar dowel branch on `04645ee1f`. The input is one full FFF instance with one nonempty solid volume and a crossing horizontal cut at bed height `z`. The result is ordered upper, lower, pin: three separate replacement objects with one instance each. The two halves have a solid plus a negative hole tool; the pin is solid. This is not a boolean mesh cutout, a grouped result, or an arrangement.

## Pinned Orca behavior

Source pin: `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

- `src/slic3r/GUI/Gizmos/GLGizmoCut.cpp:2995–3026,3385–3388,3479–3499,3503–3518,3620–3637`: a valid manual connector is positioned relative to instance translation. Its prism height is doubled from the per-side value. Both halves are kept as separate objects; `CreateDowels` is set before `Cut::perform_with_plane`. This slice uses upper Place on Cut and lower Keep Orientation, the defaults in `GLGizmoCut.hpp:128–131`.
- `GLGizmoCut.cpp:4071–4123` selects the square prism from the four-sector unit cylinder in `src/libslic3r/TriangleMesh.cpp:936–977`, applies connector translation and scaling, and appends the unprocessed negative `Connector-1`. This slice uses zero connector spin.
- `src/libslic3r/CutUtils.cpp:27–52,100–166,316–370,396–410` and `CutUtils.hpp:16`: clone the untoleranced pin first, reset its volume rotation and Z offset, and emit it after the two halves. Add radial tolerance to both XY scales and height tolerance to total Z scale only for the hole tool. Clip the upper tool at `−0.05` mm and the lower tool at `+0.05` mm relative to the cut plane; both tools go through their respective mating faces. Install each processed tool as a negative volume after its solid, named `Connector-1_A` and `Connector-1_B`. Name the pin object with suffix `-Dowel-Connector-1`; its solid volume is `Connector-1`.
- `src/slic3r/GUI/Plater.cpp:19480–19492,10390` installs the replacements and drops each by its solid geometry (`src/libslic3r/Model.cpp:1896–1918`). In particular the upper negative tool may extend below bed Z=0; it must not lift the solid. Preserve XY and put all results on the source plate.

## Public interface and implementation boundary

```ts
await session.cut(object, instance, z, {
  dowel: {
    center: [136.75, 135],
    radius: 1.5,
    depthPerSide: 1.5,
    radiusTolerance: 0.25,
    heightTolerance: 0.5,
  },
});
```

`object` and `instance` index the current session as in the existing Cut calls. All coordinates and sizes are in millimetres: `center` is bed-space XY on the plane at scalar `z`; `radius` is the square circumradius; `depthPerSide` is half the untoleranced pin length; `heightTolerance` is added once to the total hole-tool height. The values must be finite, with positive radius/depth and nonnegative tolerances. The caller supplies an already valid in-footprint placement with room for the holes, not a connector to be interactively validated by this slice. This call is a distinct option form: no tilted frame, independent keep or placement settings, or `keepAsParts`. Existing Cut calls and defaults remain unchanged.

Carry the option through the existing worker Cut request and WASM adapter. `crates/ares-core/src/plater/cut.rs` validates and installs the single edit; `project/domain/cut.rs` owns result construction, reusing the existing cut-space mesh split, volume centering, and per-solid bed drop. Add the existing `ProjectVolumeType::NegativeVolume` as an ordered volume, not synthetic holes baked into the solid triangles. Preserve the live component vs instance transforms in edit replay. The existing scene serializer exposes the negative kind, and existing region slicing subtracts the later negative volume from the earlier solid. No new negative-volume slicing policy is needed.

## Public verification

The stock U1 `tests/parity/planar-cut/cut-frustum.3mf` fixture and the call above reproduce the pinned witness at `z=5`. The compiled headless probe replays valid GUI connector setup, invokes `Cut::perform_with_plane`, and installs/drops without arranging. Compare public **live** meshes, names, kinds, component/instance transforms and placed bounds against the Native **live** receipt; also verify order and source plate membership. Each half's solid matches the corresponding no-connector Native cut. Keep live meshes separate from Native archived/reopened meshes: the lower negative tool's re-centered local mesh has a different hash on reopen without changing its bed bounds.

| Result | Ordered volume kinds | Live solid Z in mm | Live negative tool Z in mm | Isolated plate 1, exact normalized lines |
|---|---|---|---|---|
| Upper | solid, negative | `[0,7]` | `[-0.05,1.75]` | 5,360 (no-hole control: 4,524) |
| Lower | solid, negative | `[0,5]` | `[3.25,5.05]` | 4,958 (no-hole control: 3,883) |
| Pin | solid | `[0,3]` | — | 2,460 |

For each result, begin a fresh browser session, perform the same public Cut, check the scene, and delete the other results through public session edits without moving, saving, or reloading the retained result. Slice public plate **1** from that live session. Feed each matching Native member projection (only one post-drop result, unchanged geometry and transforms) to the official and seed-0 seeded CLI lanes. Require exact ordered comparisons with `web/e2e/orcaGcode.ts` normalization only, retaining `extruder_ams_count`. The complete Native overlap archive fails `CLI_GCODE_PATH_CONFLICTS` (`-101`, exit 155) in both lanes, with or without a dowel; it is not an exact-G-code oracle. No change to Ares collision policy.

Commit the three focused browser cases before production changes. Against unmodified `04645ee1f` implementation/bindings, run through Native projection checks and successful public fixture loading to the dowel call; it must fail for missing behavior at runtime. Keep all 23 accepted Cut cases frozen and passing. Use existing time budgets and zero retries. Native coverage is required locally for this gate; if CI lacks the probe, report that lane as not executed, not as parity. If a Web package source file is added or split, also run the full CI Playwright `packages` project including its actual `bun pm pack`.

## Deferred

No save/reopen of this live result: `crates/ares-core/src/project/export/scene.rs:80–88` rejects negative volumes. Cut identity/connector metadata and re-cut are separate; Native `bbs_3mf.cpp:7883–7925` records that metadata, but these tests do not claim Ares persistence. Also defer plugs/snaps, tapered or non-square dowels, nonzero connector spin or multiple connectors, tilted/grouped or alternate placements, interactive connector editing/validation, contour or groove cuts, and general multi-volume or multi-instance inputs.
