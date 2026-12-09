# Flat process refresh for positional saved sliced 3MF export

## Upstream boundary

In OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`),
`src/OrcaSlicer.cpp:2539–2551,2604–2624` loads `--uptodate-settings` only
when saved BBL refresh is active. A flattened process must match the
project's retained system process name. A mismatch records
`CLI_CONFIG_FILE_ERROR` (`-5`, shell exit `251` on Linux) before slicing or
archive emission. A matching file supplies the retained process merge at
`:3345–3508`, which preserves authored process overrides. The effective
config reaches validation and slicing (`:4277–4283`), and `export_project`
passes it to `store_bbs_3mf` with the sliced plate (`:8081–8086,8393–8405`).

## Ares boundary

Forward `DirectSliceArgs::uptodate_settings` from the positional saved sliced
branch in `crates/ares-cli/src/export_3mf.rs` to its existing
`native_refresh::load_for_project` call. That loader already validates the
kind and name and accepts the filament list alongside the settings list.
`CliSavedSlicedProject` and `ProjectPresetRefresh` continue to pass the same
effective configuration to the slice and its archive capture.

The verified scope is a flat process file passed to positional saved BBL
`--slice 1 --export-3mf`. Existing BBL admission and `--uptodate` gating
also apply to settings lists. Explicit machine files, bed resizing,
replacement presets, skip behavior, and other plate selectors are deferred.

## Public CLI verification

Use the pinned Native X1 Carbon cube fixture with the retained process at
`wall_loops=2`. Supply its same-name flat process with `wall_loops=3`.
Check that both the process-only and mixed filament-list cases report three
walls in archive settings, plate G-code, and `result.json`. The mixed case
also checks the accepted same-name filament refresh to density `1.67`.
With a different process name, require exit `251`, report code `-5`, and no
archive. Use omission, an inactive process list, and bare `--uptodate` as
controls. Compare successful archives with the existing sliced comparator
and compare reports after normalizing only elapsed fields. Run Native first
in each pair in both reference lanes. The unchanged product must fail the
two active success cases and the wrong-name case, with all controls passing.
