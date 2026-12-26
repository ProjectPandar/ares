import { describe, expect, mock, test } from "bun:test";
import { handlePlaterEdit } from "../packages/ares-wasm-js/src/platerEdit.ts";
import { WorkerClient } from "../packages/ares-wasm-js/src/workerClient.ts";
import {
  activatePlateViewer,
  dropPlateViewers,
  handleViewer,
  keepPlateViewer,
  replaceViewer,
} from "../packages/ares-wasm-js/src/workerViewer.ts";

/**
 * Failure inventory for plate preview retention during plate selection:
 * 1. `handlePlaterEdit({ op: "selectPlate" })` invokes `dropPlateViewers(sessionId)`, freeing all
 *    cached `VertexBuffers` immediately after `plates.ts` calls `plater.preview(index + 1)`.
 * 2. Subsequent `viewRange` / `viewColors` / `movesSlider` / `movesHigher` queries throw
 *    `No toolpaths: slice a project first` and switching back to the other plate returns `false`.
 */
describe("plate preview retention across selectPlate", () => {
  test("selectPlate preserves cached plate viewers and the active preview", () => {
    const freed = [];
    const makeViewer = (name, range) => ({
      name,
      free() {
        freed.push(name);
      },
      viewRange() {
        return new Uint32Array(range);
      },
    });
    const fakeSession = {
      selected: 0,
      selectPlate(index) {
        this.selected = index;
      },
      layout() {
        return JSON.stringify({ objects: [], plates: [] });
      },
    };
    const sessions = new Map([[11, fakeSession]]);
    try {
      // Slice plate 1 and plate 2, caching both plate viewers.
      replaceViewer(makeViewer("plate1", [0, 100]));
      keepPlateViewer(11, 1);
      replaceViewer(makeViewer("plate2", [0, 200]));
      keepPlateViewer(11, 2);

      // Exact sequence from web/app/src/state/plates.ts:18-21: preview(1) then selectPlate(0).
      expect(activatePlateViewer(11, 1)).toBe(true);
      handlePlaterEdit(
        { id: 1, kind: "platerEdit", sessionId: 11, edit: { op: "selectPlate", index: 0 } },
        sessions,
        () => ({}),
      );
      expect(fakeSession.selected).toBe(0);
      expect(freed).toEqual([]);

      const [range] = handleViewer({
        id: 2,
        kind: "viewRange",
        layers: [0, 10],
        visibleRoles: 0xffffffff,
        visibleOptions: 0xffffffff,
      });
      expect(range).toEqual([0, 100]);

      // Switching back to plate 2 still hits the cached viewer.
      expect(activatePlateViewer(11, 2)).toBe(true);
      const [range2] = handleViewer({
        id: 3,
        kind: "viewRange",
        layers: [0, 20],
        visibleRoles: 0xffffffff,
        visibleOptions: 0xffffffff,
      });
      expect(range2).toEqual([0, 200]);
    } finally {
      dropPlateViewers(11);
    }
  });
});

/**
 * Failure inventory for response-posting errors and deserialization failures:
 * 1. `self.postMessage(response, transfer)` throwing `DataCloneError` rejects `processMessage`,
 *    poisoning `messageQueue` so every subsequent request hangs forever.
 * 2. `WorkerClient` omits `onmessageerror`, so deserialization failures leave in-flight and
 *    subsequent calls hanging without notifying `onCrash`.
 */
describe("message queue recovery and onmessageerror handling", () => {
  test("WorkerClient.onmessageerror sets crash state, calls onCrash, and rejects pending calls", async () => {
    class FakeWorker {
      onmessage = null;
      onerror = null;
      onmessageerror = null;
      postMessage(req) {
        if (req.kind === "init") {
          queueMicrotask(() => this.onmessage?.({ data: { id: req.id, ok: true, value: undefined } }));
        }
      }
      terminate() {}
    }
    const worker = new FakeWorker();
    const crashes = [];
    const client = new WorkerClient({
      worker,
      wasmUrl: "test.wasm",
      onCrash: (message) => crashes.push(message),
    });
    await client.ready();

    const inflight = client.send({ kind: "orcaSlicerVersion" });
    expect(typeof worker.onmessageerror).toBe("function");
    worker.onmessageerror?.({});
    await expect(inflight).rejects.toThrow(/deserializ|message/i);
    expect(crashes.length).toBe(1);
    await expect(client.send({ kind: "orcaSlicerVersion" })).rejects.toThrow(/deserializ|message/i);
  });

  test("postMessage DataCloneError falls back to an error response without wedging messageQueue", async () => {
    const StubHandle = class {
      free() {}
    };
    mock.module("../packages/ares-wasm-js/src/wasm/ares_wasm.js", () => ({
      default: async () => undefined,
      GCodePlugin: StubHandle,
      PlaterClipboard: StubHandle,
      PlaterSession: StubHandle,
      PresetCatalog: StubHandle,
      ResidentProject: StubHandle,
      cadTriangleCount: () => 0,
      decodeConfigValuesJson: () => "[]",
      encodeConfigValuesJson: () => "[]",
      exportPlateSlicedFile: async () => new Uint8Array(0),
      guideModels: () => "[]",
      loadScene: () => ({}),
      optionColors: () => new Uint8Array(0),
      optionTypes: () => [],
      orcaSlicerVersion: () => "2.5.0",
      parsePresetBundle: () => "{}",
      placementScene: () => ({}),
      printConfigDef: () => new Uint8Array(0),
      printerNozzleCount: () => "{}",
      printerPurgeMode: () => "{}",
      processExtruderSwitch: () => "{}",
      profileSettings: () => "{}",
      recalculateFlushingVolumes: () => "{}",
      resolveDefaultBedType: () => "",
      roleColors: () => new Uint8Array(0),
      sliceProjectPlateProcessedWithCatalog: async () => ({}),
      sliceProjectPlateProcessedWithCatalogAndPlugin: () => ({}),
      sliceProjectPlateProcessedWithCatalogHandle: () => ({}),
      sliceProjectPlateProcessedWithPlugin: () => ({}),
      sliceWithProfilesProcessed: () => ({}),
      slice_stl: async () => new Uint8Array(0),
      viewTypes: () => [],
    }));

    const responses = [];
    let failFirst = true;
    const prevSelf = globalThis.self;
    const fakeSelf = {
      onmessage: null,
      addEventListener() {},
      postMessage(msg, transfer) {
        if (failFirst && msg.id === 1 && transfer !== undefined) {
          failFirst = false;
          throw new DOMException("simulated transfer failure", "DataCloneError");
        }
        responses.push(msg);
      },
    };
    globalThis.self = fakeSelf;
    try {
      await import(`../packages/ares-wasm-js/src/worker.ts?queue-recovery=${Date.now()}`);
      fakeSelf.onmessage({ data: { id: 1, kind: "orcaSlicerVersion" } });
      fakeSelf.onmessage({ data: { id: 2, kind: "orcaSlicerVersion" } });
      await new Promise((resolve) => setTimeout(resolve, 30));

      expect(responses).toEqual([
        { id: 1, ok: false, error: "simulated transfer failure" },
        { id: 2, ok: true, value: "2.5.0" },
      ]);
    } finally {
      globalThis.self = prevSelf;
    }
  });
});
