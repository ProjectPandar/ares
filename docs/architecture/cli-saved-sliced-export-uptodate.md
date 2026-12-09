# Explicit preset refresh for positional saved sliced 3MF export

## OrcaSlicer boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`),
`src/OrcaSlicer.cpp:2539–2545,2693–2766`, enters the explicit refresh stage for
saved BBL-family projects with `--uptodate`. Without a `--load-filaments`
replacement, a supplied `--uptodate-filaments` list must match the saved slot
count and contain a flattened filament preset of the expected name at each
index. Without the list, the installed retained filament supplies the refresh.
A list by itself does not activate refresh. The existing CLI policy for
modified settings and retained slots (`:2775–2788,3213–3343,3345–3508,3510–3678`)
produces the effective config before validation and slicing. The CLI passes
that config and the sliced plate to `export_project` (`:4277–4283,8081–8086`);
`store_bbs_3mf` receives the same config (`:8393–8405`).

## Ares boundary

The positional saved sliced branch in `crates/ares-cli/src/export_3mf.rs`
resolves the original-machine report inputs and catalog, but leaves the Native
refresh inputs on the unsliced branch. Resolve them with the existing
`native_refresh.rs` loader on an admitted saved sliced BBL-family project
when `--uptodate` is active. Keep original-machine reporting and let the
existing catalog path handle omitted or inactive refresh. Keep filesystem
resolution in the CLI adapter.

Thread the resolved inputs from `project/export/sliced.rs` into
`project_slice/validated.rs` and its `ProjectSource`, using the same
`ProjectPresetRefresh::native` CLI policy as the ordinary saved slice. Apply
it once in `project_slice/source.rs`, before validation and plate processing.
The existing archive capture must take settings from that effective slice,
not re-read or refresh settings at write time. Preserve saved geometry,
version admission, archive layout, and the original-machine report policy.

Included: the existing supported positional saved single-plate
`--slice 1 --export-3mf` route with plain `--uptodate` or a matching flat
`--uptodate-filaments` list. This uses the existing loader's list validation;
there is no new list parser. Deferred: sliced export with explicit
`--load-settings` or `--load-filaments` replacements, `--uptodate-settings`,
`--skip-modified-gcodes`, and any larger plate or model-layout scope. Keep
unsliced export, ordinary slicing, STL, and GUI/WASM entry behavior unchanged.

## Failing-first witness and controls

Generate the existing X1 Carbon cube fixture with pinned Native. Use its
flattened filament as a same-name refresh input, setting its density to
`1.67` instead of the saved `1.27`. Invoke both binaries with identical argv
and separate artifact directories. Both must succeed and write one sliced
archive. Test omission, an inactive list alone, bare `--uptodate`, and
`--uptodate --uptodate-filaments refresh.json`. Omission and list alone keep
saved flow `1` and density `1.27`. Bare refresh changes the flow to `0.98` and
keeps density `1.27`; the explicit list refreshes density to `1.67` and uses
its flow `1`. Assert those values in parsed settings and plate G-code, and
compare the result report after only elapsed-field normalization. Compare
archive member order and bytes with the existing sliced export comparator,
which verifies each plate checksum before normalizing just the generator
line in the whole G-code. Run Native before Ares in both pinned reference
lanes. On the unchanged product, both opt-in cases must fail and both
controls must pass before implementation.
