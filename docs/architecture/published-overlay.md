# Published overlay engine

Source: OrcaSlicer 2.5.5 `PresetBundle.cpp:6796-8082` and
`PublishSettings.cpp:598-628`. This slice applies a published 3MF payload to
the receiver's edited presets and project arrays. It does not mutate the
receiver and it never runs for the command line.

## Entry point

`crates/ares-core/src/profiles/published/overlay.rs` exports one function:

```rust
apply_published_overlay(&PublishedOverlayInput) -> Result<PublishedOverlayOutput, SliceError>
```

Input: catalog handle, current `PresetSelection`, edited process/printer
configs, edited filament configs, current project arrays and the parsed
`PublishedConfig`. Output: new process/printer configs, filament configs,
slot list, project config, `skipped_keys`, `material_replacements` and
`mixed_slot_relocations`. The receiver's existing catalog and preset types are
reused; no second preset store is introduced.

## Process and printer pass (`S3a`)

`overlay.rs::apply_process_printer` ports
`PresetBundle.cpp:6796-6938, 8038-8082`. Structural keys are skipped silently.
For each published key the base name is derived by `publish_base_key`; scalar
keys apply only when the receiver has the option. Whole vectors require equal
source and receiver lengths. `key#N` entries address one element: on a
single-extruder receiver the first serialized variant of a base key collapses
onto slot 0 and the rest are reported as skipped; on a multi-extruder receiver
the element maps positionally. When the file carries the pass layout,
`layout.rs::resolve_slot_with_raw` resolves the author's extruder identity and
variant to the receiver element. The printer pass is restricted to the
publishable retraction/z-hop allowlist; other printer keys are contract
excluded and never reported. Every unapplied published key that is neither
structural nor contract excluded is appended to `skipped_keys` in published
order.

## Material pass (`S3b`)

`overlay_materials.rs` orchestrates the port of
`PresetBundle.cpp:6940-8037` in four small modules:

- `overlay_place.rs`: slot growth up to the extruder maximum, physical
  capacity limits, unassigned-mixed placeholders, receiver mixed-slot
  relocation and authored mixed-definition relocation.
- `overlay_growth.rs`: project array growth with default fills and colour
  seeding, and cell movement for mixed definitions.
- `overlay_slot.rs`: candidate scoring, full-detach deduplication, mixed
  component validation, mixed placeholder finalization and per-slot key
  application.
- `overlay_materials.rs`: per-entry processing, full material detach with
  `(Published)` naming, partial material type gate with compatible then visible
  search, colour-only updates, mixed definitions and skipped key reporting.

Full entries start from the receiver slot's config, overlay `full_keys`,
apply colour, make the preset universal and detach under a unique base name;
duplicate full entries reuse the first detached preset. Partial entries apply
only when the receiver type matches the published type, or a catalog candidate
with a compatible type is found; otherwise every entry key is reported as
skipped. Colour-only entries update `filament_colour` and
`filament_multi_colour`. Project slot vectors grow in lockstep and preserve
existing values. Mixed definitions follow the receiver slot, move to free tail
slots when needed, validate two-or-more components against the final mixed
layout, and finalize rejected or capacity placeholders as virtual empty mixed
slots.

## Comparison program

`tools/chain-probe/published-load.nix` builds `published-load-actions` with the
`overlay` mode alongside parse/keys/filter/variant/layout; the recipe writes
`share/published-load/source-pin` and removes the pinned source path from its
store references. Overlay test cases live in
`crates/ares-cli/tests/orca_parity/published_overlay.rs` and
`published_materials.rs` and cover scalar, whole vector equal/other size,
two-to-one and one-to-two extruder keys with and without layout, structural
and printer contract keys, full material, partial material matching and other
type with and without a catalog replacement, colour only, growth beyond the
nozzle count, growth beyond the slot maximum and a mixed definition that must
move slots.
