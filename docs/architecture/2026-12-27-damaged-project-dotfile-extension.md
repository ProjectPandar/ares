# Whole-Name Extension Check for Dotfile `.stl`

## Upstream Boundary

- `OrcaSlicer/src/libslic3r/Model.cpp:357-358`: input format dispatch uses `boost::algorithm::iends_with(input_file, ".stl")`, so a file whose entire basename is `.stl` is read as STL.

## Rust Destination

- `crates/ares-cli/src/project_checks.rs` (`input_extension`): derive the extension with `rsplit_once('.')` over the lowercased file name instead of `Path::extension()`, which returns `None` for dotfiles.
- `crates/ares-cli/src/export_stl/validate.rs`, `export_stl.rs`, `export_stl/routes.rs`, `export_3mf/preflight.rs`, `export_3mf/route.rs`, `export_3mf.rs`, `export_3mf/assemble.rs`, `dispatch.rs`, `first_3mf.rs`: use `input_extension` for input route classification and validation.

## Included Behavior

- A file named exactly `.stl` matches Native on `--info`, `--export-3mf`, and `--export-stl` (exit 0 and identical output).

## Deferred Behavior

- Dotfile names for other formats use the same whole-name rule.
