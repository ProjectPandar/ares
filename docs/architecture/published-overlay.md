# Published overlay engine

Source: OrcaSlicer 2.5.5 `PresetBundle.cpp:6796-8082` and
`PublishSettings.cpp:598-628`. This slice applies a published 3MF payload to
the receiver's edited presets and project arrays. It does not mutate the
receiver and it never runs for the command line.

## Entry point

`crates/ares-core/src/profiles/published/overlay.rs` exposes the crate-internal
function:

```rust
apply_published_overlay(&PublishedOverlayInput) -> Result<PublishedOverlayOutput, SliceError>
```

Input: catalog handle, the receiver's installed filament names (the AppConfig
`filaments` section / visible-name list kept by the page), current
`PresetSelection`, edited process/printer/filament configs as
`ProjectSettingsRaw`, the receiver project settings and the parsed
`PublishedConfig`. Output: new process/printer configs, filament configs, slot
list, project config, `skipped_keys`, `material_replacements` and
`mixed_slot_relocations`. `PublishedConfig::config` keeps the decoded raw map
(`ProjectSettingsRaw`) so an empty list or `nil` override is not lost through
a fallback constructor. Published payload loading
(`project/load/published.rs`) runs `normalize_filament_values_to_variants`
(`PrintConfig.cpp:11439-11457`) after `ConfigBase::load`'s legacy composite
pass (`PrintConfig.cpp:10081-10135`). The session open path
(`PlaterSession::from_import_with_presets`) supplies the installed list and
applies the overlay to the selected receiver presets before composing the
project.

Preset configs are loaded through
`profiles/project_selection/collection/load.rs::load_config`, which applies
`Preset::normalize` (`Preset.cpp:533-577`), pads vectors with
`extend_default_config_length` and returns the inherited `filament_id`. The
overlay candidate scan does not load full configs: it reads only the identity
fields (name, alias, own `setting_id`, inherited `filament_id`, first
`filament_type`, first `filament_vendor`, catalogue position), and
`MaterialState::ensure_config` calls `load_config` only for a candidate that is
actually taken. This removes the per-file resolution of every full preset
configuration.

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
publishable retraction/z-hop allowlist; printer-class keys outside it are
contract excluded and never reported. The printer class is
`Preset::printer_options()`, matched by the sorted machine key set
(`options::is_printer_option_key`). Material keys are handled before process
and printer keys; the final skipped list therefore carries material entries
first and process/printer entries last (`PresetBundle.cpp:8057-8070`).

## Material pass (`S3b`)

`overlay_materials.rs` orchestrates the port of
`PresetBundle.cpp:6940-8037` across small modules:

- `catalog.rs`: loaded-collection candidates, `find_preset2` resolution,
  alias/setting-id/renamed scoring tiers and compatible/any searches.
  `published_filament_candidates` keeps every instantiated preset, including
  `OrcaFilamentLibrary` presets; only system records with
  `instantiation: false` are excluded (`PresetBundle.cpp:8189-8196`). System
  presets are visible only when the installed section names them or one of
  their `renamed_from` names (`Preset.cpp:978-1006`); user presets stay
  visible. `resolve_preset2` follows exact name, then `renamed_from`, then
  `generic_library_name` by exact library name (`Preset.cpp:3962-3982`).
  Candidate errors propagate; there is no hand-built fallback candidate.
- `overlay_place.rs`: slot growth, physical capacity limits, aliased-slot
  de-aliasing, project vector growth, colour seeding, placeholders and gap
  finalization. Growth and the gap check use the post-relocation entries.
- `overlay_growth.rs`: project array growth and flush-volume synchronization
  through `FilamentSlotState::resize_flush`, matching
  `update_multi_material_filament_presets` (`PresetBundle.cpp:7444-7445, 8933-9006`);
  flush resize errors propagate.
- `overlay_relocate.rs`: mixed-definition cell moves from a frozen snapshot
  (`PresetBundle.cpp:6330-6364`) and receiver mixed-slot moves after growth,
  colour and colour-type updates (`:6375-6455`). The physical boundary starts
  at colours minus mixes (`:4720-4724`). Source cells of mixed config moves
  stay in place; receiver moves clear their source. Relocations are recorded
  only when the slot changes.
- `overlay_slot.rs`: per-slot key application and `parse_mixed_components`
  (`FilamentMixer.cpp:172-190`). The receiver variant list is read once per
  key set; an element past the receiver vector grows it with the vector's
  first value (`ConfigOptionVector::set_at`, `Config.hpp:451-472`).
- `overlay_materials.rs` + `entry.rs`/`full.rs`/`state.rs`: per-entry
  processing, full detach, partial type gate, colour-only updates and mixed
  validation. Shared preset values stay shared by keeping values per preset
  name and building the per-slot list at the end. A detached copy enters the
  candidate list at its sorted preset position (`Preset.cpp:3685-3689`).
  Vector keys and integer vectors use `project_refresh::is_vector` and
  `integers()`.

Type-gate replacement scores exact name, `find_preset2` resolved name, alias or
bare name, `setting_id`, `filament_id`, vendor+type and type only; compatible
presets are scanned before all others, referenced-by-other-slot presets are
skipped, hidden presets are allowed from tier 3 upward, and a visible
same-family fallback re-points unavoidable aliases with the
`slot %1%: %2% -> %3%` notice. Published colour applies even when the type gate
refuses the keys. Full entries copy only keys the file carries for the
author's variant columns (`PresetBundle.cpp:7671-7865`), drop keys the copy
cannot align with `the file carries no value for its variant`, use the author
variant list as layout, include slot fallback and variants in the dedup key,
and seed the second slot's colour and colour type. Mixed definitions are
validated only when the file has a `filament_mixed_components` cell for the
slot (`:7629-7640`); negative or non-numeric components follow `stoi`.

## Comparison program

`tools/chain-probe/published-load.nix` builds `published-load-actions` with
`parse`, `keys`, `filter`, `variant`, `layout` and `overlay` modes; the recipe
writes `share/published-load/source-pin` and removes the pinned source path
from its store references. `keys` prints `Preset::printer_options()` and the
class of every `print_config_def` key; `overlay` gives `load_presets` an
`AppConfig` with the installed printer variant and installed filament names
and applies the payload through the same `Plater.cpp:9152-9260` parse path.

Tests in `crates/ares-cli/tests/orca_parity/published_overlay.rs`,
`published_materials.rs`, `published_materials_rest.rs`,
`published_visibility.rs` and `published_load.rs` compare real Creality
Ender-3, Bambu A1 and Bambu H2D receivers against the probe. The receiver
session is opened through the session path with explicit printer/process/
filament selection and neutral published metadata, so the receiver state has
the same composition as the published open. The probe receives the receiver's
process/printer configs and project keys; after opening the real published
file, process/printer changes, project changes, slots, notices, replacements,
relocations and every selected filament configuration are compared. No keys
are dropped from the filament comparison.
