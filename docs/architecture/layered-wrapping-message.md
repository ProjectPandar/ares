# Layered wrapping collision message

## Upstream behavior

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) rejects a by-layer instance whose convex hull intersects the wrapping detection polygon in `src/libslic3r/Print.cpp:1616-1621`.

The active ORCA return at `Print.cpp:1620` formats:

```text
%1% is too close to the clumping detection area. There may be collisions when printing.
```

and appends one trailing line feed after substituting the model object name. The older wording at `Print.cpp:1617-1618` is commented out and must not be used.

`src/OrcaSlicer.cpp:7009-7016` records `got error when validate: ` followed by `err.string` at error severity and writes `err.string` followed by `std::endl` to stderr. Because the message carries one trailing line feed, both the stderr refusal and the validation log record end in two line feeds.

## Rust boundary

- `crates/ares-core/src/print/validate/layered_wrapping.rs` returns the exact active text with the object name and one trailing line feed.
- `crates/ares-cli/src/failure/mapping.rs` renders `LayeredPrintCollision` stderr with one additional line feed.
- `crates/ares-cli/src/diagnostics.rs` writes the message to the validation log record verbatim and adds one line feed per record.
- The structured `SliceError::LayeredPrintCollision` message string carries the active wording and trailing line feed.

## Included and deferred

Included: the layered wrapping collision wording; exact stderr and validation log bytes for saved-route X1C wrapping refusals; the structured validation message.

Deferred: `--no-check` report `error_string` detail; exclusion bed collision wording; arrange rejection; wrapping geometry and validity predicates; template and emission behavior.

## Verification

Compare Native and Ares on a Native-resaved X1C project with `--enable-wrapping-detection --wrapping-exclude-area 90x90,136x90,136x136,90x136 --arrange 0` for selectors 1 and 0: exit code, stdout, stderr bytes, validation log bytes, report JSON and working-directory inventory. Update the existing wrapping admission test assertion to the active wording rather than the commented-out phrase.
