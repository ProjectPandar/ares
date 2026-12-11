# Saved sliced export with one support enforcer volume

## Boundary

OrcaSlicer v2.5.0 slices a saved BBL 3MF whose object carries a
`SUPPORT_ENFORCER` volume on a support-enabled non-belt printer and writes
the sliced package with the enforcer part record preserved; the enforcer
forces support contacts under the shallow slab it intersects, changing the
printed result. `Model.hpp:355-361` declares the type
(`SUPPORT_ENFORCER` :361); `Model.cpp:2919` maps `support_enforcer` from
text and `:2948` maps it back; `bbs_3mf.cpp:373` names the `subtype`
attribute, the loader reads it at `:4528-4529`, and the writer emits it at
`:8344`. `PrintObject::slice_support_volumes` (`PrintObjectSlice.cpp:1745`)
slices enforcer volumes per layer, and `SupportMaterial.cpp:1741-1760`
forces support contacts "as if with 90 degrees of slope" for the
intersection of the enforcer with a layer slice minus the expanded lower
layer. Nothing upstream on the saved sliced route refuses volume types
(measured below, both lanes).

Included route:

```text
--slice 1 --arrange 0 --export-3mf export.3mf saved.3mf
```

on a one-plate support-enabled saved project whose volumes are `ModelPart`,
`ParameterModifier`, `NegativeVolume`, and `SupportEnforcer` only. Ares
currently refuses an enforcer at two sites, checked in order:

1. `crates/ares-core/src/project/export/sliced/ids.rs:34-42`
   (`saved_print_object_id`): any volume outside
   `ModelPart | ParameterModifier | NegativeVolume` returns
   `sliced export requires printable instances of ordinary model parts`.
2. `crates/ares-core/src/project/export/saved.rs:243-251` (`saved_part`):
   any non-`ModelPart` volume returns `expected ordinary model parts`
   unless it is a modifier or negative volume under `full_cli_slice`.

`crates/ares-core/src/project/export/scene.rs:96` also refuses enforcers on
the unsliced scene route. The accepted modifier and negative slices reached
the sliced route without lifting their scene refusals; whether this route
reaches `scene.rs:96` is part of the audit below, and the refusal is lifted
there only if the route reaches it.

## Measured witness (Native first, both lanes)

Synthetic wedge project (legs plus a shallow ~11° sloped slab) exported and
resaved through Native with BBL X1C settings and `enable_support=1`
(`tree(auto)`), with one enforcer box volume intersecting the slab
underside. The same project without the enforcer part is the removal
control; a flat-deck bridge variant is retained as the inert diagnostic
(the deck already receives support in its control, so its enforcer changes
0 G-code lines).

- Native (official and seeded): exit 0; 13 members; sliced
  `model_settings.config` retains
  `<part id="2" subtype="support_enforcer">` with name `enforcer` and its
  matrix; no `source_*` metadata.
- The enforcer changes the printed result in Native (official and seeded):
  G-code for the witness differs from the removal control by 14,136 lines
  (after banner normalization) — added support toolpaths under the shallow
  slab. It is not inert metadata.
- Ares (official and seeded, identical bytes): exit 243; stderr
  `Project export to export.3mf failed` /
  `Failed exporting 3mf files. sliced export requires printable instances
  of ordinary model parts`; no `export.3mf`. The removal control exits 0 in
  Ares in both lanes with the G-code byte-equal to Native after banner
  normalization, isolating the volume-type refusal as the single cause.

The belt enforcer fixture does not isolate this gate and stays deferred:
its control (no enforcer volume, identical settings) refuses in Ares with
`unsupported project feature: belt_printer: support`. Blockers stay
refused: the tracked X1C blocker changes Native G-code by zero lines on its
geometry, so it cannot witness admission.

## Provenance audit (enforcer part fields vs the `bbs_3mf` writer)

The writer emits each field for every volume type
(`_add_model_config_file_to_archive`, `bbs_3mf.cpp:8334-8424`); the
enforcer record differs only through which data its volume carries. The
resolution is the same early-return shape the negative audit established:

| Field | Upstream writer | Ares destination | Resolution |
|---|---|---|---|
| `id`, `subtype` | `:8340-8344` (`type_to_string(stored_type)`, `Model.cpp:2948`) | `xml.rs` via `Part::subtype` (`geometry.rs:105`) | Already correct once admitted; subtype writes `support_enforcer` |
| `name` | `:8351` (`NAME_KEY`, when non-empty) | `part.mesh.name` from `model_part` (`saved.rs`) | Verbatim copy; no change |
| `matrix` | `:8362-8372`: `volume->get_matrix() * volume->source.transform.get_matrix()` (`:8364`) | `Part.matrix`; `model_part` composes `transform().then(source_transform())` | Same composition the ModelPart, modifier, and negative paths use; measured sliced matrix is the input composition plus instance placement, as for them |
| `source_file/object_id/volume_id/offset_*` x6 | `:8374-8393`, gated on `!volume->source.input_file.empty()` (`:8380`) | written only when `source_file` is non-empty; `apply_loaded_source` (`geometry.rs`) | **Do not synthesize.** A loaded enforcer carries no source input file (measured: Native writes no `source_*` for it in either archive), so `saved_part` takes the modifier-style early return and never reaches `apply_loaded_source` or the `project_source_provenance` fallback (`saved.rs` already skips non-ModelPart). Synthesizing `source_file` would emit a block Native never writes |
| `source_in_inches` / `source_in_meters` | `:8389-8392`, inside the same source block | `apply_loaded_source` metadata (`geometry.rs`) | Unreachable for an enforcer with empty source, exactly as for the modifier branch; not synthesized |
| config options | `:8396-8403`: every `volume->config.keys()` entry | `Part.metadata`; parsed at load into `PartSettings.options` | Extend metadata with `part.options` in the enforcer branch, mirroring the modifier/negative branch; the witness carries none, so the record stays name/matrix/mesh_stat |
| `mesh_stat` | `:8415-8422` from `volume->mesh().stats().repaired_errors` | zeros when `Part.mesh_stat` is `None` | Set from `repair_statistics()` under `full_cli_slice`, mirroring the modifier/negative branch, so non-zero stats survive instead of collapsing to zero |

`saved_part` also looks up part settings by volume id (`saved.rs:240-243`)
before the type gate. The witness input is Native-written and loads in Ares
(the removal control and the refusal both prove the load path); whether the
lookup finds an entry for the enforcer volume id is part of the audit, and
the lookup stays as-is unless the witness proves otherwise (the negative
audit found the entry present).

## Slice-info support flags (support-enabled witness audit)

The support-enabled witness also exposes two hardcoded `slice_info.config`
values on this route (`project/export/xml.rs`): `support_used` and the
filament `used_for_support` were both literal `false`, while Native writes
`true` whenever support is enabled or filament support volume is used.
Upstream derives them independently (`bbs_3mf.cpp:8786`, `:8927`):
`plate_data->is_support_used` comes from `Print::is_support_used()`
(`PartPlate.cpp:8490`), set in `PrintApply.cpp:1389-1392` from the full
config `enable_support` and OR-ed per object at `:2273`; a filament's
`used_for_support` is `support_volumes_per_extruder[id] > EPSILON`
(`bbs_3mf.cpp:782-783`, `EPSILON` = 1e-4 at `libslic3r.h:57`). The sliced
archive therefore carries `support_used` (full resolved object options
OR any resolved object option, computed where the archive facts are built
from the same resolved views) and the writer emits both flags from the
archive and the processor statistics' first support volume. Support-off
archives keep the previous literal `false` bytes.

## Included

- Admit `SupportEnforcer` volumes at the `ids.rs` and `saved.rs` refusal
  sites under the same conditions as the modifier and negative volumes
  (full sliced route); keep refusing `SupportBlocker` (and painted
  enforcer facets, if measured to refuse elsewhere) with the existing
  messages, covered by refusal tests.
- Enforcer branch in `saved_part`: `model_part` copy (subtype, mesh,
  matrix), extend metadata with the part's options, set `mesh_stat` under
  `full_cli_slice`, and return without source provenance seeding or
  `apply_loaded_source` (audit above). `project_source_provenance` already
  skips non-ModelPart parts.
- Upstream slicing semantics: enforcers are sliced per layer and force
  support contacts where they intersect a layer above its lower layer
  (`PrintObjectSlice.cpp:1745`, `SupportMaterial.cpp:1741-1760`). The Ares
  slicer already implements this on the non-belt engine:
  `project_slice/support_material/project.rs:94` slices enforcer volumes,
  and `project/region_graph.rs` records enforcers outside regions. Confirm
  no printed-bounds consumer admits it as a region rather than adding new
  machinery; the parity witness proves the printed result.
- Whole-archive parity test on the X1C wedge enforcer case (comparator:
  plate G-code after banner normalization, `3D/Objects` and
  `model_settings` object records unordered, everything else strict),
  replacing the belt enforcer refusal case — which never isolated the
  gate — with the wedge removal control, while keeping belt enforcer and
  blocker refusal coverage unchanged.

## Audit of volume-type patterns (port or refuse)

| Site | Resolution |
|---|---|
| `sliced/ids.rs:34-42` | Port: add `SupportEnforcer` to the admitted set; keep printable requirement |
| `saved.rs:243-251` (`saved_part`) | Port: admit enforcer under `full_cli_slice` with the modifier-style early return (no source provenance) |
| `scene.rs:96` | Lift the enforcer refusal only if the sliced route reaches `scene::write`; otherwise leave unchanged (modifier/negative precedent) |
| `mesh_resources.rs` (`is_unpainted_split_part`) | Unchanged: sharing stays `ModelPart`-only; enforcers never share |
| `geometry.rs:105` | Already maps `support_enforcer`; no change |
| `project/region_graph.rs:60,149,255` | Already records enforcers outside regions; confirm unchanged |
| `project_slice/support_material/project.rs:94` | Already slices enforcer volumes for support generation; confirm via the parity witness |
| `project_slice/bounds*`, brim/footprint consumers | Port audit: printed bounds stay ModelPart-based, enforcers are neither positive nor negative entries; verify unchanged |

## Deferred (each still refuses or is unmeasured on this route)

`SupportBlocker` in saved sliced export (tracked blocker is inert on its
geometry); the belt enforcer on this route (belt control refuses for a
second cause); painted enforcer facets; more than one enforcer volume;
enforcer combined with `--arrange 1`, `--min-save`, `--slice 0`, or more
than one plate/instance beyond the existing gates; the unsliced saved
export and plater save routes (`scene.rs` stays refusing there unless the
sliced route proves it needs the lift).

## Verification

Native input generation first in each lane (official, seeded), then Native
sliced export, then Ares on the same bytes; whole-archive comparison
through the existing sliced comparator. Failing-first: the enforcer match
test fails on the base (exit 243 at `ids.rs`); the removal-control,
modifier, and negative tests pass before and after; belt enforcer and
blocker refusal tests pass before and after. Regression cohort: the saved
sliced export tests in `export_3mf_sliced` in both lanes, plus
`cargo fmt --check`, clippy with `-D warnings` (native and wasm32), and
the ROOT diff stays empty.
