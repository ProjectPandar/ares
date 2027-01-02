// A dead rules worker must not block later edits (onerror, failed start, WebAssembly panic).
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { test } from "./failureDiagnostics";

const root = fileURLToPath(new URL("../../", import.meta.url));
const SINGLE = `${root}tests/parity/planar-cut/clone-single.3mf`;
const artifacts = `${root}target/web-e2e/settings-rules-worker/`;

type Fault = { mode: "error" | "panic" | "start" | null; created: number; answered: number };

function patched(name: string) {
  mkdirSync(artifacts, { recursive: true });
  const entries = unzipSync(readFileSync(SINGLE));
  const config = JSON.parse(strFromU8(entries["Metadata/project_settings.config"])) as Record<string, unknown>;
  Object.assign(config, { layer_height: "0.2", spiral_mode: "0" });
  entries["Metadata/project_settings.config"] = strToU8(JSON.stringify(config));
  const path = `${artifacts}${name}.3mf`;
  writeFileSync(path, zipSync(entries));
  return path;
}

async function expertMode(page: Page) {
  const slider = page.getByTestId("sidebar").getByRole("slider", { name: "Settings mode" });
  const box = (await slider.boundingBox())!;
  await slider.click({ position: { x: (box.width * 5) / 6, y: box.height / 2 } });
  await expect(slider).toHaveAttribute("aria-valuetext", "Expert settings");
}

async function open(page: Page, file: string) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByTestId("import-input").setInputFiles(file);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await expertMode(page);
}

async function installFaults(page: Page, initial: Fault["mode"] = null) {
  await page.addInitScript((mode: Fault["mode"]) => {
    const state = ((window as unknown as { ruleFault: Fault }).ruleFault = { mode, created: 0, answered: 0 });
    const ruleWorkers = new WeakSet<Worker>();
    const Base = window.Worker;
    const nativeFetch = window.fetch.bind(window);
    window.fetch = (input: RequestInfo | URL, init?: RequestInit) => {
      const url = typeof input === "string" ? input : input instanceof URL ? input.href : input.url;
      if (state.mode === "start" && url.includes("ares_wasm_bg")) {
        return Promise.reject(new Error("rules module failed to load"));
      }
      return nativeFetch(input, init);
    };
    window.Worker = class extends Base {
      constructor(url: string | URL, options?: WorkerOptions) {
        super(url, options);
        if (String(url).includes("configRulesWorker")) {
          ruleWorkers.add(this);
          state.created += 1;
          this.addEventListener("message", ({ data }: MessageEvent<{ id: number; ok: boolean }>) => {
            if (data.id !== 0 && data.ok) state.answered += 1;
          });
        }
      }
      override postMessage(message: unknown, ...rest: unknown[]) {
        const record = message as { kind?: string; id?: number };
        if (ruleWorkers.has(this) && state.mode && record?.kind === "evaluate") {
          if (state.mode === "error") {
            state.mode = null;
            this.dispatchEvent(new ErrorEvent("error", { message: "rules worker died" }));
            return;
          }
          if (state.mode === "panic") {
            state.mode = null;
            const id = record.id;
            queueMicrotask(() =>
              this.dispatchEvent(
                new MessageEvent("message", { data: { id, ok: false, error: "unreachable", fatal: true } }),
              ),
            );
            return;
          }
        }
        const [transfer] = rest as [Transferable[]?];
        return transfer === undefined ? super.postMessage(message) : super.postMessage(message, transfer);
      }
    };
  }, initial);
}

const process = (page: Page) => page.getByTestId("process-settings");
const field = (page: Page, key: string) => process(page).locator(`[data-option="${key}"]`);
const fault = (page: Page, mode: Fault["mode"]) =>
  page.evaluate((value) => {
    (window as unknown as { ruleFault: Fault }).ruleFault.mode = value;
  }, mode);
const created = (page: Page) => page.evaluate(() => (window as unknown as { ruleFault: Fault }).ruleFault.created);
const answered = (page: Page) => page.evaluate(() => (window as unknown as { ruleFault: Fault }).ruleFault.answered);

test("the next edit recovers after the rules worker errors or panics", async ({ page }) => {
  test.setTimeout(300_000);
  await installFaults(page);
  await open(page, patched("worker-error"));
  await expect.poll(() => answered(page)).toBeGreaterThan(0);
  const layer = field(page, "layer_height");
  for (const [mode, bad, good] of [
    ["error", "0.11", "0.12"],
    ["panic", "0.13", "0.14"],
  ] as const) {
    const before = await created(page);
    await fault(page, mode);
    await layer.fill(bad);
    await layer.press("Enter");
    const alert = layer.locator("..").getByRole("alert");
    await expect(alert).toBeVisible({ timeout: 5_000 });
    await expect(alert).toContainText(mode === "error" ? "rules worker died" : "unreachable");
    await fault(page, null);
    const answers = await answered(page);
    await layer.fill(good);
    await layer.press("Enter");
    await expect(alert).toHaveCount(0, { timeout: 5_000 });
    await expect(page.getByTestId("process-edited")).toBeVisible({ timeout: 5_000 });
    await expect.poll(() => created(page)).toBeGreaterThan(before);
    // The value is written before its rules answer: the next fault waits for them.
    await expect.poll(() => answered(page), { timeout: 30_000 }).toBeGreaterThan(answers);
  }
});

test("the next edit recovers after the rules worker fails to start", async ({ page }) => {
  test.setTimeout(300_000);
  await installFaults(page, "start");
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByTestId("import-input").setInputFiles(patched("worker-start"));
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await expertMode(page);
  const pageError = page.getByTestId("config-rules-error");
  await expect(pageError).toBeVisible({ timeout: 10_000 });
  await expect(pageError).toContainText("rules module failed to load");
  await fault(page, null);
  const before = await created(page);
  const layer = field(page, "layer_height");
  await layer.fill("0.12");
  await layer.press("Enter");
  await expect(page.getByTestId("process-edited")).toBeVisible({ timeout: 10_000 });
  await expect(pageError).toHaveCount(0);
  await expect.poll(() => created(page)).toBeGreaterThan(before);
});
