# Embedded project legacy support and wall changes

## Upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`),
`src/libslic3r/Config.cpp`, `ConfigBase::load_from_json`:

- When the authored scalar `support_type` is `hybrid(auto)`, the loader
  binds `tree(auto)`, queues `support_type` and `support_style` in that
  order, and sets `support_style` to `tree_hybrid` after reading the
  document (`:986–995,1066–1070`). This derived assignment supersedes an
  explicit style and does not depend on the project name.
- When there is a key to append and the document name is exactly
  `project_settings` (the `name` key is ASCII-case-insensitive, `:948–951`),
  the loader updates `different_settings_to_system`. It preserves the
  authored `wall_sequence` entries if the legacy wall order is
  `outer wall/inner wall/infill`, `infill/outer wall/inner wall`, or
  `inner-outer-inner wall/infill` (`:996–1005`). Otherwise each nonempty
  column loses its first `wall_sequence` occurrence and the immediately
  following semicolon, if any (`:1077–1114`). This happens before checking for
  existing append keys, including when the append keys are already present.
- The loader appends absent keys to the process column (`:1117–1147`). A
  column emptied by removal takes its first key without a separator, just
  like an initially empty column. A zero-column list still gets one column
  each for process, the loaded filaments, and machine (`:1078–1083`).

The CLI uses these columns when refreshing unlisted settings from system
presets (`src/OrcaSlicer.cpp:2775–2779,3164–3195`).

## Ares boundary

Port these arms in `crates/ares-core/src/project/load/settings.rs` at
`normalize_embedded`, where the 3MF loader still has the authored tokens.
Replace the existing infill-only append with the upstream removal and
append pass over the bound columns. Keep the existing `is_infill_first`
assignment and empty-list sizing. Apply the derived hybrid style on the
embedded path before the columns are consumed by preset refresh. The
existing scalar rewrites and typed preset deserialization stay in place;
explicit preset files, CLI overrides, and support geometry are out of scope.

## Verification

Slice synthetic variants of one saved project with identical CLI
arguments in both engines. Compare the complete G-code except the
producer banner and `result.json` with only the existing elapsed-time
normalization. Verify the support migration with a matching name, a
nonmatching name, and a canonical type control. Exercise removal from
multiple columns, including a `wall_sequence;` prefix and an entry
whose removal empties the process column. Controls include a nonmatching
name, no legacy trigger, an order that preserves `wall_sequence`, and
an empty change list with and without the legacy wall-order trigger.
