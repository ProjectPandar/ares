import { describe, expect, mock, test } from "bun:test";
import { PlaterSessionHandle } from "../packages/ares-wasm-js/src/platerSessionHandle.ts";
import { WorkerClient } from "../packages/ares-wasm-js/src/workerClient.ts";

class FakeWorker {
  onmessage = null;
  onerror = null;
  terminated = false;
  posted = [];

  postMessage(req, transfer) {
    this.posted.push({ req, transfer });
    if (req.kind === "init") {
      queueMicrotask(() => this.onmessage?.({ data: { id: req.id, ok: true, value: undefined } }));
    }
  }

  terminate() {
    this.terminated = true;
  }
}

/**
 * Failure inventory for web worker lifecycle, serialization, and handle guards:
 * 1. `WorkerClient.terminate()` leaves in-flight promises and subsequent calls hanging forever.
 * 2. `WorkerClient` `worker.onerror` fails to mark the worker crashed or call `onCrash`, so later calls hang.
 * 3. `WorkerClient.send()` leaks `#pending` when `postMessage` throws synchronously.
 * 4. `PlaterSessionHandle.takeSnapshot()` emits an unhandled rejection when the worker fails.
 * 5. `workerCatalog.ts` double `catalogFree` / post-free access throws raw `TypeError` instead of closed-handle error.
 * 6. `platerEdit.ts` closed session / missing snapshot throws raw `TypeError` instead of closed-handle error.
 * 7. `workerPurgeMode.ts` / `workerNozzleCount.ts` self-inherit (`previous === sessionId`) aliases `&mut self` and `&self`.
 * 8. `worker.ts` `self.onmessage = async` interleaves concurrent `platerFree` during an awaited `platerSlice`,
 *    leaking `VertexBuffers` in `plateViewers` and running `free()` before `sliceProcessed` finishes.
 */
describe("WorkerClient lifecycle and PlaterSessionHandle snapshot safety", () => {
  test("terminate rejects in-flight and subsequent calls immediately", async () => {
    const worker = new FakeWorker();
    const client = new WorkerClient({ worker, wasmUrl: "test.wasm" });
    await client.ready();

    const inflight = client.send({ kind: "orcaSlicerVersion" });
    client.terminate();
    expect(worker.terminated).toBe(true);
    await expect(inflight).rejects.toThrow(/terminated/i);
    await expect(client.send({ kind: "orcaSlicerVersion" })).rejects.toThrow(/terminated/i);
  });

  test("worker.onerror sets crash state, calls onCrash, and rejects subsequent calls", async () => {
    const worker = new FakeWorker();
    const crashes = [];
    const client = new WorkerClient({
      worker,
      wasmUrl: "test.wasm",
      onCrash: (message) => crashes.push(message),
    });
    await client.ready();

    const inflight = client.send({ kind: "orcaSlicerVersion" });
    worker.onerror?.({ message: "Worker script crashed" });
    await expect(inflight).rejects.toThrow("Worker script crashed");
    expect(crashes).toEqual(["Worker script crashed"]);
    await expect(client.send({ kind: "orcaSlicerVersion" })).rejects.toThrow("Worker script crashed");
  });

  test("synchronous postMessage throw rejects cleanly without leaking pending entries", async () => {
    class ThrowOnceWorker extends FakeWorker {
      shouldThrow = true;
      postMessage(req, transfer) {
        if (req.kind !== "init" && this.shouldThrow) {
          this.shouldThrow = false;
          throw new Error("DataCloneError");
        }
        super.postMessage(req, transfer);
      }
    }
    const worker = new ThrowOnceWorker();
    const client = new WorkerClient({ worker, wasmUrl: "test.wasm" });
    await client.ready();

    await expect(client.send({ kind: "orcaSlicerVersion" })).rejects.toThrow("DataCloneError");
    // A subsequent crash must not double-reject or observe stale pending state.
    const next = client.send({ kind: "orcaSlicerVersion" });
    worker.terminate();
    client.terminate();
    await expect(next).rejects.toThrow(/terminated/i);
  });

  test("PlaterSessionHandle.takeSnapshot does not trigger unhandled rejection on failure", async () => {
    let unhandled = null;
    const onUnhandled = (reason) => {
      unhandled = reason;
    };
    process.on("unhandledRejection", onUnhandled);
    try {
      const handle = new PlaterSessionHandle(() => Promise.reject(new Error("worker crashed")), 0);
      expect(handle.takeSnapshot()).toBe(0);
      await new Promise((resolve) => setTimeout(resolve, 15));
      expect(unhandled).toBeNull();
    } finally {
      process.off("unhandledRejection", onUnhandled);
    }
  });
});

describe("Worker handle lifecycle, self-inherit guards, and FIFO serialization", () => {
  test("catalog, snapshot, purgeMode, and nozzleCount guard closed handles and self-inherit", async () => {
    let freeCalls = 0;
    mock.module("../packages/ares-wasm-js/src/wasm/ares_wasm.js", () => ({
      default: async () => undefined,
      GCodePlugin: class {},
      PlaterClipboard: class {},
      PlaterSession: class {},
      PresetCatalog: class {
        free() {
          freeCalls++;
        }
      },
      ResidentProject: class {},
      cadTriangleCount: () => 0,
      decodeConfigValuesJson: () => "[]",
      encodeConfigValuesJson: () => "[]",
      exportPlateSlicedFile: async () => new Uint8Array(0),
      guideModels: () => "[]",
      loadScene: () => ({}),
      optionColors: () => new Uint8Array(0),
      optionTypes: () => [],
      orcaSlicerVersion: () => "2.5.5",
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

    const { catalogHandleFor, handleCatalog } = await import("../packages/ares-wasm-js/src/workerCatalog.ts");
    const { handlePlaterEdit, handlePlaterSnapshots } = await import("../packages/ares-wasm-js/src/platerEdit.ts");
    const { handlePurgeMode } = await import("../packages/ares-wasm-js/src/workerPurgeMode.ts");
    const { handleNozzleCount } = await import("../packages/ares-wasm-js/src/workerNozzleCount.ts");

    // 1. Catalog double-free is idempotent; closed catalog gives a clean error (not TypeError).
    const catalogs = new Map();
    handleCatalog({ id: 1, kind: "catalogCreate", catalogId: 7 }, catalogs);
    handleCatalog({ id: 2, kind: "catalogFree", catalogId: 7 }, catalogs);
    expect(() => handleCatalog({ id: 3, kind: "catalogFree", catalogId: 7 }, catalogs)).not.toThrow();
    expect(freeCalls).toBe(1);
    expect(() => catalogHandleFor(7, catalogs)).toThrow("Preset catalog is closed");
    expect(() => handleCatalog({ id: 4, kind: "catalogPrinters", catalogId: 7 }, catalogs)).toThrow(
      "Preset catalog is closed",
    );

    // 2. Closed plater session & missing snapshot give clean errors (not TypeError).
    const sessions = new Map();
    expect(() =>
      handlePlaterEdit({ id: 5, kind: "platerEdit", sessionId: 99, edit: { op: "addPlate" } }, sessions, () => ({})),
    ).toThrow("Plater session is closed");
    expect(() =>
      handlePlaterSnapshots({ id: 6, kind: "platerLoadSnapshot", sessionId: 99, snapshotId: 0 }, sessions),
    ).toThrow("Plater session is closed");

    let snapFreed = 0;
    const dummySession = {
      takeSnapshot: () => ({
        free() {
          snapFreed++;
        },
      }),
      loadSnapshot() {},
      layout: () => "{}",
      inheritPurgeMode(other) {
        if (other === dummySession) throw new Error("recursive use of an object detected");
      },
      inheritNozzleStats(other) {
        if (other === dummySession) throw new Error("recursive use of an object detected");
      },
    };
    sessions.set(1, dummySession);
    handlePlaterSnapshots({ id: 7, kind: "platerTakeSnapshot", sessionId: 1, snapshotId: 0 }, sessions);
    handlePlaterSnapshots(
      { id: 8, kind: "platerDropSnapshots", sessionId: 1, snapshotId: undefined, snapshotIds: [0] },
      sessions,
    );
    expect(() =>
      handlePlaterSnapshots({ id: 9, kind: "platerDropSnapshots", sessionId: 1, snapshotIds: [0] }, sessions),
    ).not.toThrow();
    expect(snapFreed).toBe(1);
    expect(() =>
      handlePlaterSnapshots({ id: 10, kind: "platerLoadSnapshot", sessionId: 1, snapshotId: 0 }, sessions),
    ).toThrow("Plater snapshot is closed");

    // 3. Self-inherit in purgeMode and nozzleCount is a safe no-op (no aliasing panic).
    expect(() =>
      handlePurgeMode(
        { id: 11, kind: "platerPurgeMode", sessionId: 1, operation: { op: "inherit", previous: 1 } },
        sessions,
      ),
    ).not.toThrow();
    expect(() =>
      handleNozzleCount(
        { id: 12, kind: "platerNozzleCount", sessionId: 1, operation: { op: "inherit", previous: 1 } },
        sessions,
      ),
    ).not.toThrow();
  });

  test("worker.ts serializes async messages FIFO so platerFree never interleaves mid-slice", async () => {
    const events = [];
    let resolveSlice;
    const sliceGate = new Promise((resolve) => {
      resolveSlice = resolve;
    });
    let verticesFreed = 0;
    let sessionFreed = 0;

    const fakeVertices = {
      count: 0,
      visibleOptions: 0,
      spiralVaseMode: false,
      travelsTime: 0,
      estimatedTime: 0,
      takeMoveTypeCounts: () => new Uint32Array(0),
      takeLayerZs: () => new Float32Array(0),
      takeLayerTimes: () => new Float32Array(0),
      filamentLegend: () => "{}",
      extrusionRoles: () => new Uint8Array(0),
      extrusionRoleTimes: () => new Float32Array(0),
      valuesRange: () => new Float32Array(0),
      idsRange: () => new Uint32Array(0),
      tagsRange: () => new Uint8Array(0),
      optionsRange: () => new Uint8Array(0),
      prepareVertexColors: () => undefined,
      vertexColorsRange: () => new Uint8Array(0),
      heightsWidthsRange: () => new Float32Array(0),
      segmentPositionsRange: () => new Float32Array(0),
      segmentAnglesRange: () => new Float32Array(0),
      takeCenterOfMass: () => ({
        count: 0,
        takeHeaders: () => new Uint32Array(0),
        takeBoxes: () => new Float64Array(0),
        takeBoxFlags: () => new Uint8Array(0),
        takeSums: () => new Float64Array(0),
        takeNames: () => [],
        free() {},
      }),
      free() {
        verticesFreed++;
        events.push("vertices.free");
      },
    };
    const fakeOutput = {
      filamentMap: [],
      filamentChangeStats:
        '{"single":{"filament_flush_weight":0,"flush_filament_change_count":0,"filament_change_count":0},"best":{"filament_flush_weight":0,"flush_filament_change_count":0,"filament_change_count":0},"curr":{"filament_flush_weight":0,"flush_filament_change_count":0,"filament_change_count":0}}',
      settingsIds: '{"printer":"","print":"","filament":[]}',
      bedType: "",
      beltTiltAngle: 0,
      onlyGcode: false,
      estimation: "{}",
      pathConflict: undefined,
      gcodeCheckResult: "{}",
      warnings: "[]",
      takeGcode: () => new Uint8Array(0),
      takeVertices: () => fakeVertices,
      customGcodeOverview: () => "[]",
      free() {},
    };
    class FakePlaterSession {
      async sliceProcessed() {
        events.push("slice:start");
        await sliceGate;
        events.push("slice:end");
        return fakeOutput;
      }
      free() {
        sessionFreed++;
        events.push("session.free");
      }
    }

    mock.module("../packages/ares-wasm-js/src/wasm/ares_wasm.js", () => ({
      default: async () => undefined,
      GCodePlugin: class {},
      PlaterClipboard: class {},
      PlaterSession: FakePlaterSession,
      PresetCatalog: class {
        free() {}
      },
      ResidentProject: class {},
      cadTriangleCount: () => 0,
      decodeConfigValuesJson: () => "[]",
      encodeConfigValuesJson: () => "[]",
      exportPlateSlicedFile: async () => new Uint8Array(0),
      guideModels: () => "[]",
      loadScene: () => ({}),
      optionColors: () => new Uint8Array(0),
      optionTypes: () => [],
      orcaSlicerVersion: () => "2.5.5",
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
      sliceProjectPlateProcessedWithCatalog: async () => fakeOutput,
      sliceProjectPlateProcessedWithCatalogAndPlugin: () => fakeOutput,
      sliceProjectPlateProcessedWithCatalogHandle: () => fakeOutput,
      sliceProjectPlateProcessedWithPlugin: () => fakeOutput,
      sliceWithProfilesProcessed: () => fakeOutput,
      slice_stl: async () => new Uint8Array(0),
      viewTypes: () => [],
    }));

    const responses = [];
    const prevSelf = globalThis.self;
    const listeners = [];
    const fakeSelf = {
      onmessage: null,
      postMessage(msg) {
        responses.push(msg);
      },
      addEventListener(type, fn) {
        listeners.push({ type, fn });
      },
    };
    globalThis.self = fakeSelf;
    try {
      await import("../packages/ares-wasm-js/src/worker.ts");
      expect(typeof fakeSelf.onmessage).toBe("function");

      // Create session 42
      fakeSelf.onmessage({
        data: { id: 1, kind: "platerCreate", sessionId: 42, input: new Uint8Array(0), filename: "a.3mf" },
      });
      // Post platerSlice followed immediately by platerFree while slice is awaiting
      fakeSelf.onmessage({ data: { id: 2, kind: "platerSlice", sessionId: 42, plate: 1, overrides: "{}" } });
      fakeSelf.onmessage({ data: { id: 3, kind: "platerFree", sessionId: 42 } });
      // Second platerFree must also be idempotent
      fakeSelf.onmessage({ data: { id: 4, kind: "platerFree", sessionId: 42 } });

      // Wait a tick: platerFree must NOT have run before slice finishes!
      await new Promise((resolve) => setTimeout(resolve, 15));
      expect(events).toEqual(["slice:start"]);
      expect(sessionFreed).toBe(0);

      // Now finish slice; platerFree should run strictly AFTER slice completes and free vertices too!
      resolveSlice();
      await new Promise((resolve) => setTimeout(resolve, 25));

      expect(events).toEqual(["slice:start", "slice:end", "vertices.free", "session.free"]);
      expect(sessionFreed).toBe(1);
      expect(verticesFreed).toBe(1);
      expect(responses.map((r) => [r.id, r.ok])).toEqual([
        [1, true],
        [2, true],
        [3, true],
        [4, true],
      ]);
    } finally {
      globalThis.self = prevSelf;
    }
  });
});
