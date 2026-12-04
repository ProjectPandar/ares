# Leading whitespace in brace-block statements

## Source boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`),
`src/libslic3r/PlaceholderParser.cpp:2127–2146,2247–2253` uses a code
skipper that consumes space, tab, carriage return, and line feed.
`text_block` enters `macros` after `{` (`:2298–2305`). A statement may
end directly before `}` or with a semicolon (`:2315–2316,2333–2337`).
`new_variable_statement` recognizes `local` and `global` under the
same skipper (`:2450–2469`). `GCode.cpp:11344–11355` uses this parser
for the machine's change-filament template at a regular tool change.

## Rewrite boundary

Match the skipper when classifying a brace body in
`ares-core/src/project_slice/gcode_emit/template/macro_block.rs`.
Ignore leading code whitespace for statement dispatch; evaluate the
original body so diagnostics retain their original positions. Keep
literal text outside a brace, legacy bracket expansion, and the
current statement grammar and evaluation unchanged. The existing
brace dispatcher remains the entry point to the statement evaluator.

The stock Anycubic Kobra X change-filament template has a single
vector declaration beginning with `{ local`. The raw prefix check
sends it to expression evaluation, which rejects `local` as a name.
An internal semicolon instead routes the same declaration to the
statement evaluator. This is a dispatch discrepancy, not a missing
initializer or name-resolution rule. Inactive-branch name checking
and changes to variable scope, declarations and assignments are
outside this slice.

## Regression contract

Slice a synthetic two-filament prism with the installed Kobra X
presets and no prime tower. Compare the entire ordered G-code with
Native, using the existing generator normalization. The verbatim
stock change-filament template must render its table lookup during a
real tool transition. Also compare a padded `local` declaration and
a padded `global` declaration. Controls cover unpadded declarations
of each kind, a padded declaration with an internal semicolon, and a
brace expression with no declaration. All controls must render their
expected value and preserve complete output parity.
