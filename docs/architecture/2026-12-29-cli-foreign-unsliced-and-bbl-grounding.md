# CLI foreign unsliced settings and BBL-family grounding

OrcaSlicer 2.5.0 CLI behavior for 3MF inputs differs from Ares in two places
outside sliced export:

1. **Unsliced `--export-3mf` of a foreign 3MF carrying
   `Metadata/project_settings.config`.** The upstream CLI loads the model and
   its embedded config at `OrcaSlicer.cpp:1742-1759`, then applies the loaded
   `--load-settings`/`--load-filaments` config over it at `:1994-1996`
   (`config += std::move(m_print_config); m_print_config = std::move(config);`).
   A non-BBL archive with only the foreign settings member is therefore a
   model whose exported config comes from the loaded presets. Ares' unsliced
   plain-3MF path composed the presets into the project but suppressed
   `composed_settings` whenever an embedded settings member existed
   (`own_settings` in `finish_plain_load`), then wrote the old embedded
   config back out. The fix composes the loaded presets whenever the CLI
   supplied any, matching the priority printout and the WYSIWYG export.

2. **Loaded presets on a Bambu/Orca-family plain 3MF (Application tag, no
   `Metadata/model_settings.config`).** Upstream splits model loading on
   `is_bbl_3mf` (`OrcaSlicer.cpp:1759-1923` versus the `else` branch
   `:1924-1979`). Only the other-vendor branch calls
   `o->ensure_on_bed()` (`:1977-1978`); the Bambu/Orca-family branch leaves
   objects where the archive placed them, even when it has no model
   settings and loaded presets supply the configuration. Ares grounded any
   `plain_load` project with empty plates in `profile_entry.rs`, including
   BBL-family inputs. The fix restricts load-time grounding to non-BBL
   plain/saved-CLI inputs, as the upstream branch does. Explicit
   `--ensure-on-bed` still grounds after placement (`:6272-6281`).

The same rules apply to `--slice 0/1`, unsliced `--export-3mf`,
`--export-stl`, `--export-stls`, and `--info`. Saved projects with their own
settings keep the saved-project route for config composition; grounding uses
the BBL-family test from the loaded project, so removing the extra disjunct
also stops grounding a BBL saved project with no plate records. A saved
non-BBL project with its own settings is still grounded by the `else` branch.
