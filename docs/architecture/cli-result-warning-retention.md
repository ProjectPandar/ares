# Config substitution warnings persist across CLI actions

## Boundary and authority

`cli_report_config_substitutions` (`OrcaSlicer.cpp:520-533`) emits one stderr
line per substitution and appends one `config_value_substituted` object to
`sliced_info.warnings`. `record_exit_reson` (`:535-586`) writes the complete
`warnings` array every time it records a result. The vector is never cleared,
so when an action sequence writes an intermediate result (for example
`--export-settings` before `--slice 1`) and a later action writes the final
result, the final `result.json` still contains the load substitutions from
project settings and explicit preset files.

## Ares boundary and rule

`ares-cli/src/positional_warnings.rs::take` moved the accumulated records out
of `report`. The export-settings action consumed the project substitutions
first; the slice action then overwrote `result.json` with an empty warning
array. Keep the accumulated records in place and return a copy for each
result writer, matching the persistent `sliced_info.warnings` vector.

## Failure model

Empty `warnings` in a final success result after an earlier action, duplicated
stderr warning lines, or missing preset warning records all diverge.
