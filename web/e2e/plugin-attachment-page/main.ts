import { AresSlicer, type SliceResult } from "@ares-slicer/wasm";
import AresWorker from "@ares-slicer/wasm/worker?worker";
import jsRunnerUrl from "@ares-slicer/wasm/ares-gcode-js-runner.wasm?url";
import wasmUrl from "@ares-slicer/wasm/ares_wasm_bg.wasm?url";

const slicer = new AresSlicer({ worker: new AresWorker(), wasmUrl, jsRunnerUrl });

async function slice(
  project: number[],
  overrides: Record<string, string | string[]>,
  plugin?: { wasm: number[]; declarationJson: string },
  withCatalog = true,
  repeat = 1,
) {
  const options = {
    catalogJson: withCatalog ? '{"vendors":[],"imports":[]}' : undefined,
    gcodePlugin: plugin && { ...plugin, wasm: new Uint8Array(plugin.wasm) },
  };
  const results = [];
  for (let i = 0; i < repeat; i++) {
    const output = await slicer.sliceProject(new Uint8Array(project), 1, overrides, options);
    results.push(Array.from(output.gcode));
  }
  return results;
}

async function sliceWithJsGuest(
  project: number[],
  overrides: Record<string, string | string[]>,
  jsGCodePlugin: { source: string; declarationJson: string },
) {
  const options = { catalogJson: '{"vendors":[],"imports":[]}', jsGCodePlugin };
  const output = await slicer.sliceProject(new Uint8Array(project), 1, overrides, options);
  return Array.from(output.gcode);
}

type Overrides = Record<string, string | string[]>;
type Attachment = { wasm: Uint8Array; declarationJson: string };
type ResidentResult = {
  output: SliceResult;
  pluginRevision: string | null;
  pristineExport: "built" | "reused";
};
type ResidentSlicer = {
  openProjectSliceSession(
    input: Uint8Array,
    plate: number,
    options: { catalogJson: string },
  ): Promise<{
    replaceGCodePlugin(plugin: Attachment | null): Promise<{ pluginRevision: string | null }>;
    slice(overrides: Overrides): Promise<ResidentResult>;
    close(): Promise<void>;
  }>;
};

export async function exerciseHotReload(request: {
  project: number[];
  overrides: Overrides;
  declarationJson: string;
  guests: { first: number[]; second: number[]; trap: number[] };
}) {
  const resident = await (slicer as unknown as ResidentSlicer).openProjectSliceSession(
    new Uint8Array(request.project),
    1,
    { catalogJson: '{"vendors":[],"imports":[]}' },
  );
  const attach = (wasm: number[]) =>
    resident.replaceGCodePlugin({
      wasm: new Uint8Array(wasm),
      declarationJson: request.declarationJson,
    });
  const error = (action: Promise<unknown>) =>
    action.then(
      () => null,
      (failure: unknown) => String(failure),
    );
  const residentSlice = (overrides = request.overrides) =>
    resident.slice(overrides).then(({ output, ...metadata }) => ({ ...metadata, gcode: Array.from(output.gcode) }));
  const first = await attach(request.guests.first);
  const [earlier, second, later] = await Promise.all([residentSlice(), attach(request.guests.second), residentSlice()]);
  const rejected = await error(attach([0]));
  const afterRejection = await residentSlice();
  await attach(request.guests.trap);
  const trapped = await error(resident.slice(request.overrides));
  await attach(request.guests.first);
  const recovered = await residentSlice();
  const detached = await resident.replaceGCodePlugin(null);
  const staleSelection = await error(resident.slice(request.overrides));
  const overrides = { ...request.overrides, slicing_pipeline_plugin: [] };
  const unattached = await residentSlice(overrides);
  const reference = await slicer.sliceProject(new Uint8Array(request.project), 1, overrides);
  await resident.close();
  const closed = await error(resident.slice(overrides));
  return {
    revisions: [first.pluginRevision, second.pluginRevision, detached.pluginRevision],
    earlier,
    later,
    rejected,
    afterRejection,
    trapped,
    recovered,
    staleSelection,
    unattached,
    reference: Array.from(reference.gcode),
    closed,
  };
}

Object.assign(window, { sliceWithGuest: slice, sliceWithJsGuest, exerciseHotReload });
await slicer.ready();
document.querySelector("output")!.textContent = "ready";
