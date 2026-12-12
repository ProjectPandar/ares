# Saved sliced export with one support blocker volume

## Boundary

OrcaSlicer v2.5.0 slices a saved BBL 3MF whose object carries a
`SUPPORT_BLOCKER` volume on a support-enabled non-belt printer and writes
the sliced package with the blocker part record preserved; the blocker
removes support contacts where it intersects the support region, changing
the printed result. `Model.hpp:355-362` declares the type
(`SUPPORT_BLOCKER` :360); `Model.cpp:2921-2922` maps `support_blocker`
from text and `:2949` maps it back; `bbs_3mf.cpp:373` names the `subtype`
attribute, the loader reads it at `:4528`, and the writer emits it at
`:8344`. `Print.hpp:525-527` exposes `slice_support_blockers()` over
`PrintObject::slice_support_volumes` (`PrintObjectSlice.cpp:1745`), which
slices every volume of the type per layer; grid support subtracts blocker
slices from the overhang contacts (`Support/SupportMaterial.cpp:1592`)
and tree support consumes them as anti-overhang
(`Support/TreeModelVolumes.cpp:111`). Nothing upstream on the saved
sliced route refuses volume types (measured below, both lanes).

Included route:

```text
--slice 1 --arrange 0 --export-3mf export.3mf saved.3mf
```

on a one-plate support-enabled saved project whose volumes are `ModelPart`,
`ParameterModifier`, `NegativeVolume`, `SupportEnforcer`, and
`SupportBlocker` only. Ares currently refuses a blocker at two sites,
checked in order:

1. `crates/ares-core/src/project/export/sliced/ids.rs:34-43`
   (`saved_print_object_id`): any volume outside `ModelPart |
   ParameterModifier | NegativeVolume | SupportEnforcer` returns `sliced
   export requires printable instances of ordinary model parts`.
2. `crates/ares-core/src/project/export/saved.rs:243-252` (`saved_part`):
   any non-`ModelPart` volume returns `expected ordinary model parts`
   unless it is a modifier, negative, or enforcer volume under
   `full_cli_slice`.

`crates/ares-core/src/project/export/scene.rs:97` also refuses blockers
on the unsliced scene route. The accepted modifier, negative, and
enforcer slices reached the sliced route without lifting their scene
refusals; whether this route reaches `scene.rs:97` is part of the audit
below, and the refusal is lifted there only if the route reaches it.

## Measured witness (Native first, both lanes)

Synthetic porch project (a wide base, a block, and a top plate whose
underside overhang receives tree support standing on the base top in the
control; the plate is inset inside the base footprint so the support
footprint stays inside the object footprint) exported and resaved through
Native with BBL X1C settings and `enable_support=1` (`tree(auto)`), with
one blocker box (`x[17,35] y[11,33] z[8,18]`) covering the whole
underside overhang region. The same project without the blocker part is
the removal control. An earlier flat-deck bridge witness was live in
Native but its tree-support footprint extends beyond the object footprint
in the plate JSON (a pre-existing divergence outside this route), so this
geometry insets the plate instead.

- Native (official and seeded): exit 0; 13 members; sliced
  `model_settings.config` retains
  `<part id="2" subtype="support_blocker">` with name `blocker` and its
  matrix; no `source_*` metadata.
- The blocker changes the printed result in Native (official and seeded):
  G-code for the witness differs from the removal control by 21,600 lines
  (after banner normalization) — all support under the plate underside is
  removed (−10,142 lines). It is not inert metadata. This replaces
  the earlier inert X1C blocker witness (tracked residual fixture: 0
  differing lines because its support region was not covered), which
  cannot witness admission.
- Ares (official and seeded, identical bytes): exit 243; stderr
  `Project export to export.3mf failed` /
  `Failed exporting 3mf files. sliced export requires printable instances
  of ordinary model parts`; no `export.3mf`. The removal control exits 0
  in Ares in both lanes with the G-code byte-equal to Native after banner
  normalization, isolating the volume-type refusal as the single cause.

## Provenance audit (blocker part fields vs the `bbs_3mf` writer)

The writer emits each field for every volume type
(`_add_model_config_file_to_archive`, `bbs_3mf.cpp:8334-8424`); the
blocker record differs only through which data its volume carries. The
resolution is the same early-return shape the enforcer audit established:

| Field | Upstream writer | Ares destination | Resolution |
|---|---|---|---|
| `id`, `subtype` | `:8340-8344` (`type_to_string(stored_type)`, `Model.cpp:2949`) | `xml.rs` via `Part::subtype` (`geometry.rs:106`) | Already correct once admitted; subtype writes `support_blocker` |
| `name` | `:8351` (`NAME_KEY`, when non-empty) | `part.mesh.name` from `model_part` (`saved.rs`) | Verbatim copy; no change |
| `matrix` | `:8362-8372`: `volume->get_matrix() * volume->source.transform.get_matrix()` (`:8364`) | `Part.matrix`; `model_part` composes `transform().then(source_transform())` | Same composition the ModelPart, modifier, negative, and enforcer paths use; measured sliced matrix is the input composition plus instance placement, as for them |
| `source_file/object_id/volume_id/offset_*` x6 | `:8374-8393`, gated on `!volume->source.input_file.empty()` (`:8380`) | written only when `source_file` is non-empty; `apply_loaded_source` (`geometry.rs`) | **Do not synthesize.** A loaded blocker carries no source input file (measured: Native writes no `source_*` for it in either archive), so `saved_part` takes the modifier-style early return and never reaches `apply_loaded_source` or the `project_source_provenance` fallback (`saved.rs` already skips non-ModelPart). Synthesizing `source_file` would emit a block Native never writes |
| `source_in_inches` / `source_in_meters` | `:8389-8392`, inside the same source block | `apply_loaded_source` metadata (`geometry.rs`) | Unreachable for a blocker with empty source, exactly as for the modifier branch; not synthesized |
| config options | `:8396-8403`: every `volume->config.keys()` entry | `Part.metadata`; parsed at load into `PartSettings.options` | Extend metadata with `part.options` in the blocker branch, mirroring the modifier/negative/enforcer branch; the witness carries none, so the record stays name/matrix/mesh_stat |
| `mesh_stat` | `:8415-8422` from `volume->mesh().stats().repaired_errors` | zeros when `Part.mesh_stat` is `None` | Set from `repair_statistics()` under `full_cli_slice`, mirroring the modifier/negative/enforcer branch, so non-zero stats survive instead of collapsing to zero |

`saved_part` also looks up part settings by volume id (`saved.rs:240-242`)
before the type gate. The witness input is Native-written and loads in Ares
(the removal control and the refusal both prove the load path); whether the
lookup finds an entry for the blocker volume id is part of the audit, and
the lookup stays as-is unless the witness proves otherwise (the enforcer
audit found the entry present).

## Slice-info support flags (support-enabled witness)

The support-enabled route already derives the `slice_info.config`
`support_used` and filament `used_for_support` flags from the resolved
support settings and support volumes (enforcer slice,
`project/export/xml.rs`); the blocker witness is support-enabled with
support present in both archives, so the whole-archive comparison covers
those flags unchanged. No additional slice-info change is included.

## Included

- Admit `SupportBlocker` volumes at the `ids.rs` and `saved.rs` refusal
  sites under the same conditions as the modifier, negative, and enforcer
  volumes (full sliced route); keep every other volume gate unchanged.
- Blocker branch in `saved_part`: `model_part` copy (subtype, mesh,
  matrix), extend metadata with the part's options, set `mesh_stat` under
  `full_cli_slice`, and return without source provenance seeding or
  `apply_loaded_source` (audit above). `project_source_provenance` already
  skips non-ModelPart parts.
- Upstream slicing semantics: blockers are sliced per layer and subtracted
  from support contacts / consumed as tree anti-overhang
  (`PrintObjectSlice.cpp:1745`, `SupportMaterial.cpp:1592`,
  `TreeModelVolumes.cpp:111`). The Ares slicer already implements this on
  the non-belt engine: `project_slice/support_material/project.rs:97-111`
  slices blocker volumes for support generation (tree and grid), and
  `project/region_graph.rs` records blockers outside regions. Confirm no
  printed-bounds consumer admits it as a region rather than adding new
  machinery; the parity witness proves the printed result.
- Whole-archive parity test on the X1C porch blocker case (comparator:
  plate G-code after banner normalization, `3D/Objects` and
  `model_settings` object records unordered, everything else strict),
  replacing the residual-fixture blocker refusal case — which never
  isolated a live effect — with the porch witness and its removal
  control. The belt enforcer refusal case stays unchanged.

## Audit of volume-type patterns (port or refuse)

| Site | Resolution |
|---|---|
| `sliced/ids.rs:34-43` | Port: add `SupportBlocker` to the admitted set; keep printable requirement |
| `saved.rs:243-252` (`saved_part`) | Port: admit blocker under `full_cli_slice` with the modifier-style early return (no source provenance) |
| `scene.rs:97` | Lift the blocker refusal only if the sliced route reaches `scene::write`; otherwise leave unchanged (modifier/negative/enforcer precedent) |
| `mesh_resources.rs` (`is_unpainted_split_part`) | Unchanged: sharing stays `ModelPart`-only; blockers never share |
| `geometry.rs:106` | Already maps `support_blocker`; no change |
| `project/region_graph.rs:60,149,256` | Already records blockers outside regions; confirm unchanged |
| `project_slice/support_material/project.rs:97-111` | Already slices blocker volumes for support generation; confirm via the parity witness |
| `project_slice/bounds*`, brim/footprint consumers | Port audit: printed bounds stay ModelPart-based, blockers are neither positive nor negative entries; verify unchanged |

## Deferred (each still refuses or is unmeasured on this route)

More than one blocker volume; a blocker combined with an enforcer (or
modifier/negative) volume on one object beyond the existing type gates;
the belt blocker on this route; painted blocker facets; blocker combined
with `--arrange 1`, `--min-save`, `--slice 0`, or more than one
plate/instance beyond the existing gates; the unsliced saved export and
plater save routes (`scene.rs` stays refusing there unless the sliced
route proves it needs the lift).

## Verification

Native input generation first in each lane (official, seeded), then Native
sliced export, then Ares on the same bytes; whole-archive comparison
through the existing sliced comparator. Failing-first: the blocker match
test fails on the base (exit 243 at `ids.rs`); the removal-control,
modifier, negative, and enforcer tests pass before and after; the belt
enforcer refusal test passes before and after. Regression cohort: the
saved sliced export tests in `export_3mf_sliced` in both lanes against the
base, zero pass-to-fail; plus `cargo fmt --check`, clippy with
`-D warnings` (native and wasm32), and the ROOT diff stays empty.
