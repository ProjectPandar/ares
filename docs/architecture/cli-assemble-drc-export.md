# DRC input on the `--assemble --export-3mf` route

## Decision

Native's positional loader accepts DRC geometry (`Format/DRC.cpp`), and the
`--assemble` transform loop copies every volume from every loaded model
(`OrcaSlicer.cpp:4911-4936`). The unsliced and sliced assemble-export routes
therefore succeed for a single DRC input.

Ares' `project/export/assemble/package.rs::load_cli_models` recognized 3MF,
OBJ, and AMF but fell through to `ImportedStl::read` for DRC, reporting
`malformed STL input` and exit 243.

## Ares boundary

Dispatch the `drc` extension to `CliModel::drc(input, filename)` in the
assemble package loader, matching the plain, mixed, and info loaders. The
existing `CliModel::append` and assembly packaging then handle its volume and
bed transform.

## Verification

Parity tests run `--assemble --export-3mf` for a DRC input alone, with
`--slice 0`, and with `--slice 1` using stock presets, comparing exit status,
output inventory, and archive members with Native.
