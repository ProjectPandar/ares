import { describe, expect, mock, test } from "bun:test";

function createFakeStore(initial) {
  let state = { ...initial };
  return {
    getState: () => state,
    setState(patch) {
      const next = typeof patch === "function" ? patch(state) : patch;
      state = { ...state, ...next };
    },
  };
}

describe("layer tick load failure and recovery", () => {
  test("a failed plateTicks load keeps its error visible and clears it after a successful load", async () => {
    const store = createFakeStore({
      plater: null,
      currentPlate: 0,
      file: { kind: "single", name: "cube.stl", bytes: new Uint8Array() },
      scene: { format: "stl", objects: [], plates: [{ id: 1 }] },
      presetSelection: null,
      processDraft: {},
      overrides: {},
      plateTicks: null,
      plateTicksError: undefined,
    });
    let fail = true;
    const ticks = {
      mode: "SingleExtruder",
      ticks: [],
      canChangeColour: true,
      onlyExtruder: -1,
      sequential: false,
      spiralVase: false,
      templateCustomGcode: "M117 TEMPLATE",
      machinePauseGcode: "M400 U1",
    };
    store.setState({
      plater: {
        async plateTicks() {
          if (fail) throw new Error("ticks failed");
          return ticks;
        },
        async setPlateTicks() {},
      },
    });
    mock.module("../app/src/state/store.ts", () => ({ useApp: store }));
    mock.module("../app/src/state/presetCatalog.ts", () => ({ presetCatalog: async () => ({ workerId: 1 }) }));
    mock.module("../app/src/state/presetSlice.ts", () => ({
      overrideTokens: async () => ({}),
      profileSliceRequest: async (_scene, selection) => ({
        profiles: { selection },
        request: { overrides: {} },
      }),
    }));
    mock.module("../app/src/state/projectPresets.ts", () => ({
      FROM_PROJECT: { from_project: true, load_and_select: "always" },
    }));
    const { loadPlateTicks } = await import("../app/src/state/layerTicks.ts");

    await loadPlateTicks(0);
    expect(store.getState().plateTicks).toBeNull();
    expect(store.getState().plateTicksError).toBe("ticks failed");

    fail = false;
    await loadPlateTicks(0);
    expect(store.getState().plateTicksError).toBeUndefined();
    expect(store.getState().plateTicks?.machinePauseGcode).toBe("M400 U1");
  });
});
