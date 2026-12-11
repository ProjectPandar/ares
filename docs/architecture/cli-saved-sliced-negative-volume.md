# Saved sliced export with one negative volume

## Boundary

OrcaSlicer v2.5.0 slices a saved BBL 3MF whose object carries a
`NEGATIVE_VOLUME` volume and writes the sliced package with the negative
part record preserved. `Model.hpp:355-361` declares the type
(`NEGATIVE_VOLUME` :358); `Model.cpp:2910,2915` maps `negative_part` from
text and `:2946` maps it back; `bbs_3mf.cpp:373` names the `subtype`
attribute, the loader reads it at `:4528-4529`, and the writer emits it at
`:8344`. On the saved sliced route nothing upstream counts or refuses
volume types (measured below, both lanes).

Included route:

```text
--slice 1 --arrange 0 --export-3mf export.3mf saved.3mf
```

on a one-plate saved project with one or more printable instances whose
volumes are `ModelPart`, `ParameterModifier`, and `NegativeVolume` only.
Ares currently refuses a negative volume at two sites, checked in order:

1. `crates/ares-core/src/project/export/sliced/ids.rs:33-41`
   (`saved_print_object_id`): any volume outside
   `ModelPart | ParameterModifier` returns
   `sliced export requires printable instances of ordinary model parts`.
2. `crates/ares-core/src/project/export/saved.rs:249-252` (`saved_part`):
   any non-`ModelPart` volume returns `expected ordinary model parts`
   unless it is a modifier under `full_cli_slice`.

`crates/ares-core/src/project/export/scene.rs:94` also refuses negative
volumes on the unsliced scene route. The accepted modifier slice reached
the sliced route without lifting the modifier refusal at `scene.rs:95`;
whether this route reaches `scene.rs:94` is part of the audit below, and
the refusal is lifted there only if the route reaches it.

## Measured witness (Native first, both lanes)

Tracked fixture `tests/parity/seam-paint-volumes/x1c-hole-plain.3mf`
(X1C; one `normal_part`, one `negative_part`, support off). Canonicalized
unsliced through Native, then sliced:

- Native (official and seeded): exit 0; 13 members; sliced
  `model_settings.config` retains `<part id="2" subtype="negative_part">`
  with name `Part 12` and its matrix; the negative part carries no
  `source_*` metadata and no region options.
- The negative volume changes the printed result in Native (official and
  seeded): G-code for the witness differs from the same project with the
  negative part removed and re-exported through Native by 7,686 lines
  (after the comparator's generated-by normalization). It is not inert
  metadata: it subtracts from the printed part.
- Ares (official and seeded, identical bytes): exit 243; stderr
  `Project export to export.3mf failed` /
  `Failed exporting 3mf files. sliced export requires printable instances
  of ordinary model parts`; no `export.3mf`. The removal control exits 0
  in Ares in both lanes with the G-code byte-equal to Native after banner
  normalization, isolating the volume-type refusal as the single cause.

The belt fixtures do not isolate this gate and stay deferred: the belt
negative control (no volume, identical settings) also refuses in Ares
(`sliced 3MF requires printable instances per object`), and the belt
enforcer control refuses `belt_printer: support` without the volume. The
tracked residual blocker changes Native G-code by zero lines on its
geometry.

## Provenance audit (negative part fields vs the `bbs_3mf` writer)

The writer emits each field for every volume type
(`_add_model_config_file_to_archive`, `bbs_3mf.cpp:8334-8424`); the
negative record differs only through which data its volume carries:

| Field | Upstream writer | Ares destination | Resolution |
|---|---|---|---|
| `id`, `subtype` | `:8340-8344` (`type_to_string(stored_type)`, `Model.cpp:2946`) | `xml.rs:202-203` via `Part::subtype` (`geometry.rs:103`) | Already correct once admitted; subtype writes `negative_part` |
| `name` | `:8351` (`NAME_KEY`, when non-empty) | `xml.rs:204` `part.mesh.name` from `model_part` (`saved.rs:272`) | Verbatim copy; no change |
| `matrix` | `:8362-8372`: `volume->get_matrix() * volume->source.transform.get_matrix()` (`:8364`) | `xml.rs:197-198` from `Part.matrix`; `model_part` (`saved.rs:283`) sets `transform().then(source_transform())` | Same composition the ModelPart and modifier paths use; built-transform stage applies instance placement as for them |
| `source_file/object_id/volume_id/offset_*` x6 | `:8374-8393`, gated on `!volume->source.input_file.empty()` (`:8380`) | `xml.rs:205` writes the block only when `source_file` non-empty; `apply_loaded_source` (`geometry.rs:71-88`) | **Do not synthesize.** A loaded negative volume carries no source input file (measured: Native writes no `source_*` for it in either archive), so `saved_part` must take the modifier-style early return and never reach `apply_loaded_source` or the `project_source_provenance` fallback (`saved.rs:222` already skips non-ModelPart). Synthesizing `source_file` would make `xml.rs:205` emit a block Native never writes |
| `source_in_inches` / `source_in_meters` | `:8389-8392`, inside the same source block | `apply_loaded_source` metadata (`geometry.rs:81-87`) | Unreachable for a negative with empty source, exactly as for the modifier branch; not synthesized |
| config options | `:8396-8403`: every `volume->config.keys()` entry | `Part.metadata` (`xml.rs:206`); parsed at load into `PartSettings.options` (`part_metadata.rs:65-70`) | Extend metadata with `part.options` in the negative branch, mirroring the modifier branch (`saved.rs:256`); the witness carries none, so the record stays name/matrix/mesh_stat |
| `mesh_stat` | `:8415-8422` from `volume->mesh().stats().repaired_errors` | `xml.rs:208-214`; zeros when `Part.mesh_stat` is `None` | Set from `repair_statistics()` under `full_cli_slice`, mirroring the modifier branch (`saved.rs:257-259`), so non-zero stats survive instead of collapsing to zero |

`saved_part` also looks up part settings by volume id (`saved.rs:245-248`)
before the type gate; a negative volume carries a settings entry in the
witness (measured), and the lookup stays as-is.

## Included

- Admit `NegativeVolume` volumes at the `ids.rs` and `saved.rs` refusal
  sites under the same conditions as the modifier (full sliced route);
  keep refusing `SupportEnforcer` and `SupportBlocker` with the existing
  messages, covered by refusal tests.
- Negative branch in `saved_part`: `model_part` copy (subtype, mesh,
  matrix), extend metadata with the part's options, set `mesh_stat` under
  `full_cli_slice`, and return without source provenance seeding or
  `apply_loaded_source` (audit above). `project_source_provenance`
  already skips non-ModelPart parts.
- Upstream slicing semantics: a negative volume is a subtractor with no
  region and no parent (`PrintApply.cpp:1171-1173`); region slices clip
  preceding regions by it (`PrintObjectSlice.cpp:497-510`). The Ares
  slicer already implements exactly this: `region_graph.rs:136-143`
  records a region-less negative, `region_slices/complex.rs:51-73`
  subtracts it from predecessors, raw intersections include negatives
  (`raw_intersections.rs:312`). Confirm no printed-bounds consumer admits
  it (bounds stay ModelPart-based) rather than adding new machinery.
- Whole-archive parity test on the X1C negative case (comparator:
  plate G-code after banner normalization, `3D/Objects` and
  `model_settings` object records unordered, everything else strict),
  replacing the belt negative refusal case — which never isolated the
  gate — while keeping enforcer/blocker refusal coverage unchanged.

## Audit of volume-type patterns (port or refuse)

| Site | Resolution |
|---|---|
| `sliced/ids.rs:33-41` | Port: add `NegativeVolume` to the admitted set; keep printable requirement |
| `saved.rs:249-252` (`saved_part`) | Port: admit negative under `full_cli_slice` with the modifier-style early return (no source provenance) |
| `scene.rs:88-97` | Lift the negative refusal only if the sliced route reaches `scene::write`; otherwise leave unchanged (modifier precedent) |
| `mesh_resources.rs` (`is_unpainted_split_part`) | Unchanged: sharing stays `ModelPart`-only; negatives never share |
| `geometry.rs:103-106` | Already maps `negative_part`; no change |
| `project/region_graph.rs:136-143` | Already records region-less negatives (PrintApply parity); confirm unchanged |
| `project_slice/raw_intersections.rs:312`, `region_slices/complex.rs:51-73` | Already slice and subtract negatives; confirm via the parity witness |
| `project_slice/bounds*`, `gcode_emit/footprint.rs`, `brim/groups.rs:156` | Port audit: printed bounds/brim stay ModelPart-based, negatives are neither positive nor negative brim entries; verify unchanged |

## Deferred (each still refuses or is unmeasured on this route)

`SupportEnforcer` and `SupportBlocker` in saved sliced export (measured:
Native exit 0 with subtype retained, Ares exit 243 at the same gates, but
the enforcer's belt control refuses for a second cause and the tracked
blocker is inert); belt-printed saved sliced projects, negative or plain
(separate printable-instance refusal); more than one plate; `--arrange 1`
with a negative volume; multi-instance with a negative volume; `--slice
0`; min-save; the unsliced saved export and plater save routes
(`scene.rs` stays refusing there unless the sliced route proves it needs
the lift).

## Verification

Native input generation first in each lane (official, seeded), then Native
sliced export, then Ares on the same bytes; whole-archive comparison
through the existing sliced comparator. Failing-first: the negative match
test fails on the base (exit 243 at `ids.rs`); the removal-control and
modifier tests pass before and after; enforcer/blocker refusal tests pass
before and after. Regression cohort: the saved sliced match,
multi-instance, arrange, and modifier tests in `export_3mf_sliced`, plus
`cargo fmt --check`, clippy with `-D warnings`, and the wasm32 check.
