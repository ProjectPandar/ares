# Native CLI attachment for final G-code plugins

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) declares the dispatcher in `src/libslic3r/Print.hpp:132–138,1061–1064`. `src/slic3r/GUI/PostProcessor.cpp:266–290` invokes the whole-file hook. Its CLI does not install the dispatcher. Ares exposes an explicit attachment in `ares-cli` under the host replacement specified by ARD-0112. The existing `ares-core` dispatch and `ares-plugin-host` ABI v1 remain the seam for plugin execution. [Architecture](ard-0112-plugin-host.md) · [Guest contract](plugin-native-gcode-host.md)

## CLI contract

`ares slice` accepts a pair of file arguments on the single-plate 3MF-to-G-code route. `--plate` defaults to the first plate. Supply both flags in one invocation.

```sh
ares slice cube.3mf -o cube.gcode \
  --ares-wasm-plugin append-comment.wasm \
  --ares-plugin-declaration append-comment.json
```

The direct Native-compatible argv parser has neither flag. Orca's `CLIActionsConfigDef`, `CLITransformConfigDef` and `CLIMiscConfigDef` in `src/libslic3r/PrintConfig.cpp:12711,12896,13046` contain neither spelling. The subcommand rejects attachments on STL/CAD, assembly, mesh export/repair and the `--slice` action route before loading the plugin. Pairing errors are CLI argument errors. A module or declaration file error identifies the file. Reads are bounded to 1 MiB for the module and 64 KiB for the declaration.

The declaration is UTF-8 JSON with `reference` (`name`, `uuid`, `capability`), `version` and `options`. Option entries contain `key`, `label`, `tooltip`, `scope` (`print`, `printer`, `filament`) and `kind`. The `kind` object has a `type` of `boolean`, `integer`, `number`, `text` or `enum` and a typed `default`. Integer and number kinds can specify an inclusive `range` with `min` and `max`. Enum adds `choices`. Integers are JSON integers in the signed 64-bit range. An example declaration with one print option is below.

```json
{
  "reference": {
    "name": "Comment Tools",
    "uuid": "1c53a7e0-7ccf-4f59-9f05-3ee741486b16",
    "capability": "append-comment"
  },
  "version": "1.0.0",
  "options": [
    {
      "key": "mode",
      "label": "Mode",
      "tooltip": "Comment mode",
      "scope": "print",
      "kind": {"type": "integer", "default": 2, "range": {"min": 1, "max": 8}}
    }
  ]
}
```

Attachment makes this capability available to the slice. The project selects it through `plugins` (a `name;uuid;capability` manifest entry) and `slicing_pipeline_plugin` (the selected capability names). Values are read from the existing `print_plugin_config_overrides`, `printer_plugin_config_overrides` and `filament_plugin_config_overrides`. To supply the settings per invocation, pass the following JSON as `--overrides`. The manifest uses Orca's serialized string-vector form, with quotes around the entry to keep its semicolons together.

```json
{
  "plugins": "\"Comment Tools;1c53a7e0-7ccf-4f59-9f05-3ee741486b16;append-comment\"",
  "slicing_pipeline_plugin": ["append-comment"],
  "print_plugin_config_overrides": "[{\"plugin_key\":\"1c53a7e0-7ccf-4f59-9f05-3ee741486b16\",\"capability\":\"append-comment\",\"capability_type\":\"slicing-pipeline\",\"plugin_version\":\"1.0.0\",\"cap_config\":{\"mode\":7}}]"
}
```

An empty selection leaves the guest idle. With an attachment, core reports a selected capability missing from the session and validates the resolved values against the declaration. Without the flags the CLI supplies no plugin session and exports the same bytes even when the project selects a capability. The native host loads the binary and declaration before slicing. CLI attaches the returned capability to `SlicerContext` in a fresh `PluginSliceSession`. Core publishes G-code only after the final hook succeeds. A guest trap leaves an existing destination untouched and leaves an absent destination absent. Browser attachment, JavaScript, embedded modules, hot reload and additional hooks are deferred.

## Verification

The public CLI test compiles a synthetic guest and slices a synthetic cube. Compare the opted-in G-code byte for byte against the unattached output plus the expected comment. Exercise scoped settings stored in the project and supplied via `--overrides`, an empty selection, a missing flag, unsupported routes, malformed input, a mismatched capability, and a guest trap with and without an existing destination. Compare no-flag output bytes on the base and candidate binaries and run the affected Orca comparisons in official and seeded modes. Record stripped release binary sizes and cold build times using fresh Cargo targets and identical settings at both revisions. The native CLI gains a Wasmtime dependency. The browser's `ares-wasm` Cargo dependency graph is unaffected.
