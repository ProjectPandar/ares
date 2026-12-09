import { readFileSync } from "node:fs";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { chooseHeldGeometryPreset, openHeldGeometryWithPresets } from "./heldGeometryPresets";

interface CompatibilityRelay {
  phase: "idle" | "armed" | "requested" | "held" | "released";
  deliver: (() => void) | null;
}

// Delay one real normalization reply until the app sends its held-geometry slice request.
async function relayCompatibility(page: Page) {
  await page.addInitScript(() => {
    const relay: CompatibilityRelay = { phase: "idle", deliver: null };
    (window as unknown as { compatibilityRelay: CompatibilityRelay }).compatibilityRelay = relay;
    const normalizationIds = new WeakMap<Worker, number>();
    window.Worker = class extends Worker {
      constructor(...args: ConstructorParameters<typeof Worker>) {
        super(...args);
        this.addEventListener("message", (event) => {
          const { data } = event;
          const id = normalizationIds.get(this);
          if (!event.isTrusted || id === undefined || data.id !== id) return;
          event.stopImmediatePropagation();
          normalizationIds.delete(this);
          relay.deliver = () => this.dispatchEvent(new MessageEvent("message", { data }));
          relay.phase = "held";
        });
      }

      postMessage(request: { id: number; kind: string }, options?: Transferable[] | StructuredSerializeOptions) {
        if (relay.phase === "armed" && request.kind === "catalogNormalizeFilamentSlots") {
          normalizationIds.set(this, request.id);
          relay.phase = "requested";
        }
        if (Array.isArray(options)) super.postMessage(request, options);
        else super.postMessage(request, options);
        if (request.kind === "platerSliceWithProfiles" && relay.deliver) {
          relay.deliver();
          relay.deliver = null;
          relay.phase = "released";
        }
      }
    };
  });
}

test("held geometry stays exportable when preset compatibility refreshes unchanged values", async ({ page }, info) => {
  await relayCompatibility(page);
  const { field } = await openHeldGeometryWithPresets(page);
  await chooseHeldGeometryPreset(page, "Process preset", "alternate-process");
  await expect(field).toHaveValue("0.31");
  await expect(page.getByTestId("preset-filtering")).toHaveCount(0);
  await page.evaluate(() => {
    (window as unknown as { compatibilityRelay: CompatibilityRelay }).compatibilityRelay.phase = "armed";
  });
  await chooseHeldGeometryPreset(page, "Process preset", "current-process");
  await expect(field).toHaveValue("0.27");
  await field.fill("0.19");
  await field.press("Enter");
  await expect(page.getByTestId("process-edited")).toContainText("1 modified option");
  const phase = () =>
    page.evaluate(() => (window as unknown as { compatibilityRelay: CompatibilityRelay }).compatibilityRelay.phase);
  await expect.poll(phase).toBe("held");
  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect.poll(phase).toBe("released");
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 240_000 });

  const [download] = await Promise.all([
    page.waitForEvent("download"),
    page.getByRole("button", { name: /Export G-code/ }).click(),
  ]);
  const output = info.outputPath("held-geometry.gcode");
  await download.saveAs(output);
  expect(readFileSync(output, "utf8")).toMatch(/^; layer_height = 0\.19$/m);
});
