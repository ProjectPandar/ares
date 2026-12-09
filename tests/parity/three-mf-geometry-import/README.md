# Synthetic 3MF archive-import inputs

These synthetic archives derive from repository `tests/parity/cube10.stl`; no user files or Native output captures are present. Inputs vary generator/version tags, global JSON, scoped model config, components/instances, malformed model XML, future format versions and empty build lists.

The owning upstream pin is `345efec64c7b95a05ce5cf96df0dde66a158835c`: `src/libslic3r/Model.cpp::read_from_archive`, `Format/ProjectStrategy.hpp`, `Format/3mf.cpp` and `Format/bbs_3mf.cpp`. Application decisions are separately source-cited to `src/slic3r/GUI/Plater.cpp:9240–9395`; no Native GUI execution is implied.

## Runtime comparisons

Native outputs must be generated at test runtime. Do not commit observations, derived expected model/config snapshots, mesh hashes or fixed observation counts. The repository observer source/build recipe is `tools/chain-probe/three-mf-import.cpp` / `three-mf-import.nix`; Native matrix tests belong to `ares-cli` parity coverage and reuse its content cache. Pure `ares-core` request/lifecycle contracts do not require Nix.

`inputs.json` lists input filenames for the project/geometry and raw-mask matrices; it contains no Native observations or expected outputs. Exact-mask tests cover project30, geometry4 and raw masks0/1/2/4/5/8/12/15. Compare actual returned model data, origin/version/global config and exceptions, not input-derived mesh reconstructions. CLI controls use the incumbent CLI runner and cache only for CLI-observable outcomes; first-file29/subsequent5 is not an exact-mask substitute.

Configure the incumbent `ARES_ORCA_NATIVE_BIN`, `ARES_ORCA_BIN` and `ARES_ORCA_RESOURCES_DIR` runner environment, and the existing `ORCA_PROCGCODE_NIXPKGS` package-set selector. Set `ARES_REQUIRE_ORCA=1` when verifying Native coverage. The tests build the pinned observer with Nix through the existing command recorder; missing prerequisites or failed builds are setup failures, not successful imports. There is no separate probe-binary environment variable. `ARES_ORCA_CACHE_DIR` remains the optional shared content-cache root.

The import cache has its own namespace and binds the observer executable/package, source/recipe digests, immutable resources, fixture bytes/name, exact mask, arguments, locale and parallelism. Cache hits retain original command/status/stdout/stderr evidence and validate output hashes; Ares results are written to separate per-call artifact directories. CLI controls stage input-only current presets in a Native vendor manifest, then use the incumbent CLI command/content-cache path for export and slicing.

## Source-owned distinctions

- Bambu/Other model-off can succeed empty, while LoadConfig independently consumes recognized global config.
- Prusa dispatch loads/checks its model independently of Bambu flags (`Model.cpp:537`). Its legacy print-config extraction is commented out; model-config filtering remains active.
- Empty-build behavior differs by importer. AddDefaultInstances does not revive discarded resources.
- Effective geometry requires explicit current presets; project adoption and held-model reads/slicing are API/application contracts, not Native GUI observations.
- Bits outside0x0f remain retained and explicitly deferred, not silently implemented.

Runtime API/model, CLI whole-output and browser artifacts remain separate artifact scopes. `ARES_3MF_IMPORT_ARTIFACTS` selects the pure core contract artifact directory; otherwise it uses the system temporary directory. No Native GUI or Xvfb is used.
