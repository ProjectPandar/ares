# CLI `--load-slicedata` route admission

## Upstream boundary

`OrcaSlicer.cpp:6306-6322` admits `--load-slicedata` as an action that sets `load_slicedata` and records `load_slice_data_dir`. It rejects two combinations before loading: `load_slicedata` with `export_slicedata` (`should not set load_slicedata and export_slicedata together.`, `CLI_INVALID_PARAMS` = exit 254 / result code -2) and `load_slicedata` with repeated objects (`should not set load_slicedata when set repetitions.`, same failure). `--load-slicedata` also satisfies action admission without `--slice`.

At `OrcaSlicer.cpp:7093-7113`, each plate attempts to load `load_slice_data_dir/<plate>` before slicing. A missing or invalid cache warns and falls back to normal slicing; a loaded cache continues through the cached-data path. Ares owns only route admission and the existing `SliceDataLoad` handoff here; slicedata serialization and cache validation belong to the core slicedata work.

## Ares route contract

- Direct STL `--load-slicedata DIR` is admitted for slicing (`--slice 0/1`) and load-only actions; Ares adds no pipe/route refusal for an existing directory.
- The direct-STL context loads bytes with `slice_cache::load_payload` and attaches them through `SlicerContext::with_slicedata_load`; missing, empty, or invalid cache payloads fall back to normal slicing through the core.
- `--load-slicedata` together with `--export-slicedata` returns `CLI_INVALID_PARAMS` with `should not set load_slicedata and export_slicedata together.`; `--load-slicedata` with active repetitions returns the same family with `should not set load_slicedata when set repetitions.`. Both write `out/result.json` with `plate_index 0` and `return_code -2`, matching Native.
- `--load-slicedata` alone (no `--slice`) is accepted as an action and produces the action success report without slicing or writing G-code.
- `--load-slicedata` with `--info` remains the info route and succeeds without slicing.

## Verification

Native-backed parity tests run the existing direct-STL cache, missing cache, empty cache, `--slice 0`, default no-preset route, load/export conflict, load/repetitions conflict, `--load-slicedata --info`, and load-only cases in both official and seeded lanes. They compare exit status, output inventory, normalized result reports, and same-engine G-code.
