# Worker hot reload for final G-code

[ARD-0112 decision 5](ard-0112-plugin-host.md) keeps the results before an affected step and invalidates that step and its consumers. OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) applies configuration changes in `src/libslic3r/PrintApply.cpp:1646`. `Print.cpp:484–505,666–672` and `PrintObject.cpp:1875–1917` invalidate dependent results. `src/slic3r/GUI/PostProcessor.cpp:266–313` applies the final hook to the completed export. This slice retains that hook's pristine predecessor in `ares-core` and reuses `PluginSliceSession` for plugin selection, option resolution and invocation. `ares-wasm` adapts the retained export to the browser Worker. The native resident session and file detection belong to slice 2.

## Public session

`AresSlicer.openProjectSliceSession(input, plate?, { catalogJson? })` resolves to a `ProjectSliceSession` scoped to one project byte snapshot, plate and optional catalog snapshot. A new session starts with an empty attachment. The client copies byte buffers before transferring them to the Worker.

```ts
interface ProjectSliceSession {
  replaceGCodePlugin(plugin: { wasm: Uint8Array; declarationJson: string } | null):
    Promise<{ pluginRevision: string | null }>;
  slice(overrides?: Record<string, string | string[]>): Promise<{
    output: SliceResult;
    pluginRevision: string | null;
    pristineExport: "built" | "reused";
  }>;
  close(): Promise<void>;
}
```

A replacement is admitted and compiled with the existing Wasm guest profile. Its revision is lowercase hex SHA-256 over the ASCII domain `ares-gcode-attachment-v1`, followed by the raw module and UTF-8 declaration, each prefixed by its unsigned 64-bit big-endian length. Identical content keeps the same revision. A rejected replacement preserves the accepted attachment. `null` detaches the guest. Clear active project selection with the existing override when detaching. An unresolved selected capability fails through the existing selection path.

The Worker serializes a session's requests in message order. Each slice captures the admitted revision before selection or cache lookup. A replacement queued during a slice takes effect for subsequent requests. Each invocation instantiates a fresh guest. A slice publishes the matching revision, G-code and viewer data after the hook and final analysis succeed. Closing releases the checkpoint and compiled guest and rejects later calls on the handle.

## Reuse

A cold resident slice runs the same core preparation, export and final hook as a direct slice. Core keeps one successful pristine finalized export with its original metadata, custom G-code information, effective selection inputs and reanalysis inputs. Reuse requires the same validated overrides within a session. The config block can expose overrides in finalized bytes and to custom templates, so changed overrides rebuild the pristine export, including selector or scoped-option override changes. When a replacement changes a declaration or its defaults and the slice inputs match, resolve options against the current declaration and reuse the export. A replacement, error or detachment leaves pristine G-code available for compatible requests. Each edited result is reanalyzed from the edited bytes. Pristine bytes are never taken from a published edit. The retained export respects the existing 24 MiB hosted G-code limit. An unselected larger export retains its direct slice behavior and does not yield a reusable checkpoint.

## Proof

Use the public Worker consumer in Chromium and WebKit. Queue a slice with guest A, replace it with B and queue the next slice. Check reported revisions, exact output against clean one-shot references, and a `reused` disposition for B. Show that invalid admission preserves the accepted revision and a runtime trap keeps the last successful checkpoint available. Clear selection and detach, then compare the returned G-code to the one-shot unattached bytes with identical overrides. Record output bytes and hashes, browser results, and the failing-first run against `dd76219d2`.
