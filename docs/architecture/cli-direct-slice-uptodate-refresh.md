# Retained preset refresh for direct `--slice`

## Upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) reads the
`--uptodate-settings` and `--uptodate-filaments` lists from the CLI config
(`src/OrcaSlicer.cpp:1374–1375`). `CLI::run` reads the `--slice` selection and
`--uptodate` switch from that same config (`:1572–1583`). The flag defaults to
false. The lists are semicolon-separated (`libslic3r/PrintConfig.cpp:12793–12797,
13096–13106`).

For a saved BBL-family project, `--uptodate` activates the common retained
refresh before slicing, regardless of the plate selector (`OrcaSlicer.cpp`,
ranges below). Without the switch, the two lists do not supply presets. A
supplied list chooses explicit flat files for its preset group. With no list,
Native tries the corresponding installed flat files. Missing installed files
do not abort slicing. The existing retained resolver handles misses as in
[the refresh input contract](cli-uptodate-refresh-argv.md).

| Preset group | Read and validate sources | Merge into the slice config |
| --- | --- | --- |
| Machine and process | `:2539–2690` checks explicit kinds and retained system names or tries installed files. | `:3239–3243` and `:3389–3393` apply the retained config with saved dirty keys protected. |
| Filament | `:2692–2768` checks the explicit list's count, slot order, kinds, and names or tries installed files. | `:3571–3589` selects the retained slot inputs before the merge. |

The same CLI path reads `--skip-modified-gcodes` (`:1605–1607`) and passes it
into the machine and process refresh calls (`:3243,3393`). The retained
filament merge consumes it at `:3670–3681`. Plate `Custom` event filtering at
`:4117–4134` is independent of refresh. Preserve the existing
[skip policy](cli-skip-modified-gcodes.md), including when the flag is omitted
or explicitly false. This is not a new filter on rendered G-code.

## Rust destination

The [selected-plate refresh](cli-selected-plate-retained-refresh.md) already
covers Ares' `slice` subcommand. Without the subcommand, `DirectSliceArgs`
(`crates/ares-cli/src/args.rs`) does not accept the three refresh options.
`direct_project::run` supplies disabled refresh inputs to `slice_plates` for
`--slice 0` and has a separate saved-project path for positive selectors.

Admit `--uptodate`, `--uptodate-settings`, and `--uptodate-filaments` on direct
saved-project G-code slicing. Pass the opt-in and lists through the existing
`slice_plates` retained-refresh path for all plates. For a positive selector,
reuse its admitted refresh preparation and input policy without replacing the
direct route's selection, output, diagnostics, strict-check, or statistics
behavior. Both routes use the existing `native_refresh` loader, original
machine/upward-source selection, and retained project merge. Validate the
project before reading active refresh files and reuse the admitted import.
Keep filesystem access in the CLI and report failures through the existing
slice result channel. Do not introduce a second loader, merge, or import.

Forward the existing `ProjectActionArgs` skip flag into the same refresh
merge in both selections. Keep the already supported plate-event behavior
independent of `--uptodate`. Keep the authored override columns and the
[existing distinction](cli-retained-preset-identity.md) between flat-file
identity adoption and catalog fallback.

### Included and deferred

- **Included:** `--slice 0` and a valid one-based `--slice N` on saved
  BBL-family 3MF with no explicit replacements. Cover flat inputs and the
  existing installed-file fallback. No opt-in means no refresh-file reads.
  The non-BBL path still does not use retained refresh files.
- **Deferred:** mixed refresh and `--load-settings`/`--load-filaments` or
  other preset-source routing, STL inputs, direct settings export, and
  sliced or unsliced direct 3MF export. Do not turn on refresh for those
  routes as a side effect of adding syntax. No changes to preset precedence,
  standalone skip actions, arrangement, or non-CLI callers.

## Public CLI verification

Generate a synthetic saved BBL-family 3MF and flattened machine, process and
filament JSON. Give every retained kind an unprotected value that differs
from its flat source and a protected override. Include a distinct saved
machine start command and its protected key, and a different command in the
flat source. Use an otherwise valid printable plate and matching retained
system names. Leave both output directories fresh.

Run both pinned Native lanes with **identical full argv** on each engine,
without the Ares `slice` subcommand. Start with `--slice 1 --arrange 0
--outputdir out --uptodate --uptodate-settings 'machine.json;process.json'
--uptodate-filaments filament.json input.3mf`. Before the port, Native writes
G-code and Ares rejects the switch. After the port, both must succeed.
Compare whole ordered `plate_1.gcode` with only the existing generator-banner
normalization. Assert the unprotected changes and the preserved overrides
so an inactive refresh cannot satisfy the test. Keep argv, input hashes,
exit codes, raw output and result reports.

Exercise `--slice 0` on the same fixture, with and without
`--skip-modified-gcodes`. Verify that the skip switch takes the refreshed
script but leaves the unrelated dirty values. Check that an inactive list
can name missing files without reading them, and that a wrong active
filament count fails before producing G-code. Cover the installed fallback
with pinned resources and include the existing selected-plate subcommand,
Native-form plate-action, retained-refresh, and saved/direct slice controls
in paired Official and Seeded verification.
