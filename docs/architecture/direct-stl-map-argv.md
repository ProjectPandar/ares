# Direct-STL filament-map argv

Base: S1 at `b15ced564b`. Reference: OrcaSlicer 2.5.0
`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

## Upstream behavior

- `src/libslic3r/Config.cpp:1830–1894` (`DynamicConfig::read_cli`)
  resolves native long spellings, clears a vector on its first occurrence,
  and appends the elements from each occurrence in argv order. A scalar
  takes the last supplied value. `PrintConfig.cpp:3095,3129–3145` declares
  `filament_map` as an int vector and `filament_map_mode` as an enum. The
  Native spellings are `--filament-map` and `--filament-map-mode`, not
  `--filament_map_mode`.
- `src/OrcaSlicer.cpp:6924–6926` starts with resolved presets, applies the
  plate config, then applies explicit CLI extras. A fresh plate supplies
  `Auto For Flush` (`src/libslic3r/PartPlate.cpp:264`), not the mode in a
  loaded process preset. Absent CLI keys do not replace plate values.
- `OrcaSlicer.cpp:6973–6980` grows the final extruder map to the number of
  loaded filaments with `1`, then sets that prefix to `1` for a one-head
  machine. It neither repeats the first element nor truncates at this step.
  `ToolOrdering.cpp:1769–1804` consumes the result in Manual or computes
  automatic assignments. `Print.cpp:4809–4822` and
  `FilamentGroupUtils.cpp:348–358` publish derived extruder assignments for
  used filaments while retaining base assignments for unused slots.

## Ares boundary

On the existing single loaded STL G-code route, forward the explicit map
and mode through the same print-option override path as numeric argv.
Parse by option kind: accumulate all supplied vector operands before
applying one replacement, and select the final scalar operand. Native
name registration and route admission may be explicit; no key-specific
vector parsing or mode/map merge. Preserve other explicit print options
in the same request. Reuse the slice-time plate override order and the
existing `expanded_filament_map` / configuration refresh in
`crates/ares-core/src/options/project_variants.rs`. Keep saved-project
argument handling and settings-only export unchanged. This slice adds no
rack grouping policy, nozzle/volume argv support, or NaN error handling.

## Failing-first witnesses

Run Native first and Ares with the same argv in the official and seeded
lanes; compare complete ordered G-code (only the generated-by banner is
removed). Use the S1 synthetic two-head profile with a Manual preset and
only logical filament 2 printing. Head-specific initial travel speeds
30 and 70 produce `F1800` and `F4200` respectively.

- No mode/map argv and `--filament-map 1,2` are passing controls: the
  fresh Auto mode yields map `1,2` and `F4200`.
- With Auto default, map `2,1` yields `2,2` and zero-based map `1,1`;
  Ares currently ignores it and publishes `1,2` / `0,1`.
- Explicit Manual alone yields `1,1` / `0,0` and `F1800`; Ares currently
  rejects the mode argument. Manual with `1,2` yields `F4200`, while
  `2,1` yields `F1800`. Manual with a short `2` or repeated map operands
  `2` then `1` matches the complete normalized `2,1` G-code.
- Explicit `Auto For Match` with `2,1` yields `2,2` / `1,1` and `F4200`.
  Retain the S1 one-head and saved-plate controls.
