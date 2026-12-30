// Errors from the painting and Brim Ears tool worker calls must be shown as a notice, and an error
// opening a tool must close that tool. A cancelled action is not an error.
import { mkdirSync, rmSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { openPainted } from "./colourPaintingProject";
import { prismProject } from "./prismProject";
import { shownTab } from "./shownTab";
import { test } from "./failureDiagnostics";
import { nextFrame } from "./frame";

const work = fileURLToPath(new URL("../../target/web-e2e/tool-errors/", import.meta.url));

type FailRule = {
  kind: string;
  op?: string;
  channel?: string;
  error: string;
  delay?: number;
  manual?: boolean;
};

async function installWorkerFailures(page: Page, initial: FailRule[] = []) {
  await page.addInitScript((initialRules) => {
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
      const scope = window as unknown as {
        toolErrorRules: unknown[];
        toolErrorDelivered?: number;
        toolErrorPending?: (() => void)[];
      };
      const rules = scope.toolErrorRules as FailRule[];
      const index = rules.findIndex(
        (rule) =>
          rule.kind === message?.kind &&
          (rule.op === undefined || rule.op === (message.edit?.op ?? message.operation?.op)) &&
          (rule.channel === undefined || rule.channel === (message.channel ?? message.edit?.channel)),
      );
      if (index < 0) return original.call(this, message, transfer as unknown as StructuredSerializeOptions);
      const [rule] = rules.splice(index, 1);
      const fail = () => {
        scope.toolErrorDelivered = (scope.toolErrorDelivered ?? 0) + 1;
        this.onmessage?.(new MessageEvent("message", { data: { id: message.id, ok: false, error: rule.error } }));
      };
      if (rule.manual) (scope.toolErrorPending ??= []).push(fail);
      else if (rule.delay) setTimeout(fail, rule.delay);
      else queueMicrotask(fail);
    } as typeof Worker.prototype.postMessage;
    const scope = window as unknown as {
      toolErrorRules: FailRule[];
      toolErrorDelivered: number;
      toolErrorPending?: (() => void)[];
    };
    scope.toolErrorRules = initialRules;
    scope.toolErrorDelivered = 0;
  }, initial);
}

const failNext = (page: Page, rule: FailRule) =>
  page.evaluate((next) => (window as unknown as { toolErrorRules: FailRule[] }).toolErrorRules.push(next), rule);
const delivered = (page: Page) =>
  page.evaluate(() => (window as unknown as { toolErrorDelivered: number }).toolErrorDelivered);
const deliver = (page: Page) =>
  page.evaluate(() => {
    const scope = window as unknown as { toolErrorPending?: (() => void)[] };
    for (const fail of scope.toolErrorPending?.splice(0) ?? []) fail();
  });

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
  await failNext(page, { kind: "platerBrimEars", op: "open", error: "late brim open", manual: true });
  await brimButton(page).click();
  await expect(brimButton(page)).toHaveAttribute("aria-pressed", "true");
  await brimButton(page).evaluate((button) => (button as HTMLButtonElement).click());
  await expect(brimButton(page)).toHaveAttribute("aria-pressed", "false");
  await deliver(page);
  await expect.poll(() => delivered(page)).toBe(1);
  await nextFrame(page);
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

type PaintChannel = "color" | "support" | "seam" | "fuzzy";

const paintTools: { button: string; region: string; channel: PaintChannel }[] = [
  { button: "Color Painting", region: "Color Painting", channel: "color" },
  { button: "Support Painting", region: "Support Painting", channel: "support" },
  { button: "Seam painting", region: "Seam painting", channel: "seam" },
  { button: "Paint-on fuzzy skin", region: "Paint-on fuzzy skin", channel: "fuzzy" },
];

const paintPanel = (page: Page, region: string) => page.getByRole("region", { name: region, exact: true });
const paintButton = (page: Page, name: string) => toolbar(page).getByRole("button", { name, exact: true });
const viewport = (page: Page) => shownTab(page).getByTestId("viewport");

async function selectPaintedObject(page: Page) {
  const row = page.getByTestId("object-list").getByRole("treeitem").filter({ hasText: "two-region-prism" }).first();
  await row.click();
  await expect(row).toHaveAttribute("aria-selected", "true");
}

async function closeNotice(page: Page) {
  await notice(page).getByRole("button", { name: "Close", exact: true }).click();
  await expect(notice(page)).toHaveCount(0);
}

test("opening each painting tool reports a worker error and closes the tool", async ({ page }) => {
  test.setTimeout(180_000);
  await installWorkerFailures(page);
  await openPainted(page);
  await selectPaintedObject(page);
  for (const tool of paintTools) {
    await failNext(page, {
      kind: "platerEdit",
      op: "beginPaintTool",
      channel: tool.channel,
      error: `${tool.channel} open failed`,
    });
    await paintButton(page, tool.button).click();
    await expect(paintPanel(page, tool.region)).toHaveCount(0);
    await expect(notice(page)).toContainText(`${tool.channel} open failed`);
    await closeNotice(page);
  }
});

test("a cancelled painting tool opening is not an error", async ({ page }) => {
  test.setTimeout(120_000);
  await installWorkerFailures(page);
  await openPainted(page);
  await selectPaintedObject(page);
  await failNext(page, {
    kind: "platerEdit",
    op: "beginPaintTool",
    channel: "support",
    error: "late support open",
    manual: true,
  });
  const button = paintButton(page, "Support Painting");
  await button.click();
  await expect(button).toHaveAttribute("aria-pressed", "true");
  await button.evaluate((element) => (element as HTMLButtonElement).click());
  await expect(button).toHaveAttribute("aria-pressed", "false");
  await deliver(page);
  await expect.poll(() => delivered(page)).toBe(1);
  await nextFrame(page);
  await expect(notice(page)).toHaveCount(0);
  await expect(paintPanel(page, "Support Painting")).toHaveCount(0);
});

test("closing each painting tool reports a worker error", async ({ page }) => {
  test.setTimeout(180_000);
  await installWorkerFailures(page);
  await openPainted(page);
  await selectPaintedObject(page);
  for (const tool of paintTools) {
    await paintButton(page, tool.button).click();
    await expect(paintPanel(page, tool.region)).toBeVisible();
    await failNext(page, {
      kind: "platerEdit",
      op: "closePaintTool",
      channel: tool.channel,
      error: `${tool.channel} close failed`,
    });
    if (tool.channel === "color") await paintButton(page, tool.button).click();
    else await paintPanel(page, tool.region).getByRole("button", { name: "Done", exact: true }).click();
    await expect(paintPanel(page, tool.region)).toHaveCount(0);
    await expect(notice(page)).toContainText(`${tool.channel} close failed`);
    await closeNotice(page);
  }
});

test("a painted facets error is shown in the notice", async ({ page }) => {
  test.setTimeout(120_000);
  await installWorkerFailures(page, [{ kind: "platerPaintedFacets", channel: "color", error: "facets failed" }]);
  await openPainted(page);
  await expect(notice(page)).toContainText("facets failed");
});

test("a support painted facets error is shown in the notice", async ({ page }) => {
  test.setTimeout(120_000);
  await installWorkerFailures(page);
  await openPainted(page);
  await selectPaintedObject(page);
  await paintButton(page, "Support Painting").click();
  await expect(paintPanel(page, "Support Painting")).toBeVisible();
  await expect
    .poll(async () => JSON.parse((await viewport(page).getAttribute("data-gizmo")) ?? "{}").mode)
    .toBe("supportPainting");
  const { corners } = JSON.parse((await viewport(page).getAttribute("data-gizmo"))!) as {
    corners: [number, number][];
  };
  const point = [0, 1].map((axis) => (corners[7][axis] + corners[4][axis] + corners[5][axis]) / 3) as [number, number];
  await failNext(page, { kind: "platerPaintedFacets", channel: "support", error: "support facets failed" });
  const canvas = (await viewport(page).locator("canvas").boundingBox())!;
  await page.mouse.click(canvas.x + point[0], canvas.y + point[1]);
  await expect(notice(page)).toContainText("support facets failed");
});

test("a releasePaint error is shown in the notice", async ({ page }) => {
  test.setTimeout(120_000);
  await installWorkerFailures(page);
  await openPainted(page);
  await selectPaintedObject(page);
  await paintButton(page, "Support Painting").click();
  const supportPanel = paintPanel(page, "Support Painting");
  await expect(supportPanel).toBeVisible();
  await expect
    .poll(async () => JSON.parse((await viewport(page).getAttribute("data-gizmo")) ?? "{}").mode)
    .toBe("supportPainting");
  const { corners } = JSON.parse((await viewport(page).getAttribute("data-gizmo"))!) as {
    corners: [number, number][];
  };
  const point = [0, 1].map((axis) => (corners[7][axis] + corners[4][axis] + corners[5][axis]) / 3) as [number, number];
  await failNext(page, {
    kind: "platerEdit",
    op: "releasePaint",
    channel: "support",
    error: "release failed",
  });
  const canvas = (await viewport(page).locator("canvas").boundingBox())!;
  await page.mouse.click(canvas.x + point[0], canvas.y + point[1]);
  await expect(notice(page)).toContainText("release failed");
});

test("a painting panel action error is shown in the notice", async ({ page }) => {
  test.setTimeout(120_000);
  await installWorkerFailures(page);
  await openPainted(page);
  await selectPaintedObject(page);
  await paintButton(page, "Color Painting").click();
  await expect(paintPanel(page, "Color Painting")).toBeVisible();
  await failNext(page, { kind: "platerEdit", op: "erasePaint", channel: "color", error: "erase failed" });
  await paintPanel(page, "Color Painting").getByRole("button", { name: "Erase all", exact: true }).click();
  await expect(notice(page)).toContainText("erase failed");
});
