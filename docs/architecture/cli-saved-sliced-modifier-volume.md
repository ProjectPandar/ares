# Saved sliced export with one parameter-modifier volume

## Boundary

OrcaSlicer v2.5.0 slices a saved BBL 3MF whose object carries a
`PARAMETER_MODIFIER` volume and writes the sliced package with the modifier
part record preserved (`src/libslic3r/Model.hpp:355,359` declares the type;
`src/libslic3r/Model.cpp:2910,2917,2947` maps `modifier_part`;
`src/libslic3r/Format/bbs_3mf.cpp:373,4528–4529,8344` reads and writes the
`subtype` attribute). On the saved sliced route nothing in `run()` counts or
refuses volume types (measured below, both lanes).

Included route:

```text
--slice 1 --arrange 0 --export-3mf export.3mf saved.3mf
```

on a one-plate saved project with one or more printable instances whose
volumes are `ModelPart` plus `ParameterModifier` volumes only. Ares currently
refuses this at three sites, checked in order:

1. `crates/ares-core/src/project/export/sliced/ids.rs:32–38`
   (`saved_print_object_id`): any non-`ModelPart` volume returns
   `sliced export requires printable instances of ordinary model parts`.
2. `crates/ares-core/src/project/export/saved.rs:350–351` (`saved_part`):
   any non-`ModelPart` volume returns `expected ordinary model parts`.
3. `crates/ares-core/src/project/export/scene.rs:88–97`: a
   `ParameterModifier` volume returns `unsupported("parameter modifiers")`
   when the preserved model is assembled through `scene::write`. Whether the
   sliced route reaches this site is part of the audit below; the refusal is
   lifted there only if the route reaches it.

## Measured witness (Native first, both lanes)

Tracked fixture `tests/parity/modifier-bottom-shell/arachne-one.3mf`
(X1C; one `normal_part`, one `modifier_part` carrying
`bottom_shell_layers=1`). The sibling `arachne-zero.3mf` differs only in
that setting (`0`). Canonicalized unsliced through Native, then sliced:

- Native (official and seeded): exit 0; 13 members; sliced
  `model_settings.config` retains `<part id="2" subtype="modifier_part">`
  with its name and matrix; `slice_info.config` reports the single object.
- The modifier changes the printed result in Native (official and seeded):
  G-code for `arachne-one` differs from `arachne-zero` by 4,805 lines
  (after the existing generated-by normalization), and from the same seed
  with the modifier part record removed and re-exported through Native by
  5,030 lines. The modifier is therefore not inert metadata: it selects
  region settings (here, bottom shell count) inside its volume.
- Ares (official and seeded, identical bytes): exit 243; stderr
  `Project export to export.3mf failed` / `Failed exporting 3mf files.
  sliced export requires printable instances of ordinary model parts`; no
  `export.3mf`. A ModelPart-only cube10 control exits 0 in Ares in both
  lanes, isolating the volume-type refusal as the single cause.

## Included

- Admit `ParameterModifier` volumes at the `ids.rs` and `saved.rs` refusal sites;
  keep refusing `NegativeVolume`, `SupportEnforcer`, and `SupportBlocker`
  with the existing messages, covered by refusal tests.
- Carry the modifier through the saved-model build: subtype and mesh are
  already copied by `model_part` (`saved.rs:359–367`,
  `geometry.rs:99–108` subtype strings, `xml.rs:191–192` writer). Audit
  `saved_part`'s per-volume settings lookup (`saved.rs:346–349`) and
  source-offset seeding for a modifier volume, which reaches `saved_part`
  only now.
- Upstream slicing semantics: a parameter modifier contributes region
  settings inside its mesh and no printed geometry of its own
  (`PrintApply.cpp:1032–1088`, `PrintObject.cpp:3664–3710` per the tracked
  fixture provenance). The modifier must reach slicing exactly that way:
  region settings only, not printed bounds or contours.
- Whole-archive parity test on the modifier case (existing sliced
  comparator, generated-by assertion, plate JSON byte equality) plus
  refusal tests for the other three subtypes, replacing no existing test.

## Audit of volume-type patterns (port or refuse)

| Site | Resolution |
|---|---|
| `sliced/ids.rs:32–38` | Port: admit `ModelPart \| ParameterModifier`; keep the printable requirement |
| `saved.rs:350–351` (`saved_part`) | Port: same admission; audit settings lookup/source offsets for modifiers |
| `scene.rs:88–97` | Lift the modifier refusal only if the sliced route reaches `scene::write`; otherwise leave unchanged |
| `mesh_resources.rs:64` (`is_unpainted_split_part`) | Unchanged: sharing stays `ModelPart`-only; modifiers never share |
| `geometry.rs:172,194` (STL loaders) | Unchanged: direct-STL route, not this route |
| `project_slice/bounds.rs:10`, `contour_z/mesh.rs:49`, `fill_entities/*/body_mesh.rs:38` | Port audit: printed bounds/contours stay `ModelPart`; confirm modifier settings still resolve per region |
| `gcode_emit/footprint.rs:38,193`, `brim/groups.rs:307`, `tool_transition/.../travel.rs:100`, `tool_ordering/recommend/geometry.rs:184` | Port audit: footprint/brim/travel bounds stay `ModelPart` (cites `Model.cpp:1448–1457` model-part bounding box); modifier must not enter printed bounds |
| `gcode_emit/layers/support_entry.rs:178–179`, `project_slice/extruders.rs:27–28` | Already `ModelPart \| ParameterModifier`: modifier extruder joins filament ordering; verify unchanged behaviour |
| `gcode_emit/brim/groups.rs:156–161` | Unchanged: modifier layers are neither positive nor negative brim entries |

## Deferred (each still refuses with a matching volume)

`NegativeVolume`, `SupportEnforcer`, and `SupportBlocker` in saved sliced
export (measured: Native exit 0 with subtype retained, Ares exit 243 at the
same gates); more than one plate; `--arrange 1` with a modifier;
multi-instance with a modifier; `--slice 0`; min-save; the unsliced saved
export and plater save routes (`scene.rs` stays refusing there unless the
sliced route proves it needs the lift).

## Verification

Native input generation first in each lane (official, seeded), then Native
sliced export, then Ares on the same bytes; whole-archive comparison through
the existing sliced comparator, plate JSON byte equality, and the
generated-by line assertion used by the saved match tests. Failing-first:
the modifier match test fails on the base (exit 243 at `ids.rs`); the three
refusal tests pass before and after. Regression cohort: the saved sliced
match/multi-instance/arrange tests in `export_3mf_sliced`, the
`modifier-bottom-shell` runner cases, and the rejection-module neighbours.
