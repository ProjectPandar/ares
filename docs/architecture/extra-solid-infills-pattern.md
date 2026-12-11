# Extra solid infill layer patterns as a total predicate

Upstream boundary: `utils.cpp:2222-2303` (`check_layer_id_pattern`), its only consumer
`PrintObject.cpp:4765-4771` (`discover_horizontal_shells`), and the option definition
`PrintConfig.cpp:3710-3715` (`extra_solid_infills`, a free-text `coString` with no range
restriction; tooltip documents `N`, `N#K` with optional K so that `5#` equals `5#1`, and
comma-separated explicit layers, 1-based).

Ares boundary: `crates/ares-core/src/options/infill/extra_solid.rs`
(`ExtraSolidInfills::parse_raw`, `matches_layer`) and its caller
`crates/ares-core/src/project_slice/prepare_infill/horizontal_shell_promotion/promote.rs:24`
(`stage_decision`), fed per region record from
`horizontal_shell_promotion/stage.rs:67-72`.

## Included behaviour

`check_layer_id_pattern` is a total predicate: for every pattern string and every layer
it returns a boolean and never signals an error. The port mirrors it branch by branch:

- Empty pattern, or a negative 0-based layer id, never matches
  (`utils.cpp:2223-2224`). In Ares the layer index is an unsigned planned-layer index,
  so the negative arm is unreachable; the 1-based conversion (`:2227`) is the existing
  `layer_index + 1` in `matches_layer`.
- All whitespace characters are removed, then one leading and one trailing quote
  character are removed if present; an empty remainder never matches
  (`utils.cpp:2230-2242`). This is the existing normalisation in `extra_solid.rs`.
- List form (pattern contains `,`): empty tokens are skipped (`:2246-2252`). A plain
  token matches when its parsed value equals the 1-based layer (`:2255-2258`). A token
  with `#` parses a base and a count (empty count text means 1) and matches the range
  `base .. base + count` only when `base > 0 && count > 0` (`:2259-2268`). Any token
  whose parsing fails is ignored and later tokens are still considered
  (`:2254, :2270-2272`).
- Interval form (no `,`): the text before the first `#` is the interval and the text
  after it is the count (empty count text means 1); parsing failure never matches
  (`:2280-2293`). A non-positive interval or count never matches (`:2295-2297`).
  Otherwise layers `interval, interval+1, ..., interval+count-1` repeat every
  `interval` layers (`:2299-2303`), which is the existing `matches_layer` arithmetic.

Number parsing mirrors `std::stoi` where it is observable: an optional sign followed by
at least one digit is required, parsing stops at the first non-digit so `5abc` parses as
5 and `5#2abc` has count 2, and a value outside the `int` range fails parsing
(`utils.cpp:2256, :2262, :2264, :2284, :2289` all route through `std::stoi` with the
catch arms above). Measured against Native slicing: `5abc` promotes layer 5 exactly like
`5`; `99999999999999999999` and `2147483648` overflow `int` and match no layer;
`+5` parses as 5 (already true at the base); `5#2abc` promotes layers 5 and 6 exactly
like `5#2`.

## Ares change

`ExtraSolidInfills::parse_raw` stops returning a result: invalid tokens produce no
entry (list form) or an empty schedule (interval form), and non-positive interval or
count entries are dropped. The `SliceError` path for this pattern is deleted, not kept
for unreachable cases, because upstream has no error path to port. Valid patterns keep
byte-identical behaviour.

## Deferred

- Which layers valid patterns promote, and the shell-promotion geometry itself.
- Command-line option intake validation for this key; the behaviour pinned here is the
  saved-project slicing path.
- Patterns whose count text contains a second `#`: `std::stoi` leading-digit parsing
  makes one well-defined, and the total port follows the same parsing rule without a
  dedicated case.
