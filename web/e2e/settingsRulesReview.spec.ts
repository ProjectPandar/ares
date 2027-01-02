// Rule edit source races, edits during a slice, and dialog keyboard focus.
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { chooseProjectDrop, discardProject } from "./projectDrop";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { test } from "./failureDiagnostics";
import { nextFrame, installWorkerTraffic, workerSettled } from "./frame";

const root = fileURLToPath(new URL("../../", import.meta.url));
const SINGLE = `${root}tests/parity/planar-cut/clone-single.3mf`;
const artifacts = `${root}target/web-e2e/settings-rules-review/`;

function patched(name: string, patch: Record<string, string>) {
  mkdirSync(artifacts, { recursive: true });
  const entries = unzipSync(readFileSync(SINGLE));
  const config = JSON.parse(strFromU8(entries["Metadata/project_settings.config"])) as Record<string, unknown>;
  Object.assign(config, patch);
  entries["Metadata/project_settings.config"] = strToU8(JSON.stringify(config));
  const path = `${artifacts}${name}.3mf`;
  writeFileSync(path, zipSync(entries));
  return path;
}

async function installRuleHold(page: Page) {
  await page.addInitScript(() => {
    const post = Worker.prototype.postMessage;
    const held: [Worker, unknown, unknown[]][] = [];
    let heldCall: string | null = null;
    let answered = 0;
    const hold = {
      hold(call: string | null) {
        heldCall = call;
      },
      release() {
        for (const [worker, message, rest] of held.splice(0))
          post.apply(worker, [message, ...rest] as Parameters<Worker["postMessage"]>);
      },
      pending() {
        return held.length;
      },
      answered() {
        return answered;
      },
    };
    (window as unknown as { ruleHold: typeof hold }).ruleHold = hold;
    const Base = window.Worker;
    window.Worker = class extends Base {
      constructor(url: string | URL, options?: WorkerOptions) {
        super(url, options);
        if (String(url).includes("configRulesWorker"))
          this.addEventListener("message", ({ data }: MessageEvent<{ id: number; ok: boolean }>) => {
            if (data.id !== 0 && data.ok) answered += 1;
          });
      }
    } as typeof Worker;
    Worker.prototype.postMessage = function (this: Worker, message: unknown, ...rest: unknown[]) {
      const record = message as { kind?: string; request?: string };
      const request =
        (record?.kind === "configRules" || record?.kind === "evaluate") && typeof record.request === "string"
          ? (JSON.parse(record.request) as { call?: string })
          : null;
      if (request && heldCall && (heldCall === "*" || request.call === heldCall)) {
        held.push([this, message, rest]);
        return;
      }
      return post.apply(this, [message, ...rest] as Parameters<Worker["postMessage"]>);
    };
  });
}

const hold = (page: Page, call: string | null) =>
  page.evaluate(
    (value) => (window as unknown as { ruleHold: { hold(call: string | null): void } }).ruleHold.hold(value),
    call,
  );
const pending = (page: Page) =>
  page.evaluate(() => (window as unknown as { ruleHold: { pending(): number } }).ruleHold.pending());
const release = (page: Page) =>
  page.evaluate(() => (window as unknown as { ruleHold: { release(): void } }).ruleHold.release());
const answered = (page: Page) =>
  page.evaluate(() => (window as unknown as { ruleHold: { answered(): number } }).ruleHold.answered());

async function releaseAll(page: Page) {
  for (let round = 0; round < 2; round += 1) {
    while ((await pending(page)) > 0) {
      const before = await answered(page);
      await release(page);
      await expect.poll(() => answered(page)).toBeGreaterThan(before);
    }
    await nextFrame(page);
  }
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

async function replaceProject(page: Page, file: string, edited = false) {
  await page.getByTestId("import-input").setInputFiles(file);
  await chooseProjectDrop(page, "Open as project");
  if (edited) await discardProject(page);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
}

const process = (page: Page) => page.getByTestId("process-settings");
const field = (page: Page, key: string) => process(page).locator(`[data-option="${key}"]`);
const tab = (page: Page, name: string) => process(page).getByRole("tab", { name, exact: true });
const rulesDialog = (page: Page) => page.getByTestId("config-rules-dialog");

function cylinder(radius: number, height: number, segments: number): Buffer {
  const stl = Buffer.alloc(84 + segments * 4 * 50);
  stl.writeUInt32LE(segments * 4, 80);
  let offset = 84;
  const facet = (...points: number[][]) => {
    offset += 12;
    for (const point of points) for (const value of point) offset = stl.writeFloatLE(value, offset);
    offset += 2;
  };
  for (let i = 0; i < segments; i += 1) {
    const [a, b] = [i, i + 1].map((k) => (2 * Math.PI * k) / segments);
    const [x0, y0, x1, y1] = [Math.cos(a), Math.sin(a), Math.cos(b), Math.sin(b)].map((v) => v * radius);
    facet([0, 0, 0], [x1, y1, 0], [x0, y0, 0]);
    facet([0, 0, height], [x0, y0, height], [x1, y1, height]);
    facet([x0, y0, 0], [x1, y1, 0], [x1, y1, height]);
    facet([x0, y0, 0], [x1, y1, height], [x0, y0, height]);
  }
  return stl;
}

test("the newest loaded source wins when another open is already running", async ({ page }) => {
  test.setTimeout(300_000);
  await installWorkerTraffic(page);
  await installRuleHold(page);
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await expertMode(page);
  await workerSettled(page);
  await hold(page, "open");
  const a = patched("open-a", { spiral_mode: "1", wall_loops: "2", wall_generator: "classic", detect_thin_wall: "1" });
  const b = patched("open-b", { spiral_mode: "0", wall_loops: "2", wall_generator: "arachne", detect_thin_wall: "1" });
  await page.getByTestId("import-input").setInputFiles(a);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await expect.poll(() => pending(page)).toBeGreaterThan(0);
  const before = await pending(page);
  await replaceProject(page, b);
  await expect.poll(() => pending(page)).toBeGreaterThan(before);
  await releaseAll(page);
  await expect(rulesDialog(page)).toHaveCount(0);
  await tab(page, "Strength").click();
  await expect(field(page, "detect_thin_wall")).toBeDisabled();
});

test("an edit result is dropped when the loaded source changes before it finishes", async ({ page }) => {
  test.setTimeout(300_000);
  await installRuleHold(page);
  const a = patched("edit-a", { layer_height: "0.2" });
  const b = patched("edit-b", { layer_height: "0.3" });
  await open(page, a);
  await hold(page, "change");
  await field(page, "layer_height").fill("0.1");
  await field(page, "layer_height").press("Enter");
  await expect.poll(() => pending(page)).toBe(1);
  await replaceProject(page, b, true);
  await releaseAll(page);
  await tab(page, "Quality").click();
  await expect(field(page, "layer_height")).toHaveValue("0.3");
});

for (const [name, panel] of [
  ["a process", "process-settings"],
  ["an object", "object-process-settings"],
] as const)
  test(`${name} value typed right before another filament is chosen stays`, async ({ page }) => {
    test.setTimeout(300_000);
    await installRuleHold(page);
    await open(page, `${root}tests/parity/cube10.stl`);
    if (name === "an object") {
      await page.getByTestId("object-list").getByText("cube10.stl", { exact: true }).click();
      await page.getByRole("button", { name: "Object process settings", exact: true }).click();
    }
    const layer = page.getByTestId(panel).getByRole("textbox", { name: "layer_height", exact: true });
    await hold(page, "change");
    await layer.fill("0.16");
    await layer.press("Enter");
    await expect.poll(() => pending(page)).toBe(1);
    const filament = page.getByRole("button", { name: "Filament 1 preset", exact: true });
    const before = (await filament.textContent())!;
    await filament.click();
    await page
      .getByRole("listbox", { name: "Filament 1 preset", exact: true })
      .getByRole("option", { selected: false })
      .first()
      .click();
    await expect(filament).not.toHaveText(before);
    await releaseAll(page);
    await expect(layer).toHaveValue("0.16");
  });

test("two edits in a row evaluate against the first edit's stored value", async ({ page }) => {
  test.setTimeout(300_000);
  await installRuleHold(page);
  await open(page, patched("two-edits", { wall_generator: "classic", detect_thin_wall: "1", layer_height: "0.2" }));
  await hold(page, "change");
  await field(page, "wall_generator").selectOption("arachne");
  await field(page, "layer_height").fill("0.15");
  await field(page, "layer_height").press("Enter");
  await releaseAll(page);
  await tab(page, "Strength").click();
  await expect(field(page, "detect_thin_wall")).toBeDisabled();
});

test("an edit during a slice shows its value and rules without waiting for the slice", async ({ page }) => {
  test.setTimeout(300_000);
  mkdirSync(artifacts, { recursive: true });
  const model = `${artifacts}long-slice.stl`;
  writeFileSync(model, cylinder(40, 120, 1024));
  await open(page, model);
  await page.getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toHaveText(/^Slicing plate 1: /, { timeout: 60_000 });
  await tab(page, "Support").click();
  await field(page, "enable_support").check();
  await expect(field(page, "enable_support")).toBeChecked({ timeout: 2_000 });
  await tab(page, "Quality").click();
  await expect(field(page, "detect_overhang_wall")).toBeChecked({ timeout: 2_000 });
  // A settings edit stops the running slice (Plater.cpp:20934); the rules answered before it did.
  await expect(page.getByTestId("status")).toHaveText("Ready to slice");
});

test("Enter presses the focused dialog answer instead of always answering Yes", async ({ page }) => {
  test.setTimeout(300_000);
  await open(
    page,
    patched("focused-no", {
      wall_loops: "2",
      top_shell_layers: "5",
      sparse_infill_density: "15%",
      enable_support: "1",
      enforce_support_layers: "2",
      detect_thin_wall: "1",
      timelapse_type: "1",
      overhang_reverse: "1",
      spiral_mode: "0",
    }),
  );
  await tab(page, "Others").click();
  await field(page, "spiral_mode").check();
  const dialog = rulesDialog(page);
  await expect(dialog).toBeVisible();
  await dialog.getByRole("button", { name: "No", exact: true }).focus();
  await page.keyboard.press("Enter");
  await expect(dialog).toHaveCount(0);
  await expect(field(page, "spiral_mode")).not.toBeChecked();
  await tab(page, "Strength").click();
  await expect(field(page, "wall_loops")).toHaveValue("2");
});
