import { AresSlicer } from "@ares-slicer/wasm";
import wasmUrl from "@ares-slicer/wasm/ares_wasm_bg.wasm?url";
import stepWasmUrl from "@ares-slicer/wasm/ares_step_bg.wasm?url";
import AresWorker from "@ares-slicer/wasm/worker?worker";
import { overrideTokens } from "./presetSlice";
import { useApp } from "./store";

export const slicer = new AresSlicer({
  worker: new AresWorker(),
  wasmUrl,
  stepWasmUrl,
  createWorker: () => new AresWorker(),
  onCrash: (message) => useApp.setState({ engine: "error", engineCrash: message }),
});

slicer.readGlobalProcessOverrides = async () => {
  const { overrides, processDraft, presetSelection } = useApp.getState();
  return overrideTokens(presetSelection ? processDraft : overrides);
};
