# CLI `--repetitions` Unconditional Parsing and Runtime Admission

## Scope

Source-cited rewrite slice of `OrcaSlicer@40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19` aligning `--repetitions` parsing, `--export-settings -` conflict checking, positional-order precedence, and runtime refusal across direct CLI actions.

### Upstream Boundary

1. **Unconditional option parsing (`src/OrcaSlicer.cpp:4938-4960`)**:
   - `--repetitions <int>` is a general CLI transform option with no parse-time requirement for `--slice` or `--export-3mf` and no parse-time conflict with `--export-settings <file>`.
   - Non-integer values fail option parsing (`CLI_INVALID_PARAMS` / exit `254`).
2. **`--export-settings -` stdout conflict check (`src/OrcaSlicer.cpp:1453-1467`)**:
   - Before any input file is read, `--export-settings -` rejects every transform outside `stdout_compatible` (including `--repetitions` for any value, even `<= 1`), writing `--export-settings - cannot be combined with --repetitions\n`, `result.json` (`return_code: -2`), and exiting `254`.
3. **Positional input load order (`src/OrcaSlicer.cpp:1724-1766`)**:
   - Positional files load before the transform loop; a saved BBL 3MF after another input exits `CLI_FILELIST_INVALID_ORDER` (`252`, `result.json` `return_code: -4`) before `--repetitions` is evaluated.
4. **Transform-loop `--repetitions` admission (`src/OrcaSlicer.cpp:4938-4960`)**:
   - `repetitions <= 1` (`1`, `0`, negative) logs `"invalid repetitions value N, just skip"` and leaves every direct action unchanged (`rc=0`).
   - `repetitions > 1` with `plate_to_slice == 0` (all non-`--slice N` direct actions: `--info`, `--help`, `--export-settings <file>`, `--export-3mf`, `--export-stl`, `--export-stls`, `--inspect-mesh`, `--inspect-paint`, `--strict`, and `--slice 0`) logs `"Invalid params: can not set repetitions when slice all."`, writes `result.json` (`return_code: -2`), and exits `CLI_INVALID_PARAMS` (`254`).

### Ares Destination Boundaries

- `crates/ares-cli/src/args.rs`: drop `requires = "slice_or_project"` and `conflicts_with = "export_settings"` from `DirectSliceArgs::repetitions`; remove the clap-exit call `repetitions::resolve_route`.
- `crates/ares-cli/src/direct_stl/repetitions.rs`: remove `resolve_route()`; retain `active()` and `admit()`.
- `crates/ares-cli/src/direct_stl/export_settings.rs` & `crates/ares-cli/src/main.rs`: enforce `--export-settings -` + `--repetitions` refusal (`OrcaSlicer.cpp:1453-1467`) before positional admission.
- `crates/ares-cli/src/{cli_info.rs,settings_export.rs,export_stl/routes.rs,mesh_inspect.rs,paint_inspect.rs,strict_only.rs}`: call `repetitions::admit` after positional admission on non-single-plate direct routes.

### Deferred / Out of Scope

- `--assemble` saved-plate repetitions (`crates/ares-cli/src/assembly.rs`, owned by W44) remain untouched.
- Multi-input retained system printer/process defaults under `--load-settings`/`--load-filaments` (TODO 454 Slice 2) are held until W24's `3901187ecf` lands in Batch 3.
