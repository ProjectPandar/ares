# H2C Manual grouping with a Hybrid head

OrcaSlicer 2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) saves Manual mode and the user's head and volume choices as plate metadata (`Plater.cpp:23298–23316`, `bbs_3mf.cpp:8506–8535`). The witnesses below are authored archives; two use geometry and inventory from an unsliced stock Hybrid GUI save. Native `--slice 0` preserves the saved choices. `--slice 1` without CLI map overrides synthesizes its map (`OrcaSlicer.cpp:6817–6867`) and is not equivalent to that witness.

`ToolOrdering.cpp:1506–1526,1763–1764,1824–1827` sends Manual projects with a configured maximum above one through the Manual multi-nozzle solver. The physical inventory is mode-independent: use keyed concrete groups for Hybrid heads with reported counts and nominal groups when counts are absent. `FilamentGroup.cpp:1556–1566` constrains used filaments to their requested heads and removes the AMS capacity bound before running flush enumeration. `ToolOrdering.cpp:1625–1636` and `FilamentGroup.cpp:1379–1402` use a sized per-filament volume vector; Hybrid means no specific volume constraint. Do not replace Manual dispatch with the automatic solver. `ToolOrdering.cpp:1858–1873` rejects a result that cannot retain the requested head for a used filament.

`ToolOrdering.cpp:3060–3087` writes back the selected physical nozzle and volume in every static mode, including Manual. Export the applied map, not the saved request. `Print.cpp:4656–4731` refreshes variant choices from it; Hybrid with no reported counts uses the nominal Hybrid value in the map and Standard for the preset lookup (`PrintConfig.cpp:10861–10863`). The existing config-slot and filament-variant machinery from [Hybrid inventory](h2c-auto-flush-hybrid.md) remains mode-independent.

## Witnesses

- Legacy Hybrid (Ares only, corresponding to `--slice 0` input): reuse the refusal archive. Without reported counts, it keeps Manual heads `1,2,1` and resolves nozzles `0,1,0`, volumes `0,2,0`. Its envelope uses existing limit columns. The original Native probe read beyond a missing column, so this archive is not a Native parity witness; see the [upstream UB addendum](2026-10-30-tower-return-travel-uninitialized-read.md#addendum-manual-hybrid-machine-envelope).
- Legacy Standard control (`--slice 0`): same heads and nozzles, with volumes `0,0,0`.
- Mixed right Hybrid, Standard request (`--slice 0`): `Standard#3|High Flow#3|E3D High Flow#0` keeps head `2` and selects nozzle `1`, volume `0`, slot `1`.
- Mixed right Hybrid, High Flow request (`--slice 0`): the same inventory keeps head `2` and selects nozzle `4`, volume `1`, slot `2`.
- Unavailable requested left head (`--slice 0`): Native and the Ares CLI emit no G-code and exit `-100` (`156` on Unix). Match stdout `run found error, return -100, exit...` and stderr `Group error in manual mode. Please check nozzle count or regroup.`, each newline-terminated. This is a slicing error, not the unsupported-context admission error.

For the defined Native success cases, compare complete Native, API and CLI output in Official and Seeded; only the existing generator and vendor timestamp normalization applies. Keep the unavailable-head rejection's exit and stdio exact. Nozzle Manual and dynamic mapping are outside this slice.
