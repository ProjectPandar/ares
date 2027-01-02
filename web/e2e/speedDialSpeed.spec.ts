import { mkdirSync, writeFileSync } from "node:fs";
import { expect } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { artifacts, dialog, input, openSpace, ready } from "./speedDialSupport";

test.use({ trace: "off" });

test("measures search key-to-paint time at CPU throttling rate 4", async ({ page, context }) => {
  test.setTimeout(120_000);
  await ready(page);
  await openSpace(page);
  await expect(dialog(page)).toHaveAttribute("data-settings-ready", "true");
  const cdp = await context.newCDPSession(page);
  await cdp.send("Emulation.setCPUThrottlingRate", { rate: 4 });
  const times: Record<string, number> = {};
  for (const query of ["l", "la", "layer"]) {
    await input(page).fill("");
    await input(page).focus();
    await page.evaluate(() => new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve))));
    await page.evaluate(() => {
      const state = { start: 0, typing: true };
      (window as unknown as { speedMeasure?: typeof state }).speedMeasure = state;
      document.addEventListener(
        "keydown",
        () => {
          if (state.typing && state.start === 0) state.start = performance.now();
        },
        { capture: true, once: true },
      );
    });
    await page.keyboard.type(query);
    const elapsed = await page.evaluate(async () => {
      await new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve)));
      const state = (window as unknown as { speedMeasure: { start: number; typing: boolean } }).speedMeasure;
      state.typing = false;
      return performance.now() - state.start;
    });
    times[query] = Math.round(elapsed * 10) / 10;
  }
  mkdirSync(artifacts, { recursive: true });
  writeFileSync(`${artifacts}s3-speed.json`, `${JSON.stringify({ cpuThrottling: 4, times }, null, 2)}\n`);
  console.log("SPEED", JSON.stringify(times));
});
