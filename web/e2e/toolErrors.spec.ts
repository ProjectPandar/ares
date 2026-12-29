// Errors from the painting and Brim Ears tool worker calls must be shown as a notice, and an error
// opening a tool must close that tool. A cancelled action is not an error.
import { mkdirSync, rmSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { prismProject } from "./prismProject";
import { test } from "./failureDiagnostics";

const work = fileURLToPath(new URL("../../target/web-e2e/tool-errors/", import.meta.url));

type FailRule = {
  kind: string;
  op?: string;
  channel?: string;
  error: string;
  delay?: number;
};

async function installWorkerFailures(page: Page) {
  await page.addInitScript(() => {
    const original = Worker.prototype.postMessage;
    Worker.prototype.postMessage = function (
      this: Worker,
      message: {
        kind?: string;
        id?: number;
        edit?: { op?: string; channel?: string };
        operation?: { op?: string };
        channel?: string;
      },
      transfer?: Transferable[],
    ) {
      const scope = window as unknown as { toolErrorRules: unknown[] };
      const rules = scope.toolErrorRules as FailRule[];
      const index = rules.findIndex(
        (rule) =>
          rule.kind === message?.kind &&
          (rule.op === undefined || rule.op === (message.edit?.op ?? message.operation?.op)) &&
          (rule.channel === undefined || rule.channel === (message.channel ?? message.edit?.channel)),
      );
      if (index < 0) return original.call(this, message, transfer as unknown as StructuredSerializeOptions);
      const [rule] = rules.splice(index, 1);
      const fail = () =>
        this.onmessage?.(new MessageEvent("message", { data: { id: message.id, ok: false, error: rule.error } }));
      if (rule.delay) setTimeout(fail, rule.delay);
      else queueMicrotask(fail);
    } as typeof Worker.prototype.postMessage;
    (window as unknown as { toolErrorRules: FailRule[] }).toolErrorRules = [];
  });
}

const failNext = (page: Page, rule: FailRule) =>
  page.evaluate((next) => (window as unknown as { toolErrorRules: FailRule[] }).toolErrorRules.push(next), rule);

const notice = (page: Page) => page.getByTestId("tool-error-notice");
const panel = (page: Page) => page.getByRole("region", { name: "Brim Ears", exact: true });
const toolbar = (page: Page) => page.getByRole("toolbar", { name: "Gizmos" });
const brimButton = (page: Page) => toolbar(page).getByRole("button", { name: "Brim Ears", exact: true });

function brimProject(name: string) {
  rmSync(work, { recursive: true, force: true });
  mkdirSync(work, { recursive: true });
  const path = `${work}${name}.3mf`;
  writeFileSync(path, prismProject("1 0 0 0 1 0 0 0 1 110 110 0"));
  return path;
}

async function openPrism(page: Page, project: string) {
  await installWorkerFailures(page);
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(project);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  const row = page.getByTestId("object-list").locator(".object-row:not(.plate-row)").first();
  await row.click();
  await expect(row).toHaveAttribute("aria-selected", "true");
  await expect(brimButton(page)).toBeEnabled();
}

async function openBrim(page: Page) {
  await brimButton(page).click();
  await expect(panel(page)).toBeVisible();
}

test("opening Brim Ears reports a worker error and closes the tool", async ({ page }) => {
  test.setTimeout(120_000);
  await openPrism(page, brimProject("open"));
  await failNext(page, { kind: "platerBrimEars", op: "open", error: "brim open failed" });
  await brimButton(page).click();
  await expect(panel(page)).toHaveCount(0);
  await expect(notice(page)).toContainText("brim open failed");
});

test("a cancelled Brim Ears opening is not an error", async ({ page }) => {
  test.setTimeout(120_000);
  await openPrism(page, brimProject("cancelled"));
  await failNext(page, { kind: "platerBrimEars", op: "open", error: "late brim open", delay: 1500 });
  await brimButton(page).click();
  await expect(brimButton(page)).toHaveAttribute("aria-pressed", "true");
  await brimButton(page).click();
  await expect(brimButton(page)).toHaveAttribute("aria-pressed", "false");
  await page.waitForTimeout(1800);
  await expect(notice(page)).toHaveCount(0);
  await expect(panel(page)).toHaveCount(0);
});

test("closing Brim Ears reports a worker error", async ({ page }) => {
  test.setTimeout(120_000);
  await openPrism(page, brimProject("close"));
  await openBrim(page);
  await failNext(page, { kind: "platerBrimEars", op: "close", error: "brim close failed" });
  await panel(page).getByRole("button", { name: "Done", exact: true }).click();
  await expect(panel(page)).toHaveCount(0);
  await expect(notice(page)).toContainText("brim close failed");
});

test("refreshing Brim Ears reports a worker error", async ({ page }) => {
  test.setTimeout(120_000);
  await openPrism(page, brimProject("refresh"));
  await openBrim(page);
  await failNext(page, { kind: "platerBrimEars", op: "view", error: "brim refresh failed" });
  await page.getByRole("button", { name: "Add one filament", exact: true }).click();
  await expect(notice(page)).toContainText("brim refresh failed");
});

test("a Brim Ears action error is shown in the notice", async ({ page }) => {
  test.setTimeout(120_000);
  await openPrism(page, brimProject("action"));
  await openBrim(page);
  await failNext(page, { kind: "platerBrimEars", op: "setMaxAngle", error: "brim angle failed" });
  await panel(page).getByLabel("Max angle value", { exact: true }).fill("45");
  await expect(notice(page)).toContainText("brim angle failed");
});
