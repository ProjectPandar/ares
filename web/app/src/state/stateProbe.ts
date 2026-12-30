import type { OptionValue } from "@ares-slicer/wasm";
import { viewerProbesEnabled } from "../viewport/viewerProbe";
import { setPrinterOverride } from "./printerDraft";

/** State probes for WebDriver and `?probes=1` checks. */
export function installStateProbe() {
  if (!viewerProbesEnabled()) return;
  (
    window as unknown as {
      aresStateProbe: {
        setPrinterOverride: (key: string, value: OptionValue | undefined, original: unknown) => void;
      };
    }
  ).aresStateProbe = { setPrinterOverride };
}
