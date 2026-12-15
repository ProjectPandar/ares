# Selected saved plates and sequential clearance

OrcaSlicer 2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) can
rearrange a saved plate during `--slice N` even when the user omits
`--arrange`. This extends the selected-plate rule in
[cli-saved-project-force-arrange.md](cli-saved-project-force-arrange.md).

## Native decision

`OrcaSlicer.cpp:1758–1768` clears `need_arrange` for the first BBL-family
3MF. The imported config supplies three optional `ConfigOptionFloat`
values (`libslic3r/PrintConfig.cpp:2823–2847`). The CLI stores them in
zero-initialized floats before applying the current config
(`OrcaSlicer.cpp:1370,1911–1916`). The current values remain doubles
(`libslic3r/Config.hpp:3047–3048`, `OrcaSlicer.cpp:4356–4358`).

`--arrange 1` forces placement. `--arrange 0` clears the flag at
`OrcaSlicer.cpp:5051–5066`. The later decision at `:5290–5311,5329–5341`
can set the flag again when all of these conditions hold.

- The BBL-family project has a valid positive plate selector and needs no
  bed adaptation (`:4414–4443`).
- The selected plate prints by object. Its explicit sequence takes
  precedence over the global sequence. A default plate inherits the global
  setting (`slic3r/GUI/PartPlate.cpp:359–382`).
- For at least one of `extruder_clearance_height_to_rod`,
  `extruder_clearance_height_to_lid` and `extruder_clearance_radius`, the
  saved float is nonzero and differs from the current double after promotion.

For example, `47.4` becomes `47.400001525878906` in the saved comparison,
whereas `47.5` survives the round trip exactly. Keep the precision change
local to this decision. Slicing and packing still use the current config.

## Rust boundary

In `crates/ares-core/src/project_slice`, retain the imported values across
saved CLI config composition. Apply the check at `state/placement.rs` after
transforms and orientation and before the final plate view. Scope it to
positive saved-preset CLI slicing on the original bed. Preserve the existing
forced and all-plate paths. Preset replacement, `--uptodate`, exports,
plain 3MFs and GUI placement are outside this change.

Reuse `plater/arrange_job/cli.rs::arrange_cli_project_plate` with the
same modifiers, plate selection and fit checks as explicit force. This is
the existing port of `OrcaSlicer.cpp:5619–5641,5679–5686,5814–5855,5957–6064`.
It resolves the effective sequence, prepares the selected and fixed items,
uses the sequential inflation in `libslic3r/Arrange.cpp:150–238`, calls
`arrangement::arrange` (`:1300–1337`) and maps the placements back to the
selected plate. Keep the shared arrangement code as the owner of packing.

## Verification

Compare live Native and Ares CLI exits, output files, stable report bytes
and complete ordered G-code in both reference modes. Use the existing
normalization for elapsed times and the generator line.

- Native-resave the `filament-group-sequential` by-object, incoming-tool
  and shared-tool projects. Each moves both cubes on plate 1. The by-layer
  control keeps their saved positions.
- On the by-object input, compare omitted arrangement, explicit `0` and
  explicit `1` on plate 1. Selector `0` without force keeps the saved poses.
- Use `scripts/gen-fixtures` for `validation/seam-two-nearest-control.3mf`.
  Have Native save it by object with rod heights `47.4` and `47.5`. Slice
  the resulting files unchanged. Only the first should move.
