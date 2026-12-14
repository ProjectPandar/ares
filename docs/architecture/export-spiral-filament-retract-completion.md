# Spiral filament retract completion for absent keys

## Upstream boundary

The spiral branch of `DynamicPrintConfig::normalize_fdm`
(`PrintConfig.cpp:10376–10391`, identical in `normalize_fdm_1`,
`PrintConfig.cpp:10454–10469`) rewrites both retract-on-layer-change lists with
`opt(…, true)`: `retract_when_changing_layer` as bools and
`filament_retract_when_changing_layer` as nullable bools, each assigned `false` at its
current size. Creating a missing option yields an empty vector
(`ConfigOptionBoolsTempl` default constructor, `Config.hpp:1956–1963`).

The load/export route then synchronises the config with FullPrintConfig defaults
(`OrcaSlicer.cpp:4255–4259`) before variant layout
(`normalize_filament_values_to_variants`, `PrintConfig.cpp:11402–11430`). Measured
native outcomes for the synced document:

- Key absent from the authored settings: exports the single-value default list
  (`['0']` for the nullable filament key), which variant layout then expands like any
  single-value source.
- Key present but empty (empty string or empty array): exports `[]` — the authored
  empty vector keeps its length through the spiral assignment and synchronisation.

## Ares boundary

The export route operates on the raw settings map in
`crates/ares-core/src/project/settings_export.rs`. Full-config defaults are inserted
only for registry full-config keys before normalization; the nullable filament retract
key is not one of them, so an absent key reaches the spiral branch absent. The branch
currently rebuilds both lists at the authored length, treating absent as length 0, so
an absent filament key exports `[]` where native exports `['0']`.

Included behaviour:

- In the spiral branch, an absent retract key is rebuilt as a single `false` element
  (the synced single-value default, already forced to `false` by the spiral rule);
  a present key keeps its exact length, including length 0.

Deferred behaviour:

- Load-time materialisation of filament-variant defaults from composed presets is a
  separate boundary and is not changed here.

## Verification

Export-settings comparisons against the native binary cover the absent filament key
under spiral mode; the present-empty form is already byte-equal and must stay so.
Both parity lanes run the comparison.
